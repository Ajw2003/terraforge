//! The physics settings people see in the Inspector, in plain words.

use serde::{Deserialize, Serialize};

/// What shape stands in for the object when things bump into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    /// TerraForge picks a box, a capsule or a wrapped shape from the model.
    #[default]
    Automatic,
    Box,
    Ball,
    Capsule,
    /// The model's real triangles. Only for things that stay still.
    Exact,
}

impl Shape {
    pub const ALL: [Self; 5] = [
        Self::Automatic,
        Self::Box,
        Self::Ball,
        Self::Capsule,
        Self::Exact,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Box => "Box",
            Self::Ball => "Ball",
            Self::Capsule => "Capsule",
            Self::Exact => "Exact",
        }
    }
}

/// How the object moves while playing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Moves {
    /// Never moves: rocks, buildings, the ground.
    #[default]
    StaysStill,
    /// Falls, rolls and gets pushed around.
    PushedByPhysics,
    /// Moved by game rules, and pushes things out of its way.
    MovedByLogic,
}

impl Moves {
    pub const ALL: [Self; 3] = [Self::StaysStill, Self::PushedByPhysics, Self::MovedByLogic];

    pub fn word(self) -> &'static str {
        match self {
            Self::StaysStill => "Stays still",
            Self::PushedByPhysics => "Pushed by physics",
            Self::MovedByLogic => "Moved by logic",
        }
    }
}

/// Physics settings for one object (every copy of a Library object shares them).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Things bump into it. Off for grass and flowers.
    pub solid: bool,
    pub shape: Shape,
    pub moves: Moves,
    /// Only used when Pushed by physics.
    pub weight_kg: f32,
    /// 0 = lands dead, 1 = bounces back as high as it fell.
    pub bounce: f32,
    /// Friction: 0 = slides like ice, 1 = sticks.
    pub grip: f32,
    /// An invisible area that notices when something enters or leaves.
    /// Nothing bumps into a trigger zone.
    pub trigger_zone: bool,
    /// Skips across water when it hits it fast and flat.
    pub can_skip_on_water: bool,
    /// Its layer, 0 to 31 ([`crate::Layers`]), as Unity's `gameObject.layer`.
    pub layer: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            solid: true,
            shape: Shape::Automatic,
            moves: Moves::StaysStill,
            weight_kg: 10.0,
            bounce: 0.1,
            grip: 0.6,
            trigger_zone: false,
            can_skip_on_water: false,
            layer: 0,
        }
    }
}

impl Settings {
    /// Plants: trees get a solid trunk; grass, flowers, ferns and bushes are
    /// walked through.
    pub fn for_plant(is_tree: bool) -> Self {
        Self {
            solid: is_tree,
            shape: if is_tree {
                Shape::Capsule
            } else {
                Shape::Automatic
            },
            ..Self::default()
        }
    }

    /// The shape actually used: Exact falls back to Automatic for anything
    /// that moves, because moving triangle meshes don't collide reliably.
    pub fn effective_shape(&self) -> Shape {
        if self.shape == Shape::Exact && self.moves != Moves::StaysStill {
            Shape::Automatic
        } else {
            self.shape
        }
    }

    /// Takes part in physics at all.
    pub fn is_active(&self) -> bool {
        self.solid || self.trigger_zone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_a_solid_automatic_thing_that_stays_still() {
        let s = Settings::default();
        assert!(s.solid);
        assert_eq!(s.shape, Shape::Automatic);
        assert_eq!(s.moves, Moves::StaysStill);
        assert!(!s.trigger_zone);
        assert!(s.is_active());
    }

    #[test]
    fn exact_falls_back_to_automatic_when_it_moves() {
        let mut s = Settings {
            shape: Shape::Exact,
            ..Settings::default()
        };
        assert_eq!(s.effective_shape(), Shape::Exact);
        s.moves = Moves::PushedByPhysics;
        assert_eq!(s.effective_shape(), Shape::Automatic);
        s.moves = Moves::MovedByLogic;
        assert_eq!(s.effective_shape(), Shape::Automatic);
    }

    #[test]
    fn only_trees_are_solid_plants() {
        assert!(Settings::for_plant(true).solid);
        assert_eq!(Settings::for_plant(true).shape, Shape::Capsule);
        assert!(!Settings::for_plant(false).solid);
        assert!(!Settings::for_plant(false).is_active());
    }

    #[test]
    fn words_match_the_inspector() {
        let words: Vec<_> = Moves::ALL.iter().map(|m| m.word()).collect();
        assert_eq!(
            words,
            ["Stays still", "Pushed by physics", "Moved by logic"]
        );
        let shapes: Vec<_> = Shape::ALL.iter().map(|s| s.word()).collect();
        assert_eq!(shapes, ["Automatic", "Box", "Ball", "Capsule", "Exact"]);
    }
}
