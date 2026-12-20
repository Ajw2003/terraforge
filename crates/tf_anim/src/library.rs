//! Ready-made poses and starter clips, so a new character can move straight
//! away. They find bones by name, so they also work on imported skeletons
//! with Unity, Mixamo, Blender or Unreal bone names.

use crate::clip::Clip;
use crate::names::humanoid_name;
use crate::pose::Pose;
use crate::rig::BodyType;
use crate::skeleton::Skeleton;
use glam::{EulerRot, Quat, Vec3};
use std::f32::consts::TAU;

/// One instruction in a pose recipe.
#[derive(Clone, Copy, Debug)]
enum Move {
    /// Turn by these angles in degrees, around the model's X, Y and Z axes.
    Turn(f32, f32, f32),
    /// Point the bone in this direction (model space: X left, Y up, Z forward).
    Point(f32, f32, f32),
    /// Move the bone by this share of the skeleton's height (model space). Used for the hips.
    Shift(f32, f32, f32),
}

type Recipe = Vec<(&'static str, Move)>;

/// A named pose that can be applied to a skeleton.
pub struct PoseRecipe {
    pub name: &'static str,
    pub help: &'static str,
    moves: Recipe,
}

/// Guess the body type of a skeleton from its bone names.
pub fn guess_body(skeleton: &Skeleton) -> BodyType {
    let human = skeleton
        .bones
        .iter()
        .filter(|b| b.unity.is_some() || humanoid_name(&b.name).is_some())
        .count();
    if skeleton.find("LeftFrontUpperLeg").is_some() {
        BodyType::FourLegs
    } else if human >= 10 {
        BodyType::TwoLegs
    } else if skeleton.len() == 1 {
        BodyType::OnePiece
    } else {
        BodyType::Chain
    }
}

/// Ready-made poses for this body type.
pub fn poses(body: BodyType) -> Vec<PoseRecipe> {
    match body {
        BodyType::TwoLegs => vec![
            PoseRecipe {
                name: "Arms down",
                help: "Standing up straight with the arms relaxed at the sides.",
                moves: arms_down(),
            },
            PoseRecipe {
                name: "Arms out (T pose)",
                help: "Arms straight out to the sides. Many tools expect this pose.",
                moves: mirror(vec![
                    ("LeftUpperArm", Move::Point(1.0, 0.0, 0.0)),
                    ("LeftLowerArm", Move::Point(1.0, 0.0, 0.0)),
                    ("LeftUpperLeg", Move::Point(0.0, -1.0, 0.0)),
                    ("LeftLowerLeg", Move::Point(0.0, -1.0, 0.0)),
                ]),
            },
            PoseRecipe {
                name: "Sitting",
                help: "Sitting on a seat, thighs level and lower legs straight down.",
                moves: {
                    let mut m = arms_down();
                    m.extend(mirror(vec![
                        ("LeftUpperLeg", Move::Point(0.1, -0.05, 1.0)),
                        ("LeftLowerLeg", Move::Point(0.0, -1.0, 0.1)),
                        ("LeftLowerArm", Move::Point(0.1, -0.3, 1.0)),
                    ]));
                    m.push(("Hips", Move::Shift(0.0, -0.2, 0.0)));
                    m
                },
            },
            PoseRecipe {
                name: "Reaching up",
                help: "Both arms stretched straight up.",
                moves: mirror(vec![
                    ("LeftUpperArm", Move::Point(0.2, 1.0, 0.0)),
                    ("LeftLowerArm", Move::Point(0.1, 1.0, 0.0)),
                ]),
            },
            PoseRecipe {
                name: "Walking step",
                help: "Halfway through a step: left leg forward, right arm forward.",
                moves: walk_frame(1.0),
            },
            PoseRecipe {
                name: "Waving",
                help: "Right hand raised and waving.",
                moves: wave_frame(0.0),
            },
        ],
        BodyType::FourLegs => vec![
            PoseRecipe {
                name: "Sitting",
                help: "Back end down, front legs straight.",
                moves: vec![
                    ("Hips", Move::Turn(20.0, 0.0, 0.0)),
                    ("Spine", Move::Turn(10.0, 0.0, 0.0)),
                    ("LeftBackUpperLeg", Move::Point(0.0, -0.3, 1.0)),
                    ("RightBackUpperLeg", Move::Point(0.0, -0.3, 1.0)),
                    ("LeftBackLowerLeg", Move::Point(0.0, -0.2, -1.0)),
                    ("RightBackLowerLeg", Move::Point(0.0, -0.2, -1.0)),
                    ("LeftFrontUpperLeg", Move::Point(0.0, -1.0, 0.05)),
                    ("RightFrontUpperLeg", Move::Point(0.0, -1.0, 0.05)),
                    ("Neck", Move::Turn(-15.0, 0.0, 0.0)),
                ],
            },
            PoseRecipe {
                name: "Head down",
                help: "Lowers the neck and head, as if sniffing the ground.",
                moves: vec![
                    ("Neck", Move::Turn(40.0, 0.0, 0.0)),
                    ("Head", Move::Turn(15.0, 0.0, 0.0)),
                ],
            },
            PoseRecipe {
                name: "Walking step",
                help: "Left front and right back legs forward.",
                moves: four_leg_walk_frame(1.0),
            },
        ],
        BodyType::Chain => vec![
            PoseRecipe {
                name: "Curl",
                help: "Bends every segment the same way, into a curl.",
                moves: Vec::new(),
            },
            PoseRecipe {
                name: "S shape",
                help: "Bends the front half one way and the back half the other way.",
                moves: Vec::new(),
            },
        ],
        BodyType::OnePiece => vec![PoseRecipe {
            name: "Tipped over",
            help: "Lies the object on its side.",
            moves: vec![("Root", Move::Turn(0.0, 0.0, 90.0))],
        }],
        // A custom creature has no fixed bone names to pose by.
        BodyType::Custom => Vec::new(),
    }
}

/// Apply a ready-made pose, starting from `base`.
pub fn apply_pose(skeleton: &Skeleton, base: &Pose, body: BodyType, recipe: &PoseRecipe) -> Pose {
    match (body, recipe.name) {
        (BodyType::Chain, "Curl") => chain_wave(skeleton, base, |_| 25.0),
        (BodyType::Chain, "S shape") => {
            let n = skeleton.len().max(1) as f32;
            chain_wave(skeleton, base, |k| {
                if (k as f32) < n / 2.0 { 30.0 } else { -30.0 }
            })
        }
        _ => run(skeleton, base, &recipe.moves),
    }
}

/// Clips for a player in Play mode, made for this skeleton: "Run in place"
/// (one stride every 0.7 seconds), "Jump" (leaving the ground, held at the
/// end) and "Fall" (in the air). They don't travel: the player's body moves
/// the character. Bodies that aren't a person get a quicker walk and stand
/// still in the air.
pub fn moving_clips(skeleton: &Skeleton, body: BodyType) -> Vec<Clip> {
    let rest = Pose::rest(skeleton);
    let stride = |frame: fn(f32) -> Recipe, base: &Pose, cycle: f32| -> Vec<(f32, Pose)> {
        (0..=8)
            .map(|k| {
                let phase = ((k % 8) as f32 / 8.0 * TAU).sin();
                (k as f32 * cycle / 8.0, run(skeleton, base, &frame(phase)))
            })
            .collect()
    };
    match body {
        BodyType::TwoLegs => {
            let base = run(skeleton, &rest, &arms_down());
            let jump = [0.0, 0.5, 1.0]
                .map(|t| (t * 0.3, run(skeleton, &base, &jump_frame(t))))
                .to_vec();
            let fall = [(0.0, -1.0), (0.6, 1.0), (1.2, -1.0)]
                .map(|(t, s)| (t, run(skeleton, &base, &fall_frame(s))))
                .to_vec();
            vec![
                Clip::from_poses(
                    "Run in place",
                    skeleton,
                    &stride(run_frame, &base, 0.7),
                    true,
                ),
                Clip::from_poses("Jump", skeleton, &jump, false),
                Clip::from_poses("Fall", skeleton, &fall, true),
            ]
        }
        BodyType::FourLegs => {
            let quick = |p: f32| four_leg_walk_frame(p);
            vec![
                Clip::from_poses("Run in place", skeleton, &stride(quick, &rest, 0.5), true),
                Clip::from_poses("Jump", skeleton, &[(0.0, rest.clone())], false),
                Clip::from_poses("Fall", skeleton, &[(0.0, rest.clone())], true),
            ]
        }
        _ => ["Run in place", "Jump", "Fall"]
            .map(|n| Clip::from_poses(n, skeleton, &[(0.0, rest.clone())], n != "Jump"))
            .to_vec(),
    }
}

/// Starter clips that suit this body type, made for this skeleton.
pub fn starter_clips(skeleton: &Skeleton, body: BodyType) -> Vec<Clip> {
    let rest = Pose::rest(skeleton);
    match body {
        BodyType::TwoLegs => {
            let base = run(skeleton, &rest, &arms_down());
            let at = |moves: Recipe| run(skeleton, &base, &moves);
            let breathe_in = at(vec![
                ("Chest", Move::Turn(-3.0, 0.0, 0.0)),
                ("Head", Move::Turn(2.0, 0.0, 0.0)),
                ("LeftShoulder", Move::Turn(0.0, 0.0, 3.0)),
                ("RightShoulder", Move::Turn(0.0, 0.0, -3.0)),
            ]);
            let walk: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let phase = ((k % 8) as f32 / 8.0 * TAU).sin();
                    (k as f32 * 0.125, at(walk_frame(phase)))
                })
                .collect();
            let wave: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    (
                        k as f32 * 0.25,
                        at(wave_frame(((k % 4) as f32 / 4.0 * TAU).sin())),
                    )
                })
                .collect();
            let look: Vec<(f32, Pose)> = [0.0, 35.0, 35.0, -35.0, -35.0, 0.0]
                .iter()
                .enumerate()
                .map(|(k, &deg)| {
                    (
                        k as f32 * 0.8,
                        at(vec![
                            ("Neck", Move::Turn(0.0, deg * 0.4, 0.0)),
                            ("Head", Move::Turn(0.0, deg * 0.6, 0.0)),
                        ]),
                    )
                })
                .collect();
            vec![
                Clip::from_poses(
                    "Breathe (standing still)",
                    skeleton,
                    &[(0.0, base.clone()), (1.6, breathe_in), (3.2, base.clone())],
                    true,
                ),
                Clip::from_poses("Walk in place", skeleton, &walk, true),
                Clip::from_poses("Wave hello", skeleton, &wave, true),
                Clip::from_poses("Look around", skeleton, &look, true),
            ]
        }
        BodyType::FourLegs => {
            let walk: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let phase = ((k % 8) as f32 / 8.0 * TAU).sin();
                    (
                        k as f32 * 0.125,
                        run(skeleton, &rest, &four_leg_walk_frame(phase)),
                    )
                })
                .collect();
            let wag: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let s = ((k % 8) as f32 / 8.0 * TAU).sin();
                    (
                        k as f32 * 0.1,
                        run(
                            skeleton,
                            &rest,
                            &vec![
                                ("Tail1", Move::Turn(0.0, 20.0 * s, 0.0)),
                                ("Tail2", Move::Turn(0.0, 15.0 * s, 0.0)),
                                ("Tail3", Move::Turn(0.0, 10.0 * s, 0.0)),
                                ("Chest", Move::Turn(-1.5 * s.abs(), 0.0, 0.0)),
                            ],
                        ),
                    )
                })
                .collect();
            vec![
                Clip::from_poses("Walk in place", skeleton, &walk, true),
                Clip::from_poses("Wag and breathe", skeleton, &wag, true),
            ]
        }
        BodyType::Chain => {
            let wiggle: Vec<(f32, Pose)> = (0..=12)
                .map(|k| {
                    let t = k as f32 / 12.0;
                    (
                        t * 1.6,
                        chain_wave(skeleton, &rest, |seg| {
                            22.0 * (t * TAU - seg as f32 * 0.8).sin()
                        }),
                    )
                })
                .collect();
            let sway: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let s = ((k % 8) as f32 / 8.0 * TAU).sin();
                    (k as f32 * 0.4, chain_wave(skeleton, &rest, |_| 6.0 * s))
                })
                .collect();
            vec![
                Clip::from_poses("Wiggle", skeleton, &wiggle, true),
                Clip::from_poses("Gentle sway", skeleton, &sway, true),
            ]
        }
        BodyType::OnePiece => {
            let bob: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let s = ((k % 8) as f32 / 8.0 * TAU).sin();
                    let height = skeleton.bones.first().map_or(1.0, |b| b.tip.length());
                    (
                        k as f32 * 0.25,
                        run(
                            skeleton,
                            &rest,
                            &vec![
                                ("Root", Move::Shift(0.0, 0.08 * height * (s + 1.0), 0.0)),
                                ("Root", Move::Turn(4.0 * s, 0.0, 0.0)),
                            ],
                        ),
                    )
                })
                .collect();
            let spin: Vec<(f32, Pose)> = (0..=4)
                .map(|k| {
                    (
                        k as f32,
                        run(
                            skeleton,
                            &rest,
                            &vec![("Root", Move::Turn(0.0, 90.0 * k as f32, 0.0))],
                        ),
                    )
                })
                .collect();
            vec![
                Clip::from_poses("Bob up and down", skeleton, &bob, true),
                Clip::from_poses("Spin slowly", skeleton, &spin, true),
            ]
        }
        BodyType::Custom => {
            let sway: Vec<(f32, Pose)> = (0..=8)
                .map(|k| {
                    let t = (k % 8) as f32 / 8.0;
                    (k as f32 * 0.3, branch_sway(skeleton, &rest, t))
                })
                .collect();
            vec![Clip::from_poses("Sway", skeleton, &sway, true)]
        }
    }
}

