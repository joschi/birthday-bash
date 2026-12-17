use image::RgbaImage;

use super::Bone;

mod winged;

pub(super) fn fit_winged(texture: &RgbaImage) -> Option<AnimalFit> {
    winged::fit(texture)
}

pub(super) struct AnimalFit {
    pub bones: Vec<Bone>,
    pub uncertain_joints: Vec<&'static str>,
    pub layers: Vec<Vec<usize>>,
}

#[derive(Clone, Copy)]
pub(super) struct Run {
    pub start: u32,
    pub end: u32,
}

impl Run {
    pub fn width(self) -> u32 {
        self.end - self.start + 1
    }

    pub fn center(self) -> f64 {
        f64::from(self.start + self.end) / 2.0
    }

    fn distance(self, x: f64) -> f64 {
        (f64::from(self.start) - x)
            .max(x - f64::from(self.end))
            .max(0.0)
    }
}

pub(super) struct Silhouette {
    pub rows: Vec<Vec<Run>>,
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

impl Silhouette {
    pub fn new(texture: &RgbaImage) -> Option<Self> {
        let rows: Vec<_> = texture
            .rows()
            .map(|pixels| {
                let mut runs: Vec<Run> = Vec::new();
                for (x, pixel) in (0..texture.width()).zip(pixels) {
                    if pixel[3] == 0 {
                        continue;
                    }
                    if let Some(run) = runs.last_mut().filter(|run| run.end + 1 == x) {
                        run.end = x;
                    } else {
                        runs.push(Run { start: x, end: x });
                    }
                }
                runs
            })
            .collect();
        let top = rows.iter().position(|row| !row.is_empty())? as u32;
        let bottom = rows.iter().rposition(|row| !row.is_empty())? as u32;
        let left = rows
            .iter()
            .filter_map(|row| row.first().map(|run| run.start))
            .min()?;
        let right = rows
            .iter()
            .filter_map(|row| row.last().map(|run| run.end))
            .max()?;
        Some(Self {
            rows,
            left,
            right,
            top,
            bottom,
        })
    }

    pub fn feet(&self, count: usize) -> Option<(u32, Vec<Run>)> {
        let height = f64::from(self.bottom - self.top);
        let start = self.bottom - (height * 0.20).round() as u32;
        let end = self.bottom - (height * 0.035).round() as u32;
        let mut candidates = vec![Vec::new(); count + 1];
        for y in start..=end {
            let runs = &self.rows[y as usize];
            if (1..=count).contains(&runs.len()) {
                candidates[runs.len()].push(y);
            }
        }
        let (_, rows) = candidates
            .iter()
            .enumerate()
            .skip(1)
            .max_by_key(|(count, rows)| (rows.len(), *count))?;
        let y = *rows.get(rows.len() * 3 / 4)?;
        Some((y, self.rows[y as usize].clone()))
    }

