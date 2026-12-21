use std::path::Path;
use std::time::{Duration, Instant};

use birthday_bash::{BoundingBox, OrtPoseDetector, PoseDetector};
use image::{Rgb, RgbImage, imageops};

#[test]
fn maps_a_pose_from_model_coordinates_to_the_drawing() -> anyhow::Result<()> {
    let detector = OrtPoseDetector::load("tests/fixtures/pose/contract.onnx")?;
    let drawing = RgbImage::from_pixel(100, 50, Rgb([255; 3]));
    let pose = detector.detect(&drawing)?.expect("one detection");
    assert_eq!(
        pose.bounds,
        BoundingBox {
            left: 25.0,
            top: 0.0,
            right: 75.0,
            bottom: 50.0,
        }
    );
    assert_eq!(pose.keypoints.len(), 17);
    assert_eq!([pose.keypoints[0].x, pose.keypoints[0].y], [50.0, 25.0]);
    assert_eq!(pose.keypoints[0].confidence, 0.75);
    Ok(())
}

#[test]
fn rejects_scores_below_the_model_cutoff() -> anyhow::Result<()> {
    let detector = OrtPoseDetector::load("tests/fixtures/pose/contract-confidence.onnx")?;
    let drawing = RgbImage::from_pixel(100, 50, Rgb([255; 3]));
    assert!(detector.detect(&drawing)?.is_none());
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
    let joints = [
        [170., 187.],
        [217., 75.],
        [135., 136.],
        [236., 190.],
        [89., 178.],
        [190., 257.],
        [140., 257.],
        [236., 273.],
        [106., 277.],
        [273., 277.],
        [73., 306.],
        [190., 340.],
        [140., 336.],
        [186., 386.],
        [131., 378.],
        [160., 432.],
        [98., 411.],
    ];
    let height = upright.height() as f32;
    let rotated_bounds = [height - bounds[3], bounds[0], height - bounds[1], bounds[2]];
    let rotated_joints = joints.map(|[x, y]| [height - y, x]);
    for (name, drawing, expected) in [
        ("upright", upright, Some((bounds, joints))),
        ("shadowed", shadowed, Some((bounds, joints))),
        ("rotated", rotated, Some((rotated_bounds, rotated_joints))),
        ("non-humanoid", non_humanoid, None),
        ("blank", blank, None),
    ] {
        let start = Instant::now();
        let pose = detector.detect(&drawing)?;
        let elapsed = start.elapsed();
        eprintln!("{name}: {:.2} ms", elapsed.as_secs_f64() * 1_000.0);
        assert!(elapsed < Duration::from_millis(50), "{name}: {elapsed:?}");
        assert_eq!(pose.is_some(), expected.is_some(), "{name}: {pose:?}");
        if let (Some(pose), Some((expected, joints))) = (pose, expected) {
            let BoundingBox {
                left,
                top,
                right,
                bottom,
            } = pose.bounds;
            assert!(left >= 0.0 && right <= drawing.width() as f32);
            assert!(top >= 0.0 && bottom <= drawing.height() as f32);
            let overlap_width = (right.min(expected[2]) - left.max(expected[0])).max(0.0);
            let overlap_height = (bottom.min(expected[3]) - top.max(expected[1])).max(0.0);
            let overlap = overlap_width * overlap_height;
            let union = (right - left) * (bottom - top)
                + (expected[2] - expected[0]) * (expected[3] - expected[1])
                - overlap;
            assert!(overlap / union >= 0.5, "{name}: {:?}", pose.bounds);
            let tolerance = 0.2 * (expected[2] - expected[0]).max(expected[3] - expected[1]);
            let joints_near_annotation = pose
                .keypoints
                .iter()
                .zip(joints)
                .filter(|(point, [x, y])| {
                    point.confidence >= 0.25 && (point.x - x).hypot(point.y - y) <= tolerance
                })
                .count();
            assert!(
                joints_near_annotation >= 8,
                "{name}: {joints_near_annotation} joints near annotation"
            );
        }
    }
    Ok(())
}