// ---------- Recipes ----------

fn arms_down() -> Recipe {
    mirror(vec![
        ("LeftUpperArm", Move::Point(0.2, -1.0, 0.0)),
        ("LeftLowerArm", Move::Point(0.12, -1.0, 0.08)),
    ])
}

/// `phase` from -1 to 1: 1 = left leg forward.
fn walk_frame(phase: f32) -> Recipe {
    stride_frame(phase, 25.0, 0.6, 0.8)
}

/// A running stride: longer steps, knees higher, arms bent and pumping.
fn run_frame(phase: f32) -> Recipe {
    let mut m = stride_frame(phase, 42.0, 1.1, 1.3);
    m.retain(|(n, _)| !n.ends_with("LowerArm"));
    m.push(("LeftLowerArm", Move::Point(0.1, -0.3, 1.0)));
    m.push(("RightLowerArm", Move::Point(-0.1, -0.3, 1.0)));
    // Leaning into the run.
    m.push(("Spine", Move::Turn(8.0, 0.0, 0.0)));
    m
}

/// Legs tucked and arms up, leaving the ground.
fn jump_frame(tuck: f32) -> Recipe {
    let mut m = mirror(vec![
        ("LeftUpperArm", Move::Point(0.5, 0.4 * tuck - 0.2, 0.4)),
        ("LeftLowerArm", Move::Point(0.3, 0.6 * tuck - 0.1, 0.5)),
    ]);
    m.extend([
        ("LeftUpperLeg", Move::Point(0.0, -1.0, 0.9 * tuck)),
        ("LeftLowerLeg", Move::Point(0.0, -1.0, -0.6 * tuck)),
        ("RightUpperLeg", Move::Point(0.0, -1.0, 0.4 * tuck)),
        ("RightLowerLeg", Move::Point(0.0, -1.0, -0.9 * tuck)),
    ]);
    m
}

