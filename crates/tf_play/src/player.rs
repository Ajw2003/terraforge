//! The players: a free camera that flies through everything, a first-person
//! walker, and a third-person character with a camera behind it. Walking
//! players share one controller: they speed up and slow down smoothly, steer
//! a little in the air, and forgive a jump pressed just before landing or
//! just after walking off a ledge.

use std::f32::consts::{PI, TAU};

use tf_core::glam::{Vec2, Vec3};
use tf_physics::{STEP, ThingId, Walker, WalkerSettings, World};

/// How the person plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlayerKind {
    /// Fly anywhere, through hills and walls, as when editing.
    FreeCamera,
    /// Walk on the ground, seeing through the player's eyes.
    #[default]
    FirstPerson,
    /// Walk as the scene's character, with the camera behind it.
    ThirdPerson,
}

impl PlayerKind {
    pub const ALL: [Self; 3] = [Self::FreeCamera, Self::FirstPerson, Self::ThirdPerson];

    pub fn word(self) -> &'static str {
        match self {
            Self::FreeCamera => "Free camera",
            Self::FirstPerson => "First-person",
            Self::ThirdPerson => "Third-person",
        }
    }

    /// Walks on the ground, rather than flying.
    pub fn walks(self) -> bool {
        !matches!(self, Self::FreeCamera)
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
    /// Held down: a jump starts when it is first pressed, and letting go
    /// early makes the jump lower.
    pub jump: bool,
    pub run: bool,
    /// Third-person camera nearer (more than 0) or further (less than 0),
    /// in mouse-wheel notches, this frame.
    pub zoom: f32,
}

/// The player's values. These become Live values while playing.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlayerSettings {
    pub walker: WalkerSettings,
    /// Walking speed times this while running.
    pub run_times: f32,
    /// Eye height above the feet, in metres, for first-person.
    pub eye_height: f32,
    /// Free camera speed, metres a second.
    pub fly_speed: f32,
    /// How fast walking speeds up and slows down, metres a second each second.
    pub acceleration: f32,
    /// How much of that works in the air, 0 to 1.
    pub air_control: f32,
    /// A jump still works this long after walking off a ledge, seconds.
    pub coyote_seconds: f32,
    /// A jump pressed this long before landing happens on landing, seconds.
    pub jump_buffer_seconds: f32,
    /// How fast the third-person character turns to face where it walks,
    /// degrees a second.
    pub turn_degrees: f32,
    /// How far the third-person camera stays behind, metres.
    pub camera_distance: f32,
    /// What the third-person camera looks at, as a part of the body's height.
    pub camera_height: f32,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            walker: WalkerSettings::default(),
            run_times: 1.8,
            eye_height: 1.65,
            fly_speed: 20.0,
            acceleration: 30.0,
            air_control: 0.35,
            coyote_seconds: 0.12,
            jump_buffer_seconds: 0.12,
            turn_degrees: 720.0,
            camera_distance: 4.0,
            camera_height: 0.8,
        }
    }
}

/// The closest and furthest the third-person camera goes, metres.
pub const CAMERA_NEAREST: f32 = 1.5;
pub const CAMERA_FURTHEST: f32 = 15.0;

/// Where the player looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    /// As `FlyCamera`: 0 looks down -Z, and turning left adds.
    pub yaw: f32,
    pub pitch: f32,
}

/// How the walking player is moving, for drawing the character and choosing
/// its animation. Smoothed between steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub feet: Vec3,
    /// Which way the body faces: a turn about up, in radians, of a character
    /// that faces +Z (as `Quat::from_rotation_y`).
    pub facing: f32,
    /// Speed across the ground, metres a second.
    pub speed: f32,
    /// Up and down speed, metres a second: positive rises.
    pub vertical_speed: f32,
    pub on_ground: bool,
    /// Running is held.
    pub running: bool,
}

const PITCH_LIMIT: f32 = 1.55;
/// The third-person camera stays this far in front of anything it would
/// otherwise go through, metres.
const CAMERA_GAP: f32 = 0.25;
/// How fast the third-person camera moves back out after something pushed
/// it in, metres a second.
const CAMERA_RETURN: f32 = 6.0;

pub(crate) const PLAYER: ThingId = ThingId(u64::MAX);

pub(crate) enum Body {
    Free(Vec3),
    Walking(Box<Walking>),
}

