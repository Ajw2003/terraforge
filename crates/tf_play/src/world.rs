//! The running game: physics, the player and every thing in it.

use std::collections::BTreeSet;

use tf_core::glam::{Quat, Vec2, Vec3};
use tf_physics::{AddError, Event, Moves, Pose, Settings, ThingId, World};

use crate::clock::Clock;
use crate::player::{Actions, Body, Motion, PLAYER, Player, PlayerKind, PlayerSettings, View};
use crate::{PlayScene, SceneThing};

/// Things that fall this far below the lowest ground are stopped.
pub const FALL_LIMIT: f32 = 100.0;

/// Copies made while playing have ids with this bit, so they never share an
/// id with a placed thing (whose ids are below it).
pub const COPY_BIT: u64 = 1 << 61;
/// Copies a C# script made have this bit too: scripts count their own, so
/// a script and the boxes can both make copies in one step.
pub const SCRIPT_COPY_BIT: u64 = 1 << 60;
/// The most copies that can be in play at once. Making copies in Every step
/// with no end would otherwise slow play until it stops.
pub const MAX_COPIES: usize = 10_000;

/// Why a copy couldn't be made or a thing couldn't be attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThingError {
    /// No thing has that id, or it fell out of the world.
    Missing,
    /// The player isn't a thing that can be copied or attached.
    Player,
    /// [`MAX_COPIES`] are in play already.
    TooManyCopies,
    /// Attaching would make a ring: a thing would carry itself.
    Ring,
}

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
                "{name} can't be bumped into while playing: it has no shape physics can use. Pick a Shape in its Inspector's Physics section."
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
    /// The name of what it is a copy of, like "Coin" for "Coin 5".
    kind: String,
    /// For a copy made while playing: the placed thing it was copied from.
    copy_of: Option<u64>,
    /// The thing it is attached to, and where it sits on it.
    parent: Option<(u64, Pose)>,
    scale: f32,
    /// What it is made of, to change its size while playing.
    settings: Settings,
    shape: Option<tf_physics::Resolved>,
    /// Where it stood when play started.
    start: Pose,
    before: Pose,
    now: Pose,
    /// Where game rules put a thing that physics moves, until the step
    /// carries it there: rules read it back at once, as C# reads a
    /// transform it just set.
    aim: Option<Pose>,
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
    /// A thing's id to its place in `things`, so game rules find it at once.
    index: std::collections::HashMap<u64, usize>,
    fall_below: f32,
    /// Problems found when play started.
    pub problems: Vec<Problem>,
    events: Vec<Event>,
    touched: BTreeSet<u64>,
    /// Problems from steps not yet handed out.
    pending: Vec<Problem>,
    /// Copies the boxes have made, for the next copy's id.
    copies_made: u64,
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
                kind: kind_name(&t.name, t.id).to_owned(),
                copy_of: None,
                parent: None,
                scale: t.scale,
                settings: t.settings,
                shape: t.shape.clone(),
                start: t.pose,
                before: t.pose,
                now: t.pose,
                aim: None,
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
        let index = things.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        Self {
            physics,
            clock: Clock::default(),
            player,
            things,
            index,
            fall_below: g.lowest() - FALL_LIMIT,
            problems,
            events: Vec::new(),
            touched: BTreeSet::new(),
            pending: Vec::new(),
            copies_made: 0,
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
        self.player.begin_step();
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
            t.aim = None;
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
        self.carry();
        for e in self.physics.events() {
            if let Event::Touched { a, b, .. } = e {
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

    /// Things that move or were moved, turned or resized: where they are,
    /// which way they face and their size after the last step.
    pub fn moved_poses(&self) -> impl Iterator<Item = (u64, Pose, f32)> + '_ {
        self.things
            .iter()
            .filter(|m| m.drawn)
            .map(|m| (m.id, m.now, m.scale))
    }

    /// Where a thing is after the last step.
    pub fn pose(&self, id: u64) -> Option<Pose> {
        self.find(id).map(|m| m.aim.unwrap_or(m.now))
    }

    /// The physics settings play was started with for a thing: what its
    /// Inspector said when Play was pressed. (Play never changes them.)
    pub fn settings_of(&self, id: u64) -> Option<Settings> {
        self.find(id).map(|m| m.settings)
    }

    /// Where a thing stood when play started.
    pub fn start_pose(&self, id: u64) -> Option<Pose> {
        self.find(id).map(|m| m.start)
    }

    /// Whether physics took the thing in. False for a thing that isn't
    /// solid or a trigger zone, or whose shape couldn't be made.
    pub fn in_physics(&self, id: u64) -> bool {
        self.find(id).is_some_and(|m| m.in_physics)
    }

    /// What stands under a point, looking straight down from high above:
    /// the first solid thing (by id) or the ground (`None`), and the height
    /// it is hit at. This is what the player would land on there.
    pub fn solid_below(&self, x: f32, z: f32) -> Option<(Option<u64>, f32)> {
        self.physics
            .ray(Vec3::new(x, 100_000.0, z), Vec3::NEG_Y, 200_000.0)
            .map(|h| (h.thing.map(|t| t.0), h.point.y))
    }

    fn find(&self, id: u64) -> Option<&Tracked> {
        self.things.get(*self.index.get(&id)?)
    }

    /// Put a thing somewhere, keeping its turn. Physics carries it there on
    /// the next step: smoothly for Moved by logic, at once for the others.
    pub fn set_position(&mut self, id: u64, position: Vec3) -> bool {
        // An attached thing moves where it sits on its parent and keeps
        // its turn there, as setting a child's transform.position does.
        if let Some((parent, sits, carrier)) = self.attached_to(id) {
            let local = Pose {
                position: carrier.rotation.inverse() * (position - carrier.position),
                rotation: sits.rotation,
            };
            return self.place_on(id, parent, carrier, local);
        }
        // From where rules last put it, so Move then Turn in one step keeps both.
        let Some(rotation) = self.pose(id).map(|p| p.rotation) else {
            return false;
        };
        self.set_pose(id, Pose { position, rotation })
    }

    /// Turn a thing to face `rotation`, keeping where it is.
    pub fn set_rotation(&mut self, id: u64, rotation: Quat) -> bool {
        let rotation = rotation.normalize();
        // An attached thing turns where it sits and stays there, so a
        // thing that spins on a spinning parent still goes round with it.
        if let Some((parent, sits, carrier)) = self.attached_to(id) {
            let local = Pose {
                position: sits.position,
                rotation: (carrier.rotation.inverse() * rotation).normalize(),
            };
            return self.place_on(id, parent, carrier, local);
        }
        let Some(position) = self.pose(id).map(|p| p.position) else {
            return false;
        };
        self.set_pose(id, Pose { position, rotation })
    }

    /// Put a thing somewhere and turn it. Physics carries it there on the
    /// next step: smoothly for Moved by logic, at once for the others.
    pub fn set_pose(&mut self, id: u64, pose: Pose) -> bool {
        if let Some((parent, _, carrier)) = self.attached_to(id) {
            return self.place_on(id, parent, carrier, offset(carrier, pose));
        }
        self.put(id, pose)
    }

    /// What an attached thing sits on: the parent, where it sits on it, and
    /// where the parent is now.
    fn attached_to(&self, id: u64) -> Option<(u64, Pose, Pose)> {
        let t = self.find(id).filter(|t| !t.stopped)?;
        let (parent, sits) = t.parent?;
        Some((parent, sits, self.carrier_pose(parent)?))
    }

    /// Sit an attached thing at `local` on its parent, and put it there.
    fn place_on(&mut self, id: u64, parent: u64, carrier: Pose, local: Pose) -> bool {
        if let Some(&at) = self.index.get(&id) {
            self.things[at].parent = Some((parent, local));
        }
        self.put(id, place(carrier, local))
    }

    fn put(&mut self, id: u64, pose: Pose) -> bool {
        let Some(&at) = self.index.get(&id) else {
            return false;
        };
        let t = &mut self.things[at];
        if t.stopped || t.hidden {
            return false;
        }
        t.drawn = true;
        if t.in_physics {
            self.physics.set_target(ThingId(id), pose);
            if t.moves {
                t.aim = Some(pose);
            } else {
                // A still body jumps there; read it back after the step.
                t.now = pose;
            }
        } else {
            t.now = pose;
        }
        true
    }

    /// Make a thing `scale` times the size of its model. Its body in physics
    /// grows or shrinks with it.
    pub fn set_scale(&mut self, id: u64, scale: f32) -> bool {
        let scale = scale.max(0.0);
        let Some(&at) = self.index.get(&id) else {
            return false;
        };
        let t = &mut self.things[at];
        if t.stopped {
            return false;
        }
        if t.in_physics
            && let Some(shape) = &t.shape
            && !self
                .physics
                .set_scale(ThingId(id), &t.settings, shape, scale.max(0.001))
        {
            return false;
        }
        t.scale = scale;
        t.drawn = true;
        true
    }

    /// A thing's size as a multiple of its model's.
    pub fn scale_of(&self, id: u64) -> Option<f32> {
        self.find(id).map(|t| t.scale)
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

    /// A thing's velocity, metres a second: physics' for a thing it moves,
    /// zero for one that stays still; the walking player's too.
    pub fn velocity(&self, id: u64) -> Option<Vec3> {
        if id == PLAYER.0 {
            return Some(self.player.velocity().unwrap_or(Vec3::ZERO));
        }
        let t = self.find(id)?;
        Some(if t.in_physics && t.moves {
            self.physics.velocity(ThingId(id)).unwrap_or(Vec3::ZERO)
        } else {
            Vec3::ZERO
        })
    }

    /// How fast a thing turns, radians a second about each axis.
    pub fn angular_velocity(&self, id: u64) -> Option<Vec3> {
        let t = self.find(id)?;
        Some(if t.in_physics && t.moves {
            self.physics
                .angular_velocity(ThingId(id))
                .unwrap_or(Vec3::ZERO)
        } else {
            Vec3::ZERO
        })
    }

    /// The physics body of a thing that physics pushes, for velocity,
    /// forces and gravity. None for one that stays still or that logic moves.
    fn pushed(&self, id: u64) -> Option<ThingId> {
        let t = self.find(id)?;
        (t.in_physics
            && t.moves
            && !t.stopped
            && !t.settings.trigger_zone
            && t.settings.moves == Moves::PushedByPhysics
            && t.parent.is_none())
        .then_some(ThingId(id))
    }

    /// Whether gravity pulls a thing physics moves (Unity's useGravity).
    pub fn gravity(&self, id: u64) -> Option<bool> {
        let t = self.find(id)?;
        Some(t.in_physics && t.moves && self.physics.gravity(ThingId(id)).unwrap_or(false))
    }

    /// Physics pushes this thing: it has a velocity, forces and gravity to set.
    pub fn is_pushed(&self, id: u64) -> bool {
        self.pushed(id).is_some()
    }

    /// Set the velocity of a thing pushed by physics. False for others.
    pub fn set_velocity(&mut self, id: u64, v: Vec3) -> bool {
        let Some(t) = self.pushed(id) else {
            return false;
        };
        self.physics.set_velocity(t, v);
        true
    }

    pub fn set_angular_velocity(&mut self, id: u64, v: Vec3) -> bool {
        let Some(t) = self.pushed(id) else {
            return false;
        };
        self.physics.set_angular_velocity(t, v);
        true
    }

    /// Unity's `AddForce` on a thing pushed by physics. False for others.
    pub fn add_force(&mut self, id: u64, force: Vec3, mode: tf_physics::ForceMode) -> bool {
        let Some(t) = self.pushed(id) else {
            return false;
        };
        self.physics.add_force(t, force, mode);
        true
    }

    /// Turn gravity on or off for a thing pushed by physics.
    pub fn set_gravity(&mut self, id: u64, on: bool) -> bool {
        let Some(t) = self.pushed(id) else {
            return false;
        };
        self.physics.set_gravity(t, on);
        true
    }

    /// The project's layers: names, and which don't touch. Call before play.
    pub fn set_layers(&mut self, layers: &tf_physics::Layers) {
        self.physics.set_layers(layers);
    }

    pub fn layers(&self) -> &tf_physics::Layers {
        self.physics.layers()
    }

    /// A thing's layer, as Unity's `gameObject.layer`. The player is on
    /// Default.
    pub fn layer(&self, id: u64) -> Option<u8> {
        if id == PLAYER.0 {
            return Some(0);
        }
        Some(self.find(id)?.settings.layer)
    }

    /// Move a thing to another layer while playing.
    pub fn set_layer(&mut self, id: u64, layer: u8) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let layer = layer.min(tf_physics::LAYERS - 1);
        self.things[i].settings.layer = layer;
        self.physics.set_layer(ThingId(id), layer);
        true
    }

    /// Unity's `Physics.IgnoreLayerCollision`, while playing.
    pub fn ignore_layers(&mut self, a: u8, b: u8, ignore: bool) {
        self.physics.ignore_layers(a, b, ignore);
    }

    /// A thing's weight in kg, as its Physics settings give it.
    pub fn mass(&self, id: u64) -> Option<f32> {
        let t = self.find(id)?;
        Some(
            self.physics
                .mass(ThingId(id))
                .filter(|_| t.in_physics && t.settings.moves == Moves::PushedByPhysics)
                .unwrap_or(t.settings.weight_kg),
        )
    }

    /// Unity's `Physics.Raycast`: the first solid thing, the player or the
    /// ground along a ray, skipping shapes the ray starts inside, on the
    /// layers in `mask`.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32, mask: u32) -> Option<tf_physics::Hit> {
        self.physics.raycast(origin, dir, max, mask)
    }

    /// Unity's `Physics.OverlapSphere`: every thing on the layers in `mask`
    /// reaching into the ball, trigger zones and the player too, nearest first.
    pub fn overlap_sphere(&self, centre: Vec3, radius: f32, mask: u32) -> Vec<u64> {
        self.physics
            .overlap_sphere(centre, radius, mask)
            .into_iter()
            .map(|t| t.0)
            .collect()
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
        let Some(i) = self.index.remove(&id) else {
            return false;
        };
        let t = self.things.swap_remove(i);
        if let Some(moved) = self.things.get(i) {
            self.index.insert(moved.id, i);
        }
        // What is attached goes with it, as a Unity child does.
        let children: Vec<u64> = self
            .things
            .iter()
            .filter(|c| c.parent.is_some_and(|(p, _)| p == id))
            .map(|c| c.id)
            .collect();
        for child in children {
            self.destroy(child);
        }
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
                // Set size may have grown or shrunk it since play began.
                back.scale = t.scale;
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

    /// The name of what a thing is a copy of: its name without the number
    /// a placed copy gets ("Coin" for "Coin 12").
    pub fn kind_name_of(&self, id: u64) -> Option<&str> {
        self.find(id).map(|t| t.kind.as_str())
    }

    /// Every thing whose object or model has this name (case and spaces at
    /// the ends ignored), in the order they were placed.
    pub fn things_named<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = u64> + 'a {
        let kind = kind.trim();
        self.things
            .iter()
            .filter(move |t| {
                self.kind_name_of(t.id)
                    .is_some_and(|k| k.trim().eq_ignore_ascii_case(kind))
            })
            .map(|t| t.id)
    }

    /// The thing with this exact name, or else the first copy of the object
    /// with this name: Unity's GameObject.Find.
    pub fn find_by_name(&self, name: &str) -> Option<u64> {
        let name = name.trim();
        self.things
            .iter()
            .find(|t| t.name.trim().eq_ignore_ascii_case(name))
            .map(|t| t.id)
            .or_else(|| self.things_named(name).next())
    }

    /// Make a copy of `original` at `pose` while playing, as Unity's
    /// Instantiate does: its size, its physics and what it is a copy of are
    /// the original's. Things attached to the original are copied too, and
    /// attached to the copy in the same places. Each copy made, with the
    /// thing it was copied from: the copy first, then the copies of what was
    /// attached to it.
    pub fn make_copy(&mut self, original: u64, pose: Pose) -> Result<Vec<(u64, u64)>, ThingError> {
        self.copies_made += 1;
        self.make_copy_as(original, COPY_BIT | self.copies_made, pose)
    }

    /// [`PlayWorld::make_copy`] with the copy's id chosen by the caller: a C#
    /// script gives ids with [`SCRIPT_COPY_BIT`] so its copies have the same
    /// id in the script as here. Copies of attached things still take ids
    /// from the boxes' run.
    pub fn make_copy_as(
        &mut self,
        original: u64,
        id: u64,
        pose: Pose,
    ) -> Result<Vec<(u64, u64)>, ThingError> {
        if original == PLAYER.0 {
            return Err(ThingError::Player);
        }
        if self.index.contains_key(&id) {
            return Err(ThingError::Missing);
        }
        let first = self.copy_one(original, id, pose, None)?;
        let mut made = vec![(first, original)];
        // Then what was attached to the original, and what was attached to
        // that, each onto its new carrier.
        let mut todo = vec![(original, first)];
        while let Some((from, to)) = todo.pop() {
            let children: Vec<(u64, Pose)> = self
                .things
                .iter()
                .filter(|t| !t.stopped)
                .filter_map(|t| t.parent.filter(|(p, _)| *p == from).map(|(_, o)| (t.id, o)))
                .collect();
            let carrier = self.pose(to).unwrap_or(pose);
            for (child, sits) in children {
                self.copies_made += 1;
                let at = place(carrier, sits);
                let c = self.copy_one(child, COPY_BIT | self.copies_made, at, Some((to, sits)))?;
                made.push((c, child));
                todo.push((child, c));
            }
        }
        Ok(made)
    }

    fn copy_one(
        &mut self,
        original: u64,
        id: u64,
        pose: Pose,
        parent: Option<(u64, Pose)>,
    ) -> Result<u64, ThingError> {
        let live = self
            .things
            .iter()
            .filter(|t| t.copy_of.is_some() && !t.stopped);
        if live.count() >= MAX_COPIES {
            return Err(ThingError::TooManyCopies);
        }
        let o = self
            .find(original)
            .filter(|t| !t.stopped)
            .ok_or(ThingError::Missing)?;
        let root = o.copy_of.unwrap_or(original);
        let number = 1 + self
            .things
            .iter()
            .filter(|t| t.copy_of == Some(root))
            .count();
        let (key, kind, scale, settings, shape) = (
            o.key.clone(),
            o.kind.clone(),
            o.scale,
            o.settings,
            o.shape.clone(),
        );
        let in_physics = settings.is_active()
            && shape.as_ref().is_some_and(|sh| {
                self.physics
                    .add(ThingId(id), &settings, sh, pose, scale.max(0.001))
                    .is_ok()
            });
        let moves = in_physics && !settings.trigger_zone && settings.moves != Moves::StaysStill;
        if parent.is_some() && in_physics {
            self.physics.set_carried(ThingId(id), &settings, true);
        }
        let name = format!("{kind} copy {number}");
        // What Show builds it from again after a Hide.
        let source = in_physics.then(|| {
            Box::new(SceneThing {
                id,
                name: name.clone(),
                key: key.clone(),
                settings,
                shape: shape.clone(),
                pose,
                scale,
            })
        });
        self.index.insert(id, self.things.len());
        self.things.push(Tracked {
            id,
            name,
            key,
            kind,
            copy_of: Some(root),
            parent,
            scale,
            settings,
            shape,
            start: pose,
            before: pose,
            now: pose,
            aim: None,
            in_physics,
            moves,
            drawn: true,
            stopped: false,
            hidden: false,
            source,
        });
        Ok(id)
    }

    /// Copies made while playing, where they are now (smoothed between
    /// steps), as (copy, the placed thing it was copied from, pose, size).
    pub fn copies(&self) -> impl Iterator<Item = (u64, u64, Pose, f32)> + '_ {
        let t = self.clock.between();
        self.things
            .iter()
            .filter(|m| !m.stopped && !m.hidden)
            .filter_map(move |m| {
                let pose = Pose {
                    position: m.before.position.lerp(m.now.position, t),
                    rotation: m.before.rotation.slerp(m.now.rotation, t),
                };
                m.copy_of.map(|o| (m.id, o, pose, m.scale))
            })
    }

    /// Attach `child` to `parent`, keeping where it is: from then on it
    /// goes where its parent goes and turns as it turns, as Unity's
    /// SetParent(parent, true). `parent` can be the player. While attached,
    /// physics doesn't push it.
    pub fn attach(&mut self, child: u64, parent: u64) -> Result<(), ThingError> {
        if child == PLAYER.0 {
            return Err(ThingError::Player);
        }
        let Some(&at) = self.index.get(&child) else {
            return Err(ThingError::Missing);
        };
        if self.things[at].stopped {
            return Err(ThingError::Missing);
        }
        // Walk up from the new parent: meeting the child means a ring.
        let mut up = Some(parent);
        while let Some(p) = up {
            if p == child {
                return Err(ThingError::Ring);
            }
            up = self.parent_of(p);
        }
        let carrier = self.carrier_pose(parent).ok_or(ThingError::Missing)?;
        let now = self.pose(child).ok_or(ThingError::Missing)?;
        let t = &mut self.things[at];
        if t.parent.is_none() && t.in_physics {
            self.physics.set_carried(ThingId(child), &t.settings, true);
        }
        t.parent = Some((parent, offset(carrier, now)));
        t.drawn = true;
        Ok(())
    }

    /// Let go of `child`: it stays where it is and physics moves it again,
    /// as Unity's SetParent(null). `false` when it wasn't attached.
    pub fn detach(&mut self, child: u64) -> bool {
        let Some(&at) = self.index.get(&child) else {
            return false;
        };
        let t = &mut self.things[at];
        if t.parent.take().is_none() {
            return false;
        }
        if t.in_physics && !t.stopped {
            self.physics.set_carried(ThingId(child), &t.settings, false);
            self.physics.set_target(ThingId(child), t.now);
        }
        true
    }

    /// What a thing is attached to, if anything: Unity's transform.parent.
    pub fn parent_of(&self, id: u64) -> Option<u64> {
        self.find(id).and_then(|t| t.parent.map(|(p, _)| p))
    }

    /// Every attached thing and what carries it.
    pub fn attached(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.things
            .iter()
            .filter_map(|t| t.parent.map(|(p, _)| (t.id, p)))
    }

    /// Where a carrier is: a thing, or the player (standing, facing its view).
    fn carrier_pose(&self, id: u64) -> Option<Pose> {
        if id == PLAYER.0 {
            return Some(Pose {
                position: self.player_position(),
                rotation: Quat::from_rotation_y(self.player.view(1.0).yaw),
            });
        }
        self.pose(id)
    }

    /// Put every attached thing where its parent now carries it, parents
    /// first, so a hand on an arm on a body follows all three.
    fn carry(&mut self) {
        let attached: Vec<usize> = (0..self.things.len())
            .filter(|&i| self.things[i].parent.is_some() && !self.things[i].stopped)
            .collect();
        if attached.is_empty() {
            return;
        }
        let depth = |w: &Self, i: usize| {
            let mut d = 0;
            let mut up = w.things[i].parent.map(|(p, _)| p);
            while let Some(p) = up {
                d += 1;
                up = w.parent_of(p);
            }
            d
        };
        let mut order: Vec<(usize, usize)> =
            attached.iter().map(|&i| (depth(self, i), i)).collect();
        order.sort();
        for (_, i) in order {
            let Some((parent, sits)) = self.things[i].parent else {
                continue;
            };
            let Some(carrier) = self.carrier_pose(parent) else {
                continue;
            };
            let pose = place(carrier, sits);
            let t = &mut self.things[i];
            t.now = pose;
            if t.in_physics {
                self.physics.set_target(ThingId(t.id), pose);
            }
        }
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

    /// Game rules walk the player (a Walk the player box): each step then
    /// leaves walking, jumping and turning to them, and only the camera
    /// follows by itself.
    pub fn set_player_driven(&mut self, on: bool) {
        self.player.driven = on;
    }

    pub fn player_driven(&self) -> bool {
        self.player.driven
    }

    /// Walk the player one step at `velocity` across the ground (metres a
    /// second, x and z), jumping at `jump` metres a second if given, as the
    /// built-in controller does. Gives how fast it really moved across the
    /// ground. None for the free camera.
    pub fn walk_player(&mut self, velocity: Vec2, jump: Option<f32>) -> Option<Vec2> {
        self.player.walk(&mut self.physics, velocity, jump)
    }

    /// Set the walking player's velocity, across the ground and up. False
    /// for the free camera.
    pub fn set_player_velocity(&mut self, v: Vec3) -> bool {
        self.player.set_velocity(v)
    }

    /// The up speed a jump starts with. None for the free camera.
    pub fn player_jump_speed(&self) -> Option<f32> {
        self.player.jump_speed()
    }

    /// Which way the walking body faces, radians (as [`Motion::facing`]).
    pub fn player_facing(&self) -> Option<f32> {
        self.player.facing()
    }

    pub fn set_player_facing(&mut self, facing: f32) -> bool {
        self.player.set_facing(facing)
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
        Event::Touched { a, b, .. } | Event::Untouched { a, b } => {
            a.is_some_and(is) || b.is_some_and(is)
        }
    }
}

fn add(physics: &mut World, t: &SceneThing) -> Result<(), AddError> {
    if !t.settings.is_active() {
        return Err(AddError::NotActive);
    }
    let shape = t.shape.as_ref().ok_or(AddError::BadShape)?;
    physics.add(ThingId(t.id), &t.settings, shape, t.pose, t.scale)
}

/// The kind name in a placed thing's name: "Coin" for "Coin 12".
fn kind_name(name: &str, id: u64) -> &str {
    name.strip_suffix(id.to_string().as_str())
        .and_then(|n| n.strip_suffix(' '))
        .unwrap_or(name)
}

/// Where `pose` sits on `carrier`, in the carrier's own space.
fn offset(carrier: Pose, pose: Pose) -> Pose {
    let back = carrier.rotation.inverse();
    Pose {
        position: back * (pose.position - carrier.position),
        rotation: (back * pose.rotation).normalize(),
    }
}

/// Where something that sits at `sits` on `carrier` is in the world.
fn place(carrier: Pose, sits: Pose) -> Pose {
    Pose {
        position: carrier.position + carrier.rotation * sits.position,
        rotation: (carrier.rotation * sits.rotation).normalize(),
    }
}