/// Falling: arms out for balance, legs ready to land.
fn fall_frame(sway: f32) -> Recipe {
    let mut m = mirror(vec![
        ("LeftUpperArm", Move::Point(1.0, 0.25 + 0.1 * sway, 0.1)),
        ("LeftLowerArm", Move::Point(1.0, 0.35 + 0.1 * sway, 0.2)),
    ]);
    m.extend([
        ("LeftUpperLeg", Move::Point(0.05, -1.0, 0.3)),
        ("LeftLowerLeg", Move::Point(0.0, -1.0, -0.2)),
        ("RightUpperLeg", Move::Point(-0.05, -1.0, 0.1)),
        ("RightLowerLeg", Move::Point(0.0, -1.0, -0.3)),
    ]);
    m
}

/// One stride frame: `swing_deg` is how far each leg swings, `lift` how
/// high the knee comes up, `arms` how much the arms swing.
fn stride_frame(phase: f32, swing_deg: f32, lift: f32, arms: f32) -> Recipe {
    let swing = swing_deg.to_radians() * phase;
    let leg = |s: f32| Move::Point(0.0, -swing.cos(), (swing * s).sin());
    let knee = |s: f32| {
        // Bend the knee most while the leg passes under the body going forward.
        let lift = (1.0 - phase.abs()) * lift * if s * phase >= 0.0 { 1.0 } else { 0.2 };
        Move::Point(0.0, -1.0, (swing * s).sin() * 0.3 - lift)
    };
    let arm = |s: f32| Move::Point(0.2 * s, -1.0, -(swing * s).sin() * arms);
    vec![
        ("LeftUpperLeg", leg(1.0)),
        ("LeftLowerLeg", knee(1.0)),
        ("RightUpperLeg", leg(-1.0)),
        ("RightLowerLeg", knee(-1.0)),
        ("LeftUpperArm", arm(1.0)),
        ("RightUpperArm", arm(-1.0)),
        ("LeftLowerArm", Move::Point(0.15, -1.0, 0.3)),
        ("RightLowerArm", Move::Point(-0.15, -1.0, 0.3)),
        (
            "Hips",
            Move::Shift(0.0, -0.02 * (1.0 - phase.abs()) - 0.01, 0.0),
        ),
        ("Chest", Move::Turn(0.0, 6.0 * phase, 0.0)),
    ]
}