/// The walking controller's state between steps.
pub(crate) struct Walking {
    pub walker: Walker,
    /// Across the ground, metres a second.
    velocity: Vec2,
    /// Seconds since the feet were last on the ground.
    since_ground: f32,
    /// Seconds left in which a pressed jump still happens.
    jump_wanted: f32,
    jump_held: bool,
    /// A jump has started and the feet haven't landed since.
    jumped: bool,
    /// Letting go of jump has cut this jump short already.
    cut: bool,
    pub facing: f32,
    pub before_facing: f32,
    pub before_feet: Vec3,
    running: bool,
    /// Third-person camera: the wanted distance (zoom) and the distance now,
    /// after walls and hills pulled it in.
    zoom: f32,
    distance: f32,
}

pub(crate) struct Player {
    pub kind: PlayerKind,
    /// Game rules walk it (a Walk the player box), so a step leaves its
    /// walking and turning to them and only moves the camera.
    pub driven: bool,
    pub settings: PlayerSettings,
    pub yaw: f32,
    pub pitch: f32,
    pub body: Body,
    /// The free camera's eye before the last step, for drawing between steps.
    pub before: Vec3,
}

/// The shortest turn from `from` to `to`, radians, from -PI to PI.
fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Player {
    /// `start` is the eye for the free camera and the feet for walking.
    /// `facing` is the third-person character's first turn.
    pub fn new(
        world: &mut World,
        kind: PlayerKind,
        settings: PlayerSettings,
        start: Vec3,
        yaw: f32,
        pitch: f32,
        facing: Option<f32>,
    ) -> Self {
        let (yaw, pitch) = match (kind, facing) {
            // The camera starts behind the character, looking a little down.
            (PlayerKind::ThirdPerson, Some(f)) => (f + PI, -0.3),
            _ => (yaw, pitch),
        };
        let body = if kind.walks() {
            let facing = facing.unwrap_or(yaw + PI);
            // A big character gets the camera further back, to keep it in view.
            let size = (settings.walker.height / 1.8).max(1.0);
            let zoom = (settings.camera_distance * size).clamp(CAMERA_NEAREST, CAMERA_FURTHEST);
            Body::Walking(Box::new(Walking {
                walker: Walker::new(world, PLAYER, start, settings.walker),
                velocity: Vec2::ZERO,
                since_ground: 0.0,
                jump_wanted: 0.0,
                jump_held: false,
                jumped: false,
                cut: false,
                facing,
                before_facing: facing,
                before_feet: start,
                running: false,
                zoom,
                distance: zoom,
            }))
        } else {
            Body::Free(start)
        };
        Self {
            kind,
            driven: false,
            settings,
            yaw,
            pitch: pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT),
            body,
            before: start,
        }
    }

    /// The eye now (the free camera's, or the first-person player's).
    pub fn eye(&self) -> Vec3 {
        match &self.body {
            Body::Free(eye) => *eye,
            Body::Walking(w) => w.walker.feet() + Vec3::Y * self.settings.eye_height,
        }
    }

    /// Turn now, every frame, so looking around never waits for a step.
    pub fn look(&mut self, look: Vec2) {
        self.yaw -= look.x;
        self.pitch = (self.pitch - look.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Move the third-person camera in or out by wheel notches.
    pub fn zoom(&mut self, notches: f32) {
        if let Body::Walking(w) = &mut self.body
            && notches != 0.0
        {
            w.zoom = (w.zoom * 0.85f32.powf(notches)).clamp(CAMERA_NEAREST, CAMERA_FURTHEST);
            w.distance = w.distance.min(w.zoom);
        }
    }

    fn flat_axes(&self) -> (Vec3, Vec3) {
        let (s, c) = self.yaw.sin_cos();
        let forward = Vec3::new(-s, 0.0, -c);
        let right = Vec3::new(c, 0.0, -s);
        (forward, right)
    }

    /// Where the camera looks, as a direction.
    fn look_dir(&self) -> Vec3 {
        let (forward, _) = self.flat_axes();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(forward.x * cp, sp, forward.z * cp)
    }

    /// Start a fixed step: remember where the walker was, for drawing
    /// between steps, before game rules can walk it.
    pub fn begin_step(&mut self) {
        if let Body::Walking(w) = &mut self.body {
            w.before_feet = w.walker.feet();
            w.before_facing = w.facing;
        }
    }

    /// Walk one fixed step at `velocity` across the ground (x and z, metres
    /// a second), jumping at `jump` metres a second upwards if given: what
    /// the built-in controller does each step, for game rules that walk the
    /// player themselves. Gives how fast it really moved across the ground,
    /// which is less when something is in the way. None for the free camera.
    pub fn walk(&mut self, world: &mut World, velocity: Vec2, jump: Option<f32>) -> Option<Vec2> {
        let Body::Walking(w) = &mut self.body else {
            return None;
        };
        w.velocity = velocity;
        w.walker.settings = self.settings.walker;
        let from = w.walker.feet();
        w.walker.step_moving(world, velocity, jump);
        let moved = (w.walker.feet() - from) / STEP;
        Some(Vec2::new(moved.x, moved.z))
    }

    /// Set the walking player's velocity: across the ground (x and z) and
    /// up (y). False for the free camera.
    pub fn set_velocity(&mut self, v: Vec3) -> bool {
        let Body::Walking(w) = &mut self.body else {
            return false;
        };
        w.velocity = Vec2::new(v.x, v.z);
        w.walker.set_vertical_speed(v.y);
        true
    }

    /// The up speed a jump starts with, to rise as high as the walker's
    /// jump height. None for the free camera.
    pub fn jump_speed(&self) -> Option<f32> {
        match &self.body {
            Body::Walking(w) => Some(w.walker.jump_speed()),
            Body::Free(_) => None,
        }
    }

    /// Which way the walking body faces, radians, as [`Motion::facing`].
    pub fn facing(&self) -> Option<f32> {
        match &self.body {
            Body::Walking(w) => Some(w.facing),
            Body::Free(_) => None,
        }
    }

    pub fn set_facing(&mut self, facing: f32) -> bool {
        match &mut self.body {
            Body::Walking(w) => {
                w.facing = facing;
                true
            }
            Body::Free(_) => false,
        }
    }

    /// One fixed step. Call before the physics world steps.
    pub fn step(&mut self, world: &mut World, a: &Actions) {
        self.before = self.eye();
        let (forward, right) = self.flat_axes();
        let moving = a.moving.clamp_length_max(1.0);
        let look = self.look_dir();
        let s = self.settings;
        let kind = self.kind;
        match &mut self.body {
            Body::Free(eye) => {
                let speed = s.fly_speed * if a.run { 3.0 } else { 1.0 };
                let dir = right * moving.x + look * moving.y + Vec3::Y * a.rise.clamp(-1.0, 1.0);
                *eye += dir * speed * STEP;
            }
            Body::Walking(w) => {
                w.running = a.run;
                w.walker.settings = s.walker;
                if !self.driven {
                    w.before_feet = w.walker.feet();
                    w.before_facing = w.facing;
                    // Speed up towards the wanted speed, and slow down to a stop.
                    let along = right * moving.x + forward * moving.y;
                    let run = if a.run { s.run_times } else { 1.0 };
                    let wanted = Vec2::new(along.x, along.z) * s.walker.speed * run;
                    let grounded = w.walker.on_ground();
                    let accel = s.acceleration.max(0.0)
                        * if grounded {
                            1.0
                        } else {
                            s.air_control.clamp(0.0, 1.0)
                        };
                    // Unity's Vector2.MoveTowards, as the Move towards box works it
                    // out, so the player's own boxes match this to the bit.
                    let change = wanted - w.velocity;
                    let most = accel * STEP;
                    let sq = change.length_squared();
                    w.velocity = if sq == 0.0 || (most >= 0.0 && sq <= most * most) {
                        wanted
                    } else {
                        w.velocity + change / sq.sqrt() * most
                    };
                    // Jumps: pressed now, or a moment ago; on the ground, or a
                    // moment after leaving it.
                    if a.jump && !w.jump_held {
                        w.jump_wanted = s.jump_buffer_seconds.max(STEP);
                    } else {
                        w.jump_wanted -= STEP;
                    }
                    w.jump_held = a.jump;
                    if grounded && w.walker.vertical_speed() <= 0.0 {
                        w.since_ground = 0.0;
                        w.jumped = false;
                    } else {
                        w.since_ground += STEP;
                    }
                    let can_jump = !w.jumped && w.since_ground <= s.coyote_seconds;
                    let jump = (w.jump_wanted > 0.0 && can_jump).then(|| {
                        w.jump_wanted = 0.0;
                        w.jumped = true;
                        w.cut = false;
                        w.walker.jump_speed()
                    });
                    // Letting go early makes a lower jump.
                    if jump.is_none()
                        && w.jumped
                        && !a.jump
                        && !w.cut
                        && w.walker.vertical_speed() > 0.0
                    {
                        let v = w.walker.vertical_speed();
                        w.walker.set_vertical_speed(v * 0.5);
                        w.cut = true;
                    }
                    let from = w.walker.feet();
                    w.walker.step_moving(world, w.velocity, jump);
                    // Something in the way: don't keep pushing at full speed.
                    let moved = (w.walker.feet() - from) / STEP;
                    let moved = Vec2::new(moved.x, moved.z);
                    if moved.length() < w.velocity.length() * 0.5 {
                        w.velocity = moved;
                    }
                    // Face where it walks, turning at a set speed.
                    if kind == PlayerKind::ThirdPerson {
                        if w.velocity.length() > 0.1 {
                            let target = w.velocity.x.atan2(w.velocity.y);
                            let most = s.turn_degrees.to_radians() * STEP;
                            let turn = turn_between(w.facing, target).clamp(-most, most);
                            w.facing += turn;
                        }
                    } else {
                        w.facing = self.yaw + PI;
                    }
                }
                // The camera stays out of hills and walls.
                if kind == PlayerKind::ThirdPerson {
                    let target = w.walker.feet()
                        + Vec3::Y * s.walker.height * s.camera_height.clamp(0.0, 1.5);
                    let back = -look;
                    let free = w
                        .walker
                        .ray_past(world, target, back, w.zoom + CAMERA_GAP)
                        .map_or(w.zoom, |h| (h.distance - CAMERA_GAP).max(0.3));
                    w.distance = if free < w.distance {
                        free
                    } else {
                        (w.distance + CAMERA_RETURN * STEP).min(free)
                    };
                }
            }
        }
    }

    pub fn on_ground(&self) -> bool {
        match &self.body {
            Body::Free(_) => false,
            Body::Walking(w) => w.walker.on_ground(),
        }
    }

    /// Where the player looks from, `t` of the way from the last step to
    /// this one.
    pub fn view(&self, t: f32) -> View {
        let eye = match &self.body {
            Body::Free(_) => self.before.lerp(self.eye(), t),
            Body::Walking(w) => {
                let feet = w.before_feet.lerp(w.walker.feet(), t);
                match self.kind {
                    PlayerKind::ThirdPerson => {
                        let target = feet
                            + Vec3::Y
                                * self.settings.walker.height
                                * self.settings.camera_height.clamp(0.0, 1.5);
                        target - self.look_dir() * w.distance
                    }
                    _ => feet + Vec3::Y * self.settings.eye_height,
                }
            }
        };
        View {
            eye,
            yaw: self.yaw,
            pitch: self.pitch,
        }
    }

    /// The walking player's velocity, metres a second: across the ground
    /// and up. None for the free camera.
    pub fn velocity(&self) -> Option<Vec3> {
        let Body::Walking(w) = &self.body else {
            return None;
        };
        Some(Vec3::new(
            w.velocity.x,
            w.walker.vertical_speed(),
            w.velocity.y,
        ))
    }

    /// How the walking player moves, `t` of the way from the last step.
    pub fn motion(&self, t: f32) -> Option<Motion> {
        let Body::Walking(w) = &self.body else {
            return None;
        };
        Some(Motion {
            feet: w.before_feet.lerp(w.walker.feet(), t),
            facing: w.before_facing + turn_between(w.before_facing, w.facing) * t,
            speed: w.velocity.length(),
            vertical_speed: w.walker.vertical_speed(),
            on_ground: w.walker.on_ground(),
            running: w.running,
        })
    }

    /// The third-person camera's distance now, after walls pulled it in.
    pub fn camera_distance(&self) -> Option<f32> {
        match &self.body {
            Body::Walking(w) if self.kind == PlayerKind::ThirdPerson => Some(w.distance),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortest_turns() {
        assert!((turn_between(0.1, -0.1) + 0.2).abs() < 1e-6);
        assert!((turn_between(3.0, -3.0) - (TAU - 6.0)).abs() < 1e-5);
    }
}
