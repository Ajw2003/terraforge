//! The running game: physics, the player and every thing in it.

use std::collections::BTreeSet;

use tf_core::glam::{Vec2, Vec3};
use tf_physics::{AddError, Event, Moves, Pose, ThingId, World};

use crate::clock::Clock;
use crate::player::{Actions, Body, Motion, PLAYER, Player, PlayerKind, PlayerSettings, View};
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

struct Tracked {
    id: u64,
    name: String,
    key: String,
    scale: f32,
    before: Pose,
    now: Pose,
    /// In the physics world.
    in_physics: bool,
    /// Physics moves it each step (Pushed by physics or Moved by logic).
    moves: bool,
    /// Drawn from play's copy: it moves, or game rules moved it.
    drawn: bool,
    stopped: bool,
    /// Hide took it out of the game for now: not drawn, no bumps or zones,
    /// and its rules wait. Show puts it back.
    hidden: bool,
    /// What it was built from, to put it back in physics after Hide.
    source: Option<Box<SceneThing>>,
}

pub struct PlayWorld {
    physics: World,
    pub clock: Clock,
    player: Player,
    things: Vec<Tracked>,
    fall_below: f32,
    /// Problems found when play started.
    pub problems: Vec<Problem>,
    events: Vec<Event>,
    touched: BTreeSet<u64>,
    /// Problems from steps not yet handed out.
    pending: Vec<Problem>,
    /// Things Destroy took out of the game for good, so the editor stops
    /// drawing its own copy. Only ids are kept: the rest is freed.
    destroyed: BTreeSet<u64>,
}

/// Events kept for the game rules between reads.
const MAX_EVENTS: usize = 1000;