fn wave_frame(swing: f32) -> Recipe {
    let mut m = mirror(vec![
        ("LeftUpperArm", Move::Point(0.2, -1.0, 0.0)),
        ("LeftLowerArm", Move::Point(0.12, -1.0, 0.08)),
    ]);
    m.push(("RightUpperArm", Move::Point(-1.0, 0.45, 0.15)));
    m.push(("RightLowerArm", Move::Point(-0.1 - 0.45 * swing, 1.0, 0.1)));
    m
}

fn four_leg_walk_frame(phase: f32) -> Recipe {
    let swing = 20.0f32.to_radians() * phase;
    let leg = |s: f32| Move::Point(0.0, -swing.cos(), (swing * s).sin());
    vec![
        ("LeftFrontUpperLeg", leg(1.0)),
        ("RightBackUpperLeg", leg(1.0)),
        ("RightFrontUpperLeg", leg(-1.0)),
        ("LeftBackUpperLeg", leg(-1.0)),
        ("LeftFrontLowerLeg", leg(1.0)),
        ("RightBackLowerLeg", leg(1.0)),
        ("RightFrontLowerLeg", leg(-1.0)),
        ("LeftBackLowerLeg", leg(-1.0)),
        ("Neck", Move::Turn(3.0 * phase, 0.0, 0.0)),
    ]
}

