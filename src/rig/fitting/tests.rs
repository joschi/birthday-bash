use image::{RgbImage, Rgba, RgbaImage};

use super::{FitMode, FitSettings, fit};
use crate::rig::RigKind;
use crate::{BoundingBox, Keypoint, PoseDetection, PoseDetector};

struct FixedPose(PoseDetection);

impl PoseDetector for FixedPose {
    fn detect(&self, _: &RgbImage) -> anyhow::Result<Option<PoseDetection>> {
        Ok(Some(self.0.clone()))
    }
}

fn drawing() -> RgbaImage {
    RgbaImage::from_fn(120, 120, |x, y| {
        let gray = if (30..90).contains(&x) && (20..100).contains(&y) {
            0
        } else {
            255
        };
        Rgba([gray, gray, gray, 255])
    })
}

fn torso_pose() -> FixedPose {
    FixedPose(PoseDetection {
        bounds: BoundingBox {
            left: 30.0,
            top: 20.0,
            right: 90.0,
            bottom: 100.0,
        },
        confidence: 0.9,
        keypoints: std::array::from_fn(|index| Keypoint {
            x: if index % 2 == 0 { 53.0 } else { 67.0 },
            y: match index {
                0..=4 => 30.0,
                5..=10 => 42.0,
                _ => 75.0,
            },
            confidence: if matches!(index, 0..=6 | 11 | 12) {
                0.9
            } else {
                0.2
            },
        }),
    })
}

#[test]
fn the_new_character_fit_uses_a_confident_torso_with_weak_limbs() {
    let pose = torso_pose();
    let settings = FitSettings::default();

    let original = fit(drawing(), &pose, &settings, FitMode::Original).unwrap();
    assert!(matches!(original.rig.kind, RigKind::Wobble));

    let new_character = fit(drawing(), &pose, &settings, FitMode::NewCharacter).unwrap();
    assert!(matches!(new_character.rig.kind, RigKind::Humanoid));
    assert!(new_character.rig.uncertain_joints.contains(&"left_wrist"));
    assert!(!new_character.rig.uncertain_joints.contains(&"nose"));
}

#[test]
fn animal_presets_require_the_new_character_fit() {
    for (bytes, preset) in [
        (
            include_bytes!("../../../tests/fixtures/animal-rig/dog.png").as_slice(),
            RigKind::FourLeg,
        ),
        (
            include_bytes!("../../../tests/fixtures/animal-rig/bird.png").as_slice(),
            RigKind::Winged,
        ),
    ] {
        let drawing = crate::drawing::normalize(bytes).unwrap().0;
        let settings = FitSettings {
            rig_type: Some(preset),
            ..FitSettings::default()
        };
        let detector = crate::StubPoseDetector;
        let fitted = fit(drawing.clone(), &detector, &settings, FitMode::NewCharacter).unwrap();
        assert_eq!(fitted.rig.kind.as_str(), preset.as_str());
        assert!(fit(drawing, &detector, &settings, FitMode::Original).is_none());
    }
}

#[test]
fn confident_joints_outside_the_cutout_do_not_select_a_humanoid_rig() {
    let mut pose = torso_pose();
    for joint in &mut pose.0.keypoints {
        joint.x = 10.0;
        joint.confidence = 0.9;
    }
    for mode in [FitMode::Original, FitMode::NewCharacter] {
        let fitted = fit(drawing(), &pose, &FitSettings::default(), mode).unwrap();
        assert!(fitted.origin[0] > 10);
        assert!(matches!(fitted.rig.kind, RigKind::Wobble));
    }
}

#[test]
fn moving_an_uncertain_joint_sets_its_position_and_clears_the_mark() {
    let pose = torso_pose();
    let settings = FitSettings {
        nudged_joints: [("left_wrist".to_owned(), [78.0, 62.0])].into(),
        ..FitSettings::default()
    };

    let fitted = fit(drawing(), &pose, &settings, FitMode::NewCharacter).unwrap();
    let wrist = fitted
        .rig
        .bones
        .iter()
        .find(|bone| bone.name == "left_wrist")
        .unwrap();
    let [x, y] = fitted.origin.map(f64::from);
    assert_eq!(wrist.position, [78.0 - x, 62.0 - y]);
    assert!(!fitted.rig.uncertain_joints.contains(&"left_wrist"));
}
