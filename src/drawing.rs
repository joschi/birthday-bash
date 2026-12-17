use std::{collections::HashMap, io::Cursor};

use fast_image_resize::{PixelType, Resizer, images::Image};
use image::imageops::{self, FilterType};
use image::{
    DynamicImage, GrayImage, ImageDecoder, ImageFormat, ImageReader, Limits, Luma, RgbaImage,
};
use imageproc::distance_transform::Norm;
use imageproc::morphology::{Mask, close, grayscale_close, grayscale_erode};
use imageproc::region_labelling::{Connectivity, connected_components};
use serde::Deserialize;

use crate::PoseDetector;
use crate::rig::{Rig, RigKind};

const MAX_SIDE: u32 = 1600;
const PAPER: Luma<u8> = Luma([0]);
const INK: Luma<u8> = Luma([255]);

pub(super) struct ProcessedDrawing {
    pub texture: RgbaImage,
    pub rig: Rig,
    pub origin: [u32; 2],
    pub drawing_size: [u32; 2],
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct PreviewOptions {
    pub rotation_steps: u8,
    pub threshold_offset: i16,
    pub rig_type: Option<RigKind>,
    pub update_character: Option<bool>,
    pub nudged_joints: HashMap<String, [f64; 2]>,
}

pub(super) fn process(
    drawing: RgbaImage,
    detector: &dyn PoseDetector,
    options: &PreviewOptions,
    improved_fit: bool,
) -> Option<ProcessedDrawing> {
    let drawing = match options.rotation_steps {
        1 => imageops::rotate90(&drawing),
        2 => imageops::rotate180(&drawing),
        3 => imageops::rotate270(&drawing),
        _ => drawing,
    };
    let pose = match detector.detect(&DynamicImage::ImageRgba8(drawing.clone()).into_rgb8()) {
        Ok(pose) => pose.filter(|pose| {
            pose.is_confident() || (improved_fit && pose.has_confident_torso(|_| true))
        }),
        Err(error) => {
            tracing::warn!(%error, "Could not detect a pose for the Drawing");
            None
        }
    };
    let gray = DynamicImage::ImageRgba8(drawing.clone()).into_luma8();
    let contrast = |base: i16| (base + options.threshold_offset).clamp(20, 95) as u16;
    let mask = pose
        .as_ref()
        .and_then(|_| dominant_figure(&threshold(&gray, contrast(78), 3)))
        .or_else(|| dominant_figure(&threshold(&gray, contrast(50), 1)))?;
    let (texture, origin) = extract_texture(&drawing, &mask);
    let rig = Rig::from_texture(
        &texture,
        origin,
        pose.as_ref(),
        options.rig_type,
        &options.nudged_joints,
        improved_fit,
    )?;
    Some(ProcessedDrawing {
        texture,
        rig,
        origin,
        drawing_size: [drawing.width(), drawing.height()],
    })
}

pub(super) fn normalize(bytes: &[u8]) -> Option<(RgbaImage, ImageFormat)> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let format = reader.format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > 24_000_000 {
        return None;
    }
    let orientation = decoder.orientation().ok();
    let mut drawing = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orientation) = orientation {
        drawing.apply_orientation(orientation);
    }
    let mut rgba = drawing.into_rgba8();
    for pixel in rgba.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = (255 - ((255 - u16::from(*channel)) * alpha + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }
    let (width, height) = rgba.dimensions();
    let side = width.max(height);
    if side <= MAX_SIDE {
        return Some((rgba, format));
    }
    let source = Image::from_vec_u8(width, height, rgba.into_raw(), PixelType::U8x4).ok()?;
    let width = (width * MAX_SIDE / side).max(1);
    let height = (height * MAX_SIDE / side).max(1);
    let mut target = Image::new(width, height, PixelType::U8x4);
    Resizer::new().resize(&source, &mut target, None).ok()?;
    Some((
        RgbaImage::from_raw(width, height, target.into_vec())?,
        format,
    ))
}