/// Add the right-side copy of every left-side move.
fn mirror(left: Recipe) -> Recipe {
    let mut out = left.clone();
    for (name, m) in left {
        let Some(rest) = name.strip_prefix("Left") else {
            continue;
        };
        let right: &'static str = match rest {
            "UpperArm" => "RightUpperArm",
            "LowerArm" => "RightLowerArm",
            "Hand" => "RightHand",
            "Shoulder" => "RightShoulder",
            "UpperLeg" => "RightUpperLeg",
            "LowerLeg" => "RightLowerLeg",
            "Foot" => "RightFoot",
            "Toes" => "RightToes",
            _ => continue,
        };
        let flipped = match m {
            Move::Turn(x, y, z) => Move::Turn(x, -y, -z),
            Move::Point(x, y, z) => Move::Point(-x, y, z),
            Move::Shift(x, y, z) => Move::Shift(-x, y, z),
        };
        out.push((right, flipped));
    }
    out
}

/// Which recipe name each bone answers to.
fn recipe_names(skeleton: &Skeleton) -> Vec<String> {
    skeleton
        .bones
        .iter()
        .map(|b| {
            b.unity
                .clone()
                .or_else(|| humanoid_name(&b.name).map(String::from))
                .unwrap_or_else(|| b.name.clone())
        })
        .collect()
}