impl PlayWorld {
    /// Start playing `scene`. Things that can't be built are left out of
    /// physics and listed in [`PlayWorld::problems`]; play starts anyway.
    pub fn new(scene: &PlayScene, kind: PlayerKind, settings: PlayerSettings) -> Self {
        let g = &scene.ground;
        let mut physics = World::new();
        physics.set_ground(&g.heights, g.width, g.depth, g.spacing);
        let mut problems = Vec::new();
        let mut things = Vec::new();
        for t in &scene.things {
            let in_physics = match add(&mut physics, t) {
                Ok(()) => true,
                Err(AddError::NotActive | AddError::AlreadyThere) => false,
                Err(AddError::BadShape) => {
                    problems.push(Problem::LeftOut {
                        id: t.id,
                        name: t.name.clone(),
                    });
                    false
                }
            };
            let moves =
                in_physics && !t.settings.trigger_zone && t.settings.moves != Moves::StaysStill;
            things.push(Tracked {
                id: t.id,
                name: t.name.clone(),
                key: t.key.clone(),
                scale: t.scale,
                before: t.pose,
                now: t.pose,
                in_physics,
                moves,
                drawn: moves,
                stopped: false,
                hidden: false,
                source: in_physics.then(|| Box::new(t.clone())),
            });
        }
        // Rays only see what was there at the last step.
        physics.step();
        let _ = physics.events();
        let mut settings = settings;
        let character = scene.character.filter(|_| kind == PlayerKind::ThirdPerson);
        if let Some(c) = &character {
            settings.walker = c.walker(settings.walker);
        }
        let start = match kind {
            PlayerKind::FreeCamera => scene.start,
            PlayerKind::FirstPerson | PlayerKind::ThirdPerson => {
                let from = character.map_or(scene.start, |c| c.feet);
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
                match on(from.x, from.z) {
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
        let facing = character.map(|c| c.turn);
        let player = Player::new(
            &mut physics,
            kind,
            settings,
            start,
            scene.yaw,
            scene.pitch,
            facing,
        );
        Self {
            physics,
            clock: Clock::default(),
            player,
            things,
            fall_below: g.lowest() - FALL_LIMIT,
            problems,
            events: Vec::new(),
            touched: BTreeSet::new(),
            pending: Vec::new(),
            destroyed: BTreeSet::new(),
        }
    }

    /// Run one frame of `seconds`: turn the view now, then as many fixed
    /// steps as the time owes. Game rules use [`PlayWorld::begin_step`] and
    /// [`PlayWorld::end_step`] instead, to act between them.
    pub fn frame(&mut self, seconds: f32, actions: &Actions) -> Frame {
        self.look(actions.look);
        self.player.zoom(actions.zoom);
        let (steps, dropped) = self.clock.advance(seconds);
        for _ in 0..steps {
            self.begin_step();
            self.end_step(actions);
        }
        Frame {
            steps,
            dropped,
            problems: std::mem::take(&mut self.pending),
        }
    }

    /// One fixed step now, even while paused (the Step button).
    pub fn step_once(&mut self, actions: &Actions) -> Frame {
        self.begin_step();
        self.end_step(actions);
        Frame {
            steps: 1,
            dropped: false,
            problems: std::mem::take(&mut self.pending),
        }
    }

    /// Turn the view now, every frame, so looking around never waits for a step.
    pub fn look(&mut self, look: Vec2) {
        self.player.look(look);
    }

    /// Start a fixed step: game rules can move things after this.
    pub fn begin_step(&mut self) {
        for t in &mut self.things {
            if t.drawn {
                t.before = t.now;
            }
        }
    }

    /// Finish a fixed step: the player moves, physics runs and events come in.
    pub fn end_step(&mut self, actions: &Actions) {
        self.player.step(&mut self.physics, actions);
        self.physics.step();
        self.clock.steps += 1;
        for t in &mut self.things {
            if t.stopped || t.hidden || !t.in_physics || !t.drawn {
                continue;
            }
            if let Some(p) = self.physics.pose(ThingId(t.id)) {
                t.now = p;
            }
            if t.now.position.y < self.fall_below {
                self.physics.remove(ThingId(t.id));
                t.stopped = true;
                t.in_physics = false;
                t.before = t.now;
                self.pending.push(Problem::FellOut {
                    id: t.id,
                    name: t.name.clone(),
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

    /// Problems from steps run through [`PlayWorld::end_step`] since the last call.
    pub fn take_problems(&mut self) -> Vec<Problem> {
        std::mem::take(&mut self.pending)
    }

    /// Move the third-person camera in or out, in mouse-wheel notches.
    pub fn zoom(&mut self, notches: f32) {
        self.player.zoom(notches);
    }

    /// Where to look from, smoothed between the last two steps.
    pub fn view(&self) -> View {
        self.player.view(self.clock.between())
    }

    /// How the walking player moves, smoothed between steps, for drawing
    /// the character and choosing its animation. None for the free camera.
    pub fn player_motion(&self) -> Option<Motion> {
        self.player.motion(self.clock.between())
    }

    /// The third-person camera's distance now, after walls pulled it in.
    pub fn camera_distance(&self) -> Option<f32> {
        self.player.camera_distance()
    }

    /// Every thing drawn from play's copy (it moves, or game rules moved
    /// it), where it is now, smoothed between steps, as (id, pose, size).
    pub fn moving(&self) -> impl Iterator<Item = (u64, Pose, f32)> + '_ {
        let t = self.clock.between();
        self.things
            .iter()
            .filter(|m| m.drawn && !m.hidden)
            .map(move |m| {
                let pose = Pose {
                    position: m.before.position.lerp(m.now.position, t),
                    rotation: m.before.rotation.slerp(m.now.rotation, t),
                };
                (m.id, pose, m.scale)
            })
    }

    /// Every thing in play and where it is after the last step.
    pub fn all_things(&self) -> impl Iterator<Item = (u64, Pose)> + '_ {
        self.things
            .iter()
            .filter(|m| !m.hidden)
            .map(|m| (m.id, m.now))
    }

    /// Things that move or were moved, and where they are after the last
    /// step (not smoothed), for game rules that read positions.
    pub fn moved_things(&self) -> impl Iterator<Item = (u64, Vec3)> + '_ {
        self.things
            .iter()
            .filter(|m| m.drawn && !m.hidden)
            .map(|m| (m.id, m.now.position))
    }

    /// Where a thing is after the last step.
    pub fn pose(&self, id: u64) -> Option<Pose> {
        self.find(id).map(|m| m.now)
    }

    fn find(&self, id: u64) -> Option<&Tracked> {
        self.things.iter().find(|m| m.id == id)
    }

    /// Put a thing somewhere, keeping its turn. Physics carries it there on
    /// the next step: smoothly for Moved by logic, at once for the others.
    pub fn set_position(&mut self, id: u64, position: Vec3) -> bool {
        let Some(t) = self.things.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        if t.stopped || t.hidden {
            return false;
        }
        let pose = Pose {
            position,
            rotation: t.now.rotation,
        };
        t.drawn = true;
        if t.in_physics {
            self.physics.set_target(ThingId(id), pose);
            if !t.moves {
                // A still body jumps there; read it back after the step.
                t.now = pose;
            }
        } else {
            t.now = pose;
        }
        true
    }

    /// Shove a thing that is pushed by physics (kg m/s). Others don't move.
    pub fn push(&mut self, id: u64, impulse: Vec3) -> bool {
        match self.find(id) {
            Some(t) if t.in_physics && !t.stopped && !t.hidden => {
                self.physics.push(ThingId(id), impulse);
                true
            }
            _ => false,
        }
    }

    /// Every thing that is a copy of `key`, in the order they were placed.
    pub fn things_with_key<'a>(&'a self, key: &'a str) -> impl Iterator<Item = u64> + 'a {
        self.things
            .iter()
            .filter(move |t| t.key == key)
            .map(|t| t.id)
    }

    /// Destroy: take a thing out of the game for good, as Unity's
    /// `Destroy(gameObject)`. Its physics body and everything play kept for
    /// it are freed; only its id stays, so it is never drawn again. Stopping
    /// play brings it back, because play never changes the scene.
    pub fn destroy(&mut self, id: u64) -> bool {
        let Some(i) = self.things.iter().position(|m| m.id == id) else {
            return false;
        };
        let t = self.things.swap_remove(i);
        if t.in_physics {
            self.physics.remove(ThingId(id));
        }
        self.events.retain(|e| !event_names(e, id));
        self.touched.remove(&id);
        self.destroyed.insert(id);
        true
    }

    /// Hide (`on` false) or Show (`on` true) a thing, as Unity's
    /// `SetActive`. A hidden thing isn't drawn, bumps nothing, sets off no
    /// zone and its rules wait; Show puts it back where it was. False when
    /// there is no such thing (or it was destroyed).
    pub fn set_active(&mut self, id: u64, on: bool) -> bool {
        let Some(t) = self.things.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        if t.hidden != on {
            return true;
        }
        t.hidden = !on;
        if on {
            t.before = t.now;
            if let Some(src) = &t.source
                && !t.stopped
            {
                let mut back = (**src).clone();
                back.pose = t.now;
                t.in_physics = add(&mut self.physics, &back).is_ok();
            }
        } else if t.in_physics {
            self.physics.remove(ThingId(id));
            t.in_physics = false;
            self.events.retain(|e| !event_names(e, id));
        }
        true
    }

    /// False for a thing that is hidden or destroyed.
    pub fn is_active(&self, id: u64) -> bool {
        !self.destroyed.contains(&id) && self.find(id).is_none_or(|t| !t.hidden)
    }

    /// Every thing hidden or destroyed now: the editor draws none of them.
    pub fn gone(&self) -> impl Iterator<Item = u64> + '_ {
        self.things
            .iter()
            .filter(|t| t.hidden)
            .map(|t| t.id)
            .chain(self.destroyed.iter().copied())
    }

    /// The Library or model key a thing is a copy of.
    pub fn key_of(&self, id: u64) -> Option<&str> {
        self.find(id).map(|t| t.key.as_str())
    }

    pub fn name_of(&self, id: u64) -> Option<&str> {
        self.find(id).map(|t| t.name.as_str())
    }

    /// The id physics events use for the player.
    pub fn player_id() -> u64 {
        PLAYER.0
    }

    /// Where the player stands (the walker's feet) or flies (the free camera's eye).
    pub fn player_position(&self) -> Vec3 {
        self.feet().unwrap_or_else(|| self.player.eye())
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
            Body::Walking(w) => Some(w.walker.feet()),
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

/// Whether an event is about thing `id`.
fn event_names(e: &Event, id: u64) -> bool {
    let is = |t: ThingId| t.0 == id;
    match *e {
        Event::Entered { zone, other } | Event::Left { zone, other } => is(zone) || is(other),
        Event::Touched { a, b } => a.is_some_and(is) || b.is_some_and(is),
    }
}

fn add(physics: &mut World, t: &SceneThing) -> Result<(), AddError> {
    if !t.settings.is_active() {
        return Err(AddError::NotActive);
    }
    let shape = t.shape.as_ref().ok_or(AddError::BadShape)?;
    physics.add(ThingId(t.id), &t.settings, shape, t.pose, t.scale)
}