fn threshold(gray: &GrayImage, contrast: u16, min_close_radius: u8) -> GrayImage {
    let (width, height) = gray.dimensions();
    let side = width.max(height);
    let background_side = side.min(192);
    let small = imageops::resize(
        gray,
        (width * background_side / side).max(1),
        (height * background_side / side).max(1),
        FilterType::Triangle,
    );
    // Closing removes dark strokes from the paper estimate.
    let closed = grayscale_close(&small, &Mask::square(6));
    let smooth = imageops::blur(&closed, 0.8);
    // Use the darker estimate near shadow edges to reduce false ink.
    let background = grayscale_erode(&smooth, &Mask::square(2));
    let background = imageops::resize(&background, width, height, FilterType::Triangle);
    let dark_ink_limit = u16::from(shaded_paper_level(gray)) * 42 / 100;
    let ink = GrayImage::from_fn(width, height, |x, y| {
        let light = u16::from(background.get_pixel(x, y)[0]);
        let pixel = u16::from(gray.get_pixel(x, y)[0]);
        if (pixel * 100 < light * contrast && pixel + 16 < light) || pixel < dark_ink_limit {
            INK
        } else {
            PAPER
        }
    });
    close(
        &ink,
        Norm::LInf,
        ((side / 400).min(4) as u8).max(min_close_radius),
    )
}

fn shaded_paper_level(gray: &GrayImage) -> u8 {
    // Broad ink can remain in the local estimate. Sample the paper at the border.
    let (width, height) = gray.dimensions();
    let mut histogram = [0; 256];
    for x in 0..width {
        histogram[gray.get_pixel(x, 0)[0] as usize] += 1;
        histogram[gray.get_pixel(x, height - 1)[0] as usize] += 1;
    }
    for y in 0..height {
        histogram[gray.get_pixel(0, y)[0] as usize] += 1;
        histogram[gray.get_pixel(width - 1, y)[0] as usize] += 1;
    }
    let lower_decile = (width + height).div_ceil(5);
    let mut count = 0;
    for (level, frequency) in histogram.into_iter().enumerate() {
        count += frequency;
        if count >= lower_decile {
            return level as u8;
        }
    }
    0
}

fn dominant_figure(ink: &GrayImage) -> Option<GrayImage> {
    let (width, height) = ink.dimensions();
    let area = width * height;
    if ink.pixels().filter(|pixel| **pixel == INK).count() < (area / 1400).max(24) as usize {
        return None;
    }

    // The added border connects all exterior paper for the flood fill.
    let mut paper = GrayImage::from_pixel(width + 2, height + 2, INK);
    for (x, y, pixel) in ink.enumerate_pixels() {
        paper.put_pixel(x + 1, y + 1, Luma([255 - pixel[0]]));
    }
    let regions = connected_components(&paper, Connectivity::Four, PAPER);
    let exterior = regions.get_pixel(0, 0);
    let filled = GrayImage::from_fn(width, height, |x, y| {
        if regions.get_pixel(x + 1, y + 1) == exterior {
            PAPER
        } else {
            INK
        }
    });

    let figures = connected_components(&filled, Connectivity::Eight, PAPER);
    let mut counts = vec![(0u32, false)];
    for (x, y, pixel) in figures.enumerate_pixels() {
        let label = pixel[0] as usize;
        if label == 0 {
            continue;
        }
        if label >= counts.len() {
            counts.resize(label + 1, (0, false));
        }
        counts[label].0 += 1;
        counts[label].1 |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
    }
    let (label, _) = counts
        .iter()
        .enumerate()
        .filter(|&(_, &(size, touches_border))| {
            !touches_border && size >= (area / 500).max(48) && size <= area * 3 / 4
        })
        .max_by_key(|(_, (size, _))| *size)?;
    Some(GrayImage::from_fn(width, height, |x, y| {
        if figures.get_pixel(x, y)[0] as usize == label {
            INK
        } else {
            PAPER
        }
    }))
}

fn extract_texture(drawing: &RgbaImage, mask: &GrayImage) -> (RgbaImage, [u32; 2]) {
    let (mut left, mut top) = mask.dimensions();
    let (mut right, mut bottom) = (0, 0);
    for (x, y, _) in mask
        .enumerate_pixels()
        .filter(|(_, _, pixel)| **pixel == INK)
    {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    // A one-pixel transparent margin keeps the texture edge clear.
    left -= 1;
    top -= 1;
    let texture = RgbaImage::from_fn(right - left + 2, bottom - top + 2, |x, y| {
        let mut pixel = *drawing.get_pixel(x + left, y + top);
        pixel[3] = mask.get_pixel(x + left, y + top)[0];
        pixel
    });
    (texture, [left, top])
}