fn run(skeleton: &Skeleton, base: &Pose, moves: &Recipe) -> Pose {
    let names = recipe_names(skeleton);
    let mut pose = base.clone();
    // Parents first, so children's directions are set after their parents move.
    for (i, name) in names.iter().enumerate() {
        for (_, m) in moves.iter().filter(|(n, _)| n == name) {
            match *m {
                Move::Turn(x, y, z) => {
                    let q = Quat::from_euler(
                        EulerRot::XYZ,
                        x.to_radians(),
                        y.to_radians(),
                        z.to_radians(),
                    );
                    pose.rotate_world(skeleton, i, q);
                }
                Move::Point(x, y, z) => {
                    let (start, end) = pose.bone_segments(skeleton)[i];
                    if let (Some(from), Some(to)) = (
                        (end - start).try_normalize(),
                        Vec3::new(x, y, z).try_normalize(),
                    ) {
                        let q = Quat::from_rotation_arc(from, to);
                        pose.rotate_world(skeleton, i, q);
                    }
                }
                Move::Shift(x, y, z) => {
                    // Shifts are a share of the skeleton's height, so they suit any size.
                    let h = skeleton_height(skeleton);
                    pose.local[i].translation += Vec3::new(x, y, z) * h;
                }
            }
        }
    }
    pose
}

fn skeleton_height(skeleton: &Skeleton) -> f32 {
    let segs = Pose::rest(skeleton).bone_segments(skeleton);
    let (lo, hi) = segs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (a, b)| {
        (lo.min(a.y).min(b.y), hi.max(a.y).max(b.y))
    });
    (hi - lo).max(0.1)
}

/// Bend each chain segment by `angle(segment number)` degrees, around the
/// axis that suits the chain: side to side for lying chains, sideways for
/// standing ones.
/// A gentle sway for any shape: every bone turns a little, side to side, and
/// bones further from the first one move a little later, so heads, wings and
/// tails ripple. `t` runs from 0 to 1 over one sway.
fn branch_sway(skeleton: &Skeleton, base: &Pose, t: f32) -> Pose {
    let mut depth = vec![0usize; skeleton.len()];
    for i in 0..skeleton.len() {
        depth[i] = skeleton.bones[i]
            .parent
            .map_or(0, |p| depth.get(p).copied().unwrap_or(0) + 1);
    }
    let mut pose = base.clone();
    for (i, bone) in skeleton.bones.iter().enumerate() {
        let d = depth[i] as f32;
        let along = bone.tip.normalize_or(Vec3::Y);
        let axis = if along.y.abs() > 0.7 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let deg = if bone.parent.is_none() { 2.0 } else { 4.0 } * (t * TAU - 0.7 * d).sin();
        pose.rotate_world(skeleton, i, Quat::from_axis_angle(axis, deg.to_radians()));
    }
    pose
}

fn chain_wave(skeleton: &Skeleton, base: &Pose, angle: impl Fn(usize) -> f32) -> Pose {
    let segs = Pose::rest(skeleton).bone_segments(skeleton);
    let dir = segs
        .iter()
        .fold(Vec3::ZERO, |acc, (a, b)| acc + (*b - *a))
        .normalize_or(Vec3::Y);
    let axis = if dir.y.abs() > 0.7 { Vec3::Z } else { Vec3::Y };
    let mut pose = base.clone();
    for i in 0..skeleton.len() {
        let q = Quat::from_axis_angle(axis, angle(i).to_radians());
        pose.rotate_world(skeleton, i, q);
    }
    pose
}
