//! The running game: physics, the player and every moving thing.

use std::collections::BTreeSet;

use tf_core::glam::Vec3;
use tf_physics::{AddError, Event, Moves, Pose, ThingId, World};

use crate::clock::Clock;
use crate::player::{Actions, Body, PLAYER, Player, PlayerKind, PlayerSettings, View};
use crate::{PlayScene, SceneThing};

/// Things that fall this far below the lowest ground are stopped.
pub const FALL_LIMIT: f32 = 100.0;

/// Something worth telling the person while playing.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// The thing has no shape physics can use, so play goes on without it.
    LeftOut { id: u64, name: String },
    /// The thing fell more than [`FALL_LIMIT`] below the ground and was stopped.
    FellOut { id: u64, name: String },
    /// The start was off the ground, so the walker starts in the middle.
    StartMoved,
}

impl Problem {
    /// One line for the bottom bar.
    pub fn message(&self) -> String {
        match self {
            Self::LeftOut { name, .. } => format!(
                "{name} has no shape physics can use, so it is left out. Play goes on without it."
            ),
            Self::FellOut { name, .. } => {
                format!("{name} fell out of the world and was stopped.")
            }
            Self::StartMoved => {
                "The view was off the ground, so you start in the middle of it.".into()
            }
        }
    }

    /// The placed copy it is about, for a Show me button.
    pub fn thing(&self) -> Option<u64> {
        match self {
            Self::LeftOut { id, .. } | Self::FellOut { id, .. } => Some(*id),
            Self::StartMoved => None,
        }
    }
}

/// What one frame did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Fixed steps taken.
    pub steps: u32,
    /// The frame was so slow that steps were dropped.
    pub dropped: bool,
    /// Problems that came up in this frame.
    pub problems: Vec<Problem>,
}

struct Moving {
    id: u64,
    name: String,
    scale: f32,
    before: Pose,
    now: Pose,
    stopped: bool,
}

pub struct PlayWorld {
    physics: World,
    pub clock: Clock,
    player: Player,
    moving: Vec<Moving>,
    fall_below: f32,
    /// Problems found when play started.
    pub problems: Vec<Problem>,
    events: Vec<Event>,
    touched: BTreeSet<u64>,
}

/// Events kept for the game rules between reads.
const MAX_EVENTS: usize = 1000;

impl PlayWorld {
    /// Start playing `scene`. Things that can't be built are left out and
    /// listed in [`PlayWorld::problems`]; play starts anyway.
    pub fn new(scene: &PlayScene, kind: PlayerKind, settings: PlayerSettings) -> Self {
        let g = &scene.ground;
        let mut physics = World::new();
        physics.set_ground(&g.heights, g.width, g.depth, g.spacing);
        let mut problems = Vec::new();
        let mut moving = Vec::new();
        for t in &scene.things {
            match add(&mut physics, t) {
                Ok(()) => {
                    if !t.settings.trigger_zone && t.settings.moves != Moves::StaysStill {
                        moving.push(Moving {
                            id: t.id,
                            name: t.name.clone(),
                            scale: t.scale,
                            before: t.pose,
                            now: t.pose,
                            stopped: false,
                        });
                    }
                }
                Err(AddError::NotActive | AddError::AlreadyThere) => {}
                Err(AddError::BadShape) => problems.push(Problem::LeftOut {
                    id: t.id,
                    name: t.name.clone(),
                }),
            }
        }
        // Rays only see what was there at the last step.
        physics.step();
        let _ = physics.events();
        let start = match kind {
            PlayerKind::FreeCamera => scene.start,
            PlayerKind::FirstPerson => {
                let size = Vec3::new(
                    (g.width - 1) as f32 * g.spacing,
                    0.0,
                    (g.depth - 1) as f32 * g.spacing,
                );
                let on = |x: f32, z: f32| {
                    physics
                        .ray(Vec3::new(x, 100_000.0, z), Vec3::NEG_Y, 200_000.0)
                        .map(|h| h.point)
                };
                match on(scene.start.x, scene.start.z) {
                    Some(p) => p,
                    None => {
                        problems.push(Problem::StartMoved);
                        on(size.x * 0.5, size.z * 0.5).unwrap_or(Vec3::new(
                            size.x * 0.5,
                            g.lowest(),
                            size.z * 0.5,
                        ))
                    }
                }
            }
        };
        let player = Player::new(&mut physics, kind, settings, start, scene.yaw, scene.pitch);
        Self {
            physics,
            clock: Clock::default(),
            player,
            moving,
            fall_below: g.lowest() - FALL_LIMIT,
            problems,
            events: Vec::new(),
            touched: BTreeSet::new(),
        }
    }

