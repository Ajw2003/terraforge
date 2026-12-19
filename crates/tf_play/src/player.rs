//! The players: a free camera that flies through everything, and a walker
//! that stands on the ground, climbs slopes and jumps.

use tf_core::glam::{Vec2, Vec3};
use tf_physics::{STEP, ThingId, Walker, WalkerSettings, World};

/// How the person plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayerKind {
    /// Fly anywhere, through hills and walls, as when editing.
    FreeCamera,
    /// Walk on the ground at a person's height.
    #[default]
    FirstPerson,
}

impl PlayerKind {
    pub const ALL: [Self; 2] = [Self::FreeCamera, Self::FirstPerson];

    pub fn word(self) -> &'static str {
        match self {
            Self::FreeCamera => "Free camera",
            Self::FirstPerson => "First-person",
        }
    }
}

/// What the player is asked to do this step, by name, never by key, so a
/// keyboard, a gamepad or a phone can drive the same player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions {
    /// x is right, y is forward, each -1 to 1.
    pub moving: Vec2,
    /// Up and down, for the free camera, -1 to 1.
    pub rise: f32,
    /// Turn, in radians, this frame: x turns right, y looks down.
    pub look: Vec2,
    pub jump: bool,
    pub run: bool,
}

/// The player's values. These become Live values while playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerSettings {
    pub walker: WalkerSettings,
    /// Walking speed times this while running.
    pub run_times: f32,
    /// Eye height above the feet, in metres.
    pub eye_height: f32,
    /// Free camera speed, metres a second.
    pub fly_speed: f32,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            walker: WalkerSettings::default(),
            run_times: 1.8,
            eye_height: 1.65,
            fly_speed: 20.0,
        }
    }
}

/// Where the player looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    /// As `FlyCamera`: 0 looks down -Z, and turning left adds.
    pub yaw: f32,
    pub pitch: f32,
}

const PITCH_LIMIT: f32 = 1.55;

pub(crate) const PLAYER: ThingId = ThingId(u64::MAX);

pub(crate) enum Body {
    Free(Vec3),
    Walking(Walker),
}

pub(crate) struct Player {
    pub kind: PlayerKind,
    pub settings: PlayerSettings,
    pub yaw: f32,
    pub pitch: f32,
    pub body: Body,
    /// The eye before the last step, for drawing between steps.
    pub before: Vec3,
}

impl Player {
    pub fn new(
        world: &mut World,
        kind: PlayerKind,
        settings: PlayerSettings,
        eye_or_feet: Vec3,
        yaw: f32,
        pitch: f32,
    ) -> Self {
        let body = match kind {
            PlayerKind::FreeCamera => Body::Free(eye_or_feet),
            PlayerKind::FirstPerson => {
                Body::Walking(Walker::new(world, PLAYER, eye_or_feet, settings.walker))
            }
        };
        let mut p = Self {
            kind,
            settings,
            yaw,
            pitch: pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT),
            body,
            before: Vec3::ZERO,
        };
        p.before = p.eye();
        p
    }

    pub fn eye(&self) -> Vec3 {
        match &self.body {
            Body::Free(eye) => *eye,
            Body::Walking(w) => w.feet() + Vec3::Y * self.settings.eye_height,
        }
    }

    /// Turn now, every frame, so looking around never waits for a step.
    pub fn look(&mut self, look: Vec2) {
        self.yaw -= look.x;
        self.pitch = (self.pitch - look.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    fn flat_axes(&self) -> (Vec3, Vec3) {
        let (s, c) = self.yaw.sin_cos();
        let forward = Vec3::new(-s, 0.0, -c);
        let right = Vec3::new(c, 0.0, -s);
        (forward, right)
    }

    /// One fixed step. Call before the physics world steps.
    pub fn step(&mut self, world: &mut World, a: &Actions) {
        self.before = self.eye();
        let (forward, right) = self.flat_axes();
        let moving = a.moving.clamp_length_max(1.0);
        match &mut self.body {
            Body::Free(eye) => {
                let (sp, cp) = self.pitch.sin_cos();
                let look = Vec3::new(forward.x * cp, sp, forward.z * cp);
                let speed = self.settings.fly_speed * if a.run { 3.0 } else { 1.0 };
                let dir = right * moving.x + look * moving.y + Vec3::Y * a.rise.clamp(-1.0, 1.0);
                *eye += dir * speed * STEP;
            }
            Body::Walking(w) => {
                let along = right * moving.x + forward * moving.y;
                let run = if a.run { self.settings.run_times } else { 1.0 };
                w.settings = self.settings.walker;
                w.settings.speed = self.settings.walker.speed * run;
                w.step(world, Vec2::new(along.x, along.z), a.jump);
            }
        }
    }

    pub fn on_ground(&self) -> bool {
        match &self.body {
            Body::Free(_) => false,
            Body::Walking(w) => w.on_ground(),
        }
    }
}