    pub fn nearest_on_row(&self, y: u32, x: f64) -> Option<[f64; 2]> {
        self.rows
            .get(y as usize)?
            .iter()
            .min_by(|a, b| a.distance(x).total_cmp(&b.distance(x)))
            .map(|run| {
                let inset = f64::from((run.width() - 1).min(6)) / 2.0;
                [
                    x.clamp(f64::from(run.start) + inset, f64::from(run.end) - inset),
                    f64::from(y),
                ]
            })
    }
}

const LEGS: [[&str; 3]; 4] = [
    ["leg_1_root", "leg_1_knee", "leg_1_foot"],
    ["leg_2_root", "leg_2_knee", "leg_2_foot"],
    ["leg_3_root", "leg_3_knee", "leg_3_foot"],
    ["leg_4_root", "leg_4_knee", "leg_4_foot"],
];

pub(super) fn fit_four_leg(texture: &RgbaImage) -> Option<AnimalFit> {
    let silhouette = Silhouette::new(texture)?;
    let height = f64::from(silhouette.bottom - silhouette.top);
    let at = |fraction: f64| silhouette.top + (height * fraction).round() as u32;
    let width = f64::from(silhouette.right - silhouette.left);
    let x_at = |fraction| f64::from(silhouette.left) + width * fraction;

    let torso = (at(0.30)..=at(0.72))
        .flat_map(|y| silhouette.rows[y as usize].iter().map(move |run| (y, run)))
        .max_by_key(|(y, run)| (run.width(), std::cmp::Reverse(*y)))
        .map(|(y, run)| [run.center(), f64::from(y)]);
    let head_row = at(0.11);
    let head = silhouette.rows[head_row as usize]
        .iter()
        .max_by_key(|run| run.width())
        .map(|run| [run.center(), f64::from(head_row)]);
    let mut uncertain_joints = Vec::new();
    if torso.is_none() {
        uncertain_joints.push("torso");
    }
    if head.is_none() {
        uncertain_joints.push("head");
    }
    let torso = torso.unwrap_or([x_at(0.5), f64::from(at(0.5))]);
    let mut bones = vec![
        Bone {
            name: "torso",
            parent: None,
            position: torso,
        },
        Bone {
            name: "head",
            parent: Some(0),
            position: head.unwrap_or([x_at(0.5), f64::from(head_row)]),
        },
    ];

    let (foot_y, feet) = silhouette.feet(4).unwrap_or((at(0.95), Vec::new()));
    let defaults = [0.20, 0.40, 0.61, 0.81].map(x_at);
    let slots = (0u8..16)
        .filter(|bits| bits.count_ones() as usize == feet.len())
        .map(|bits| {
            (0..4)
                .filter(|index| bits & (1 << index) != 0)
                .collect::<Vec<_>>()
        })
        .min_by(|a, b| {
            let distance = |slots: &[usize]| {
                slots
                    .iter()
                    .zip(&feet)
                    .map(|(&slot, run)| (defaults[slot] - run.center()).abs())
                    .sum::<f64>()
            };
            distance(a).total_cmp(&distance(b))
        })
        .expect("At most four runs");
    let root_y = (torso[1] as u32 + (height * 0.07).round() as u32).min(foot_y);
    let knee_y = (root_y + foot_y) / 2;
    let mut touching = [false; 4];
    for (pair, runs) in slots.windows(2).zip(feet.windows(2)) {
        let left = runs[0].center();
        let right = runs[1].center();
        if (knee_y..foot_y).any(|y| {
            silhouette.rows[y as usize]
                .iter()
                .any(|run| f64::from(run.start) <= left && right <= f64::from(run.end))
        }) {
            touching[pair[0]] = true;
            touching[pair[1]] = true;
        }
    }
    for (index, names) in LEGS.iter().enumerate() {
        let x = slots
            .iter()
            .position(|&slot| slot == index)
            .map(|i| feet[i].center());
        let points = [
            x.and_then(|x| silhouette.nearest_on_row(root_y, x)),
            x.and_then(|x| silhouette.nearest_on_row(knee_y, x)),
            x.map(|x| [x, f64::from(foot_y)]),
        ];
        for (part, ((&name, position), y)) in names
            .iter()
            .zip(points)
            .zip([root_y, knee_y, foot_y])
            .enumerate()
        {
            if position.is_none() || (part == 1 && touching[index]) {
                uncertain_joints.push(name);
            }
            bones.push(Bone {
                name,
                parent: Some(if part == 0 { 0 } else { bones.len() - 1 }),
                position: position.unwrap_or([defaults[index], f64::from(y)]),
            });
        }
    }

    Some(AnimalFit {
        bones,
        uncertain_joints,
        layers: vec![
            vec![5, 6, 7],
            vec![11, 12, 13],
            vec![2, 0, 11],
            vec![0, 1],
            vec![2, 3, 4],
            vec![8, 9, 10],
        ],
    })
}
