use image::RgbaImage;

use super::{AnimalFit, Bone, Run, Silhouette};

const JOINTS: [(&str, Option<usize>); 14] = [
    ("torso", None),
    ("head", Some(0)),
    ("left_wing_root", Some(0)),
    ("left_wing_elbow", Some(2)),
    ("left_wing_tip", Some(3)),
    ("right_wing_root", Some(0)),
    ("right_wing_elbow", Some(5)),
    ("right_wing_tip", Some(6)),
    ("left_leg_root", Some(0)),
    ("left_leg_knee", Some(8)),
    ("left_leg_foot", Some(9)),
    ("right_leg_root", Some(0)),
    ("right_leg_knee", Some(11)),
    ("right_leg_foot", Some(12)),
];

const RATIOS: [[f64; 2]; JOINTS.len()] = [
    [0.50, 0.55],
    [0.50, 0.14],
    [0.37, 0.36],
    [0.22, 0.36],
    [0.04, 0.52],
    [0.63, 0.36],
    [0.78, 0.36],
    [0.96, 0.52],
    [0.43, 0.72],
    [0.41, 0.83],
    [0.39, 0.96],
    [0.57, 0.72],
    [0.59, 0.83],
    [0.61, 0.96],
];

pub(super) fn fit(texture: &RgbaImage) -> Option<AnimalFit> {
    let shape = Silhouette::new(texture)?;
    let [left, right, top, bottom] = [shape.left, shape.right, shape.top, shape.bottom];
    let width = f64::from(right - left);
    let height = f64::from(bottom - top);
    let [left, right, top] = [left, right, top].map(f64::from);
    let mut positions = RATIOS.map(|[x, y]| [left + width * x, top + height * y]);
    let mut uncertain = [true; JOINTS.len()];

    let body_y = (top + height * 0.55).round();
    let body_x = (left + right) / 2.0;
    let head_y = (top + height * 0.11).round() as u32;
    if let Some(head) = shape.rows[head_y as usize]
        .iter()
        .max_by_key(|run| run.width())
    {
        positions[1] = [head.center(), f64::from(head_y)];
        uncertain[1] = false;
    }
    if let Some(body) = shape.nearest_on_row(body_y as u32, body_x) {
        positions[0] = body;
        uncertain[0] = false;
    }

    if let Some((foot_y, feet)) = shape.feet(2) {
        let foot_y = f64::from(foot_y);
        match feet.as_slice() {
            [left, right] => {
                fit_leg(&shape, &mut positions, &mut uncertain, 8, *left, foot_y);
                fit_leg(&shape, &mut positions, &mut uncertain, 11, *right, foot_y);
            }
            [foot] => {
                let index = if foot.center() < body_x { 8 } else { 11 };
                fit_leg(&shape, &mut positions, &mut uncertain, index, *foot, foot_y);
            }
            _ => {}
        }
    }

    for (root, sign, edge, leg_knee) in [(2, -1.0, left, 9), (5, 1.0, right, 12)] {
        let head_x = positions[1][0];
        let span = sign * (edge - head_x);
        if !uncertain[1] && span < 0.65 * (width - span) {
            continue;
        }

        let tip_x = edge - sign * (0.035 * width).round();
        let root_x = (body_x + sign * width * 0.12).round();
        let root_y = (top + height * 0.34).round();
        let Some((wing, tip_is_uncertain)) = fit_wing(texture, [root_x, root_y], tip_x) else {
            continue;
        };
        let [_, [elbow_x, _], [_, tip_y]] = wing;
        positions[root..root + 3].copy_from_slice(&wing);
        uncertain[root..root + 3].copy_from_slice(&[false, false, tip_is_uncertain]);

        let contact_y = (tip_y + 0.04 * height).round() as u32;
        let contact_x = ((tip_x + elbow_x) / 2.0).round() as u32;
        if tip_y > body_y
            && texture
                .get_pixel_checked(contact_x, contact_y)
                .is_some_and(|pixel| pixel[3] != 0)
        {
            uncertain[root + 1..root + 3].fill(true);
            uncertain[leg_knee] = true;
        }
    }

    Some(AnimalFit {
        bones: JOINTS
            .into_iter()
            .zip(positions)
            .map(|((name, parent), position)| Bone {
                name,
                parent,
                position,
            })
            .collect(),
        uncertain_joints: JOINTS
            .into_iter()
            .zip(uncertain)
            .filter_map(|((name, _), uncertain)| uncertain.then_some(name))
            .collect(),
        layers: vec![
            vec![8, 9, 10],
            vec![11, 12, 13],
            vec![0, 1],
            vec![2, 3, 4],
            vec![5, 6, 7],
        ],
    })
}

fn fit_wing(
    texture: &RgbaImage,
    [root_x, root_guess]: [f64; 2],
    tip_x: f64,
) -> Option<([[f64; 2]; 3], bool)> {
    let tip_runs = column(texture, tip_x);
    let tip_y = tip_runs.iter().max_by_key(|run| run.width())?.center();
    let root_y = column(texture, root_x)
        .iter()
        .map(|run| root_guess.clamp(f64::from(run.start), f64::from(run.end)))
        .min_by(|a, b| (a - root_guess).abs().total_cmp(&(b - root_guess).abs()))?;
    let elbow_x = (root_x + (tip_x - root_x) * 0.43).round();
    let elbow_guess = root_y + (tip_y - root_y) * 0.43;
    let elbow_y = column(texture, elbow_x)
        .iter()
        .map(|run| run.center())
        .min_by(|a, b| (a - elbow_guess).abs().total_cmp(&(b - elbow_guess).abs()))?;
    Some((
        [[root_x, root_y], [elbow_x, elbow_y], [tip_x, tip_y]],
        tip_runs.len() > 1,
    ))
}

fn fit_leg(
    shape: &Silhouette,
    positions: &mut [[f64; 2]; JOINTS.len()],
    uncertain: &mut [bool; JOINTS.len()],
    root: usize,
    foot: Run,
    foot_y: f64,
) {
    let x = foot.center();
    let height = f64::from(shape.bottom - shape.top);
    let root_y = (positions[0][1] + height * 0.18).round().min(foot_y);
    let knee_y = ((root_y + foot_y) / 2.0).floor();
    positions[root + 2] = [x, foot_y];
    uncertain[root + 2] = false;
    for (joint, y) in [(root, root_y), (root + 1, knee_y)] {
        if let Some(point) = shape.nearest_on_row(y as u32, x) {
            positions[joint] = point;
            uncertain[joint] = false;
        }
    }
}

fn column(texture: &RgbaImage, x: f64) -> Vec<Run> {
    let x = x as u32;
    let mut runs: Vec<Run> = Vec::new();
    for y in 0..texture.height() {
        if texture.get_pixel(x, y)[3] == 0 {
            continue;
        }
        if let Some(last) = runs.last_mut().filter(|last| last.end + 1 == y) {
            last.end = y;
        } else {
            runs.push(Run { start: y, end: y });
        }
    }
    runs
}