    /// Run one frame of `seconds`: turn the view now, then as many fixed
    /// steps as the time owes.
    pub fn frame(&mut self, seconds: f32, actions: &Actions) -> Frame {
        self.player.look(actions.look);
        let (steps, dropped) = self.clock.advance(seconds);
        let mut problems = Vec::new();
        for _ in 0..steps {
            self.step_inner(actions, &mut problems);
        }
        Frame {
            steps,
            dropped,
            problems,
        }
    }

    /// One fixed step now, even while paused (the Step button).
    pub fn step_once(&mut self, actions: &Actions) -> Frame {
        let mut problems = Vec::new();
        self.step_inner(actions, &mut problems);
        Frame {
            steps: 1,
            dropped: false,
            problems,
        }
    }

    fn step_inner(&mut self, actions: &Actions, problems: &mut Vec<Problem>) {
        self.player.step(&mut self.physics, actions);
        self.physics.step();
        self.clock.steps += 1;
        for m in &mut self.moving {
            if m.stopped {
                continue;
            }
            m.before = m.now;
            if let Some(p) = self.physics.pose(ThingId(m.id)) {
                m.now = p;
            }
            if m.now.position.y < self.fall_below {
                self.physics.remove(ThingId(m.id));
                m.stopped = true;
                m.before = m.now;
                problems.push(Problem::FellOut {
                    id: m.id,
                    name: m.name.clone(),
                });
            }
        }
        for e in self.physics.events() {
            if let Event::Touched { a, b } = e {
                for t in [a, b].into_iter().flatten() {
                    if t != PLAYER {
                        self.touched.insert(t.0);
                    }
                }
            }
            if self.events.len() < MAX_EVENTS {
                self.events.push(e);
            }
        }
    }

    /// Where to look from, smoothed between the last two steps.
    pub fn view(&self) -> View {
        let t = self.clock.between();
        View {
            eye: self.player.before.lerp(self.player.eye(), t),
            yaw: self.player.yaw,
            pitch: self.player.pitch,
        }
    }

    /// Every thing that can move, where it is now (smoothed between steps),
    /// as (placed copy's id, pose, size).
    pub fn moving(&self) -> impl Iterator<Item = (u64, Pose, f32)> + '_ {
        let t = self.clock.between();
        self.moving.iter().map(move |m| {
            let pose = Pose {
                position: m.before.position.lerp(m.now.position, t),
                rotation: m.before.rotation.slerp(m.now.rotation, t),
            };
            (m.id, pose, m.scale)
        })
    }

    /// Where a moving thing is after the last step.
    pub fn pose(&self, id: u64) -> Option<Pose> {
        self.moving.iter().find(|m| m.id == id).map(|m| m.now)
    }

    /// Touches, entries and exits since the last call (for game rules).
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Placed copies something has bumped into since play started.
    pub fn touched(&self) -> &BTreeSet<u64> {
        &self.touched
    }

    pub fn kind(&self) -> PlayerKind {
        self.player.kind
    }

    /// The player's feet, while walking.
    pub fn feet(&self) -> Option<Vec3> {
        match &self.player.body {
            Body::Walking(w) => Some(w.feet()),
            Body::Free(_) => None,
        }
    }

    pub fn on_ground(&self) -> bool {
        self.player.on_ground()
    }

    pub fn player_settings(&self) -> PlayerSettings {
        self.player.settings
    }

    /// Change the player's values while playing.
    pub fn set_player_settings(&mut self, s: PlayerSettings) {
        self.player.settings = s;
    }
}

fn add(physics: &mut World, t: &SceneThing) -> Result<(), AddError> {
    if !t.settings.is_active() {
        return Err(AddError::NotActive);
    }
    let shape = t.shape.as_ref().ok_or(AddError::BadShape)?;
    physics.add(ThingId(t.id), &t.settings, shape, t.pose, t.scale)
}
