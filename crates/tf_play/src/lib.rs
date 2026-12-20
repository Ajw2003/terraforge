//! Play mode's runtime: a copy of the scene that runs at fixed steps, with
//! the player, and nothing that needs a window or a graphics card, so tests
//! and a standalone player can use it as the editor does.
//!
//! The editor builds a [`PlayScene`] from what is in the scene, starts a
//! [`PlayWorld`] from it, and every frame hands it the frame's time and the
//! player's [`Actions`]. Nothing in the editor's scene changes: stopping play
//! just drops the `PlayWorld`. docs/PLAY-MODE.md has the rest.

mod clock;
mod player;
mod world;

pub use clock::{Clock, MAX_STEPS_A_FRAME, SPEEDS};
pub use player::{
    Actions, CAMERA_FURTHEST, CAMERA_NEAREST, Motion, PlayerKind, PlayerSettings, View,
};
pub use tf_physics::{Pose, Resolved, Settings};
pub use world::{
    COPY_BIT, FALL_LIMIT, Frame, MAX_COPIES, PlayWorld, Problem, SCRIPT_COPY_BIT, ThingError,
};

use tf_core::glam::Vec3;

/// The ground: `heights[z * width + x]`, one point every `spacing` metres
/// from world (0, 0), as in `tf_terrain`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub heights: Vec<f32>,
    pub width: usize,
    pub depth: usize,
    pub spacing: f32,
}

impl Ground {
    pub fn flat(width: usize, depth: usize, spacing: f32, height: f32) -> Self {
        Self {
            heights: vec![height; width * depth],
            width,
            depth,
            spacing,
        }
    }

    /// The lowest point, for telling when something has fallen out of the world.
    pub fn lowest(&self) -> f32 {
        self.heights.iter().copied().fold(f32::INFINITY, f32::min)
    }
}

/// One placed thing in the game: it takes part in physics when its settings
/// say so, and game rules can move it either way.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneThing {
    /// The placed copy's id, which never changes (`Instance::id`).
    pub id: u64,
    /// For messages: "Pine tree 12".
    pub name: String,
    /// The Library key (`builtin:boulder`) or model key (`model:3`) it is a
    /// copy of, so game rules can find every copy of one kind.
    pub key: String,
    pub settings: Settings,
    /// `None` when no shape fits the model (an empty or flat one): the thing
    /// is then left out and named in a [`Problem`].
    pub shape: Option<Resolved>,
    /// Where its base stands and how it is turned.
    pub pose: Pose,
    /// Its size as a multiple of the model's.
    pub scale: f32,
}

/// Everything play starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayScene {
    pub ground: Ground,
    pub things: Vec<SceneThing>,
    /// Where the player starts: the eye for the free camera, and the point
    /// below the eye on the ground (or the eye, when it is under the ground)
    /// for walking.
    pub start: Vec3,
    /// Which way the player looks first (radians, as `FlyCamera`).
    pub yaw: f32,
    pub pitch: f32,
    /// The scene's character, which third-person play walks as.
    pub character: Option<PlayCharacter>,
}

/// The character third-person play walks as: where it stands and how big it
/// is. The body that walks is sized to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayCharacter {
    pub feet: Vec3,
    /// Which way it faces: a turn about up, in radians, of a character that
    /// faces +Z (as `Quat::from_rotation_y`).
    pub turn: f32,
    /// Its height in the scene, metres.
    pub height: f32,
}

impl PlayCharacter {
    /// The walking body for this character: as tall as it, a little
    /// narrower than its shoulders, stepping up ledges in proportion.
    pub fn walker(&self, base: tf_physics::WalkerSettings) -> tf_physics::WalkerSettings {
        let height = self.height.clamp(0.5, 6.0);
        let k = height / 1.8;
        tf_physics::WalkerSettings {
            height,
            radius: (base.radius * k).clamp(0.15, height * 0.45),
            step_height: (base.step_height * k).clamp(0.1, 1.0),
            jump_height: (base.jump_height * k.sqrt()).clamp(0.3, 3.0),
            ..base
        }
    }
}
