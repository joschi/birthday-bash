use std::path::Path;
use std::time::{Duration, Instant};

use birthday_bash::{OrtPoseDetector, PoseDetector};
use image::{Rgb, RgbImage, imageops};

#[test]
fn maps_a_pose_from_model_coordinates_to_the_drawing() -> anyhow::Result<()> {
    let detector = OrtPoseDetector::load("tests/fixtures/pose/contract.onnx")?;
    let drawing = RgbImage::from_pixel(100, 50, Rgb([255; 3]));
    let pose = detector.detect(&drawing)?.expect("one detection");
    assert_eq!(pose.bounds, [25.0, 0.0, 75.0, 50.0]);
    assert_eq!(pose.keypoints.len(), 17);
    assert_eq!([pose.keypoints[0].x, pose.keypoints[0].y], [50.0, 25.0]);
    assert_eq!(pose.keypoints[0].confidence, 0.75);
    Ok(())
}

#[test]
#[ignore = "requires a locally trained model and a release build on target hardware"]
fn detects_golden_drawings_in_under_50_ms() -> anyhow::Result<()> {
    let model = std::env::var_os("BIRTHDAY_BASH_POSE_MODEL")
        .unwrap_or_else(|| "assets/drawn_humanoid_pose.onnx".into());
    let detector = OrtPoseDetector::load(Path::new(&model))?;
    let upright = image::open("tests/fixtures/pose/upright.jpg")?.into_rgb8();
    let mut shadowed = upright.clone();
    let midpoint = shadowed.width() / 2;
    for (x, _, pixel) in shadowed.enumerate_pixels_mut() {
        if x < midpoint {
            pixel.0 = pixel.0.map(|channel| (u16::from(channel) * 3 / 5) as u8);
        }
    }
    let rotated = imageops::rotate90(&upright);
    let non_humanoid = image::open("tests/fixtures/pose/non-humanoid.png")?.into_rgb8();
    let blank = RgbImage::from_pixel(upright.width(), upright.height(), Rgb([248; 3]));

    detector.detect(&upright)?;
    let bounds = [43.81, 45.71, 341.84, 472.63];
    let rotated_bounds = [512.0 - bounds[3], bounds[0], 512.0 - bounds[1], bounds[2]];
    for (name, drawing, expected_bounds) in [
        ("upright", upright, Some(bounds)),
        ("shadowed", shadowed, Some(bounds)),
        ("rotated", rotated, Some(rotated_bounds)),
        ("non-humanoid", non_humanoid, None),
        ("blank", blank, None),
    ] {
        let start = Instant::now();
        let pose = detector.detect(&drawing)?;
        let elapsed = start.elapsed();
        eprintln!("{name}: {:.2} ms", elapsed.as_secs_f64() * 1_000.0);
        assert!(elapsed < Duration::from_millis(50), "{name}: {elapsed:?}");
        assert_eq!(pose.is_some(), expected_bounds.is_some(), "{name}");
        if let (Some(pose), Some(expected)) = (pose, expected_bounds) {
            let [left, top, right, bottom] = pose.bounds;
            assert!(left >= 0.0 && right <= drawing.width() as f32);
            assert!(top >= 0.0 && bottom <= drawing.height() as f32);
            let overlap_width = (right.min(expected[2]) - left.max(expected[0])).max(0.0);
            let overlap_height = (bottom.min(expected[3]) - top.max(expected[1])).max(0.0);
            let overlap = overlap_width * overlap_height;
            let union = (right - left) * (bottom - top)
                + (expected[2] - expected[0]) * (expected[3] - expected[1])
                - overlap;
            assert!(overlap / union >= 0.5, "{name}: {:?}", pose.bounds);
            assert!(
                pose.keypoints
                    .iter()
                    .filter(|point| point.confidence >= 0.25)
                    .count()
                    >= 8
            );
        }
    }
    Ok(())
}
