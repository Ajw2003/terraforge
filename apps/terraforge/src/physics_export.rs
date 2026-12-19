//! An object's physics as the exports write it: in `objects.json` for Unity
//! and as `extras.terraforge_physics` on glTF nodes. The format is described
//! in docs/PHYSICS.md.

use serde::Serialize;
use tf_engines::ObjectPhysics;
use tf_physics::{Moves, Resolved};

/// One library object's physics. Shapes are in the model's own space, in
/// TerraForge's axes, before a placed copy's size.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhysicsInfo {
    pub solid: bool,
    pub trigger_zone: bool,
    /// `stays_still`, `pushed_by_physics` or `moved_by_logic`.
    pub moves: &'static str,
    pub weight_kg: f32,
    /// 0 to 1.
    pub bounce: f32,
    /// 0 to 1.
    pub grip: f32,
    pub can_skip_on_water: bool,
    pub shape: ShapeInfo,
}

/// The collision shape. `hull` and `mesh` use the object's own mesh: `hull`
/// wrapped tightly with no dents (a convex collider), `mesh` its triangles.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShapeInfo {
    Box {
        center: [f32; 3],
        size: [f32; 3],
    },
    Ball {
        center: [f32; 3],
        radius: f32,
    },
    /// Upright. `height` counts both rounded ends, as Unity and Godot do.
    Capsule {
        center: [f32; 3],
        radius: f32,
        height: f32,
    },
    Hull,
    Mesh,
}

pub fn moves_key(m: Moves) -> &'static str {
    match m {
        Moves::StaysStill => "stays_still",
        Moves::PushedByPhysics => "pushed_by_physics",
        Moves::MovedByLogic => "moved_by_logic",
    }
}

impl PhysicsInfo {
    pub fn new(p: &ObjectPhysics) -> Self {
        let s = &p.settings;
        Self {
            solid: s.solid,
            trigger_zone: s.trigger_zone,
            moves: moves_key(s.moves),
            weight_kg: s.weight_kg,
            bounce: s.bounce,
            grip: s.grip,
            can_skip_on_water: s.can_skip_on_water,
            shape: match &p.shape {
                Resolved::Box { center, half } => ShapeInfo::Box {
                    center: center.to_array(),
                    size: (*half * 2.0).to_array(),
                },
                Resolved::Ball { center, radius } => ShapeInfo::Ball {
                    center: center.to_array(),
                    radius: *radius,
                },
                Resolved::Capsule {
                    center,
                    half_height,
                    radius,
                } => ShapeInfo::Capsule {
                    center: center.to_array(),
                    radius: *radius,
                    height: 2.0 * (half_height + radius),
                },
                Resolved::Hull(_) => ShapeInfo::Hull,
                Resolved::Mesh { .. } => ShapeInfo::Mesh,
            },
        }
    }

    /// The physics of a library object, or `None` when it takes no part.
    pub fn for_asset(
        physics: &crate::physics_ui::PhysicsState,
        a: &tf_assets::Asset,
    ) -> Option<Self> {
        let settings = physics.get(&a.key, Some(a.category));
        ObjectPhysics::for_mesh(&settings, &a.mesh).map(|p| Self::new(&p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::glam::Vec3;

    #[test]
    fn writes_plain_words_and_full_sizes() {
        let p = ObjectPhysics {
            settings: tf_physics::Settings {
                moves: Moves::PushedByPhysics,
                ..Default::default()
            },
            shape: Resolved::Capsule {
                center: Vec3::Y,
                half_height: 0.5,
                radius: 0.25,
            },
        };
        let json = serde_json::to_value(PhysicsInfo::new(&p)).unwrap();
        assert_eq!(json["moves"], "pushed_by_physics");
        assert_eq!(json["shape"]["kind"], "capsule");
        assert_eq!(json["shape"]["height"], 1.5);
        assert_eq!(json["shape"]["center"][1], 1.0);
        let b = ObjectPhysics {
            settings: tf_physics::Settings::default(),
            shape: Resolved::Box {
                center: Vec3::ZERO,
                half: Vec3::new(1.0, 2.0, 3.0),
            },
        };
        let json = serde_json::to_value(PhysicsInfo::new(&b)).unwrap();
        assert_eq!(json["shape"]["size"], serde_json::json!([2.0, 4.0, 6.0]));
    }
}
