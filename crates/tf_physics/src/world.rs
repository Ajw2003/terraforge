//! A physics world: the ground, the things on it, and a fixed step.

use crate::settings::{Moves, Settings};
use crate::shape::{Resolved, to_r};
use rapier3d::prelude::*;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};
use tf_core::glam::{Quat, Vec3};

/// Stays the same for as long as the thing exists in the world. TerraForge
/// uses the same number as the placed object or model it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThingId(pub u64);

/// Where a thing is and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Pose {
    pub fn at(position: Vec3) -> Self {
        Self {
            position,
            rotation: Quat::IDENTITY,
        }
    }
}

/// What a ray hit first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// `None` for the ground.
    pub thing: Option<ThingId>,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

/// How Add force acts, as Unity's `ForceMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceMode {
    /// Newtons, over one step: heavier things speed up less.
    Force,
    /// metres a second each second, over one step, whatever the weight.
    Acceleration,
    /// kg m/s at once: heavier things speed up less.
    Impulse,
    /// metres a second at once, whatever the weight.
    VelocityChange,
}

impl ForceMode {
    pub const ALL: [Self; 4] = [
        Self::Force,
        Self::Acceleration,
        Self::Impulse,
        Self::VelocityChange,
    ];

    /// Unity's name, as `ForceMode.Impulse` writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Force => "Force",
            Self::Acceleration => "Acceleration",
            Self::Impulse => "Impulse",
            Self::VelocityChange => "VelocityChange",
        }
    }

    /// From its name, case and spaces ignored.
    pub fn named(name: &str) -> Option<Self> {
        let n: String = name
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        Self::ALL.into_iter().find(|m| m.name().to_lowercase() == n)
    }
}

/// Something that happened during a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// `other` came into the trigger zone `zone`.
    Entered { zone: ThingId, other: ThingId },
    /// `other` left the trigger zone `zone`.
    Left { zone: ThingId, other: ThingId },
    /// Two solid things started touching. `None` is the ground.
    Touched {
        a: Option<ThingId>,
        b: Option<ThingId>,
        /// Where and how hard, seen from `a`.
        touch: Touch,
    },
    /// Two solid things stopped touching, as Unity's OnCollisionExit.
    Untouched {
        a: Option<ThingId>,
        b: Option<ThingId>,
    },
}

/// Where two things touched and how hard, as Unity's Collision gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// The deepest contact point, in the world.
    pub point: Vec3,
    /// The surface's direction at the point, pointing away from the other
    /// thing toward this one.
    pub normal: Vec3,
    /// How fast they came together along the normal, metres a second, from
    /// their speeds just before the step (Unity's relativeVelocity along it).
    pub speed: f32,
}

impl Touch {
    /// The same touch seen from the other thing.
    pub fn flipped(self) -> Self {
        Self {
            normal: -self.normal,
            ..self
        }
    }
}

/// Why a thing could not be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddError {
    /// Its settings make it neither solid nor a trigger zone.
    NotActive,
    /// No physics shape could be built from it.
    BadShape,
    /// A thing with this id is already in the world.
    AlreadyThere,
}

const GROUND: u128 = 0;

fn data(id: ThingId) -> u128 {
    id.0 as u128 + 1
}

pub(crate) fn thing_of(user_data: u128) -> Option<ThingId> {
    (user_data != GROUND).then(|| ThingId((user_data - 1) as u64))
}

pub(crate) fn from_r(v: rapier3d::math::Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn quat_to_r(q: Quat) -> rapier3d::math::Rotation {
    rapier3d::math::Rotation::from_xyzw(q.x, q.y, q.z, q.w)
}

fn quat_from_r(q: rapier3d::math::Rotation) -> Quat {
    Quat::from_xyzw(q.x, q.y, q.z, q.w)
}

/// Everything physics knows about one scene while it plays.
pub struct World {
    pub(crate) inner: PhysicsWorld,
    things: BTreeMap<ThingId, (RigidBodyHandle, ColliderHandle)>,
    ground: Option<ColliderHandle>,
    collisions: Receiver<CollisionEvent>,
    collector: ChannelEventCollector,
    pub(crate) events: Vec<Event>,
    /// Walkers' colliders. Rapier's own touches with them are dropped:
    /// walkers report their own (`Walker::step`), because a character
    /// controller keeps a gap and never makes a contact with still things.
    pub(crate) walkers: Vec<ColliderHandle>,
    layers: crate::Layers,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        let (collision_send, collisions) = channel();
        let (force_send, _force_recv) = channel();
        let (tear_send, _tear_recv) = channel();
        let mut inner = PhysicsWorld::new();
        inner.integration_parameters.dt = crate::STEP;
        inner.gravity = rapier3d::math::Vector::new(0.0, -9.81, 0.0);
        Self {
            inner,
            things: BTreeMap::new(),
            ground: None,
            collisions,
            collector: ChannelEventCollector::new(collision_send, force_send, tear_send),
            events: Vec::new(),
            walkers: Vec::new(),
            layers: crate::Layers::default(),
        }
    }

    /// Which layers touch which, as the project's layer settings say.
    /// Things already in the world follow the new settings.
    pub fn set_layers(&mut self, layers: &crate::Layers) {
        self.layers = layers.clone();
        let handles: Vec<ColliderHandle> = self.inner.colliders.iter().map(|(h, _)| h).collect();
        for h in handles {
            let layer = self.layer_of(h);
            let groups = self.groups(layer);
            if let Some(c) = self.inner.colliders.get_mut(h) {
                c.set_collision_groups(groups);
            }
        }
    }

    pub fn layers(&self) -> &crate::Layers {
        &self.layers
    }

    /// Rapier's groups for a collider on `layer`: it is on that layer and
    /// meets the layers it touches.
    pub(crate) fn groups(&self, layer: u8) -> InteractionGroups {
        InteractionGroups::new(
            Group::from_bits_truncate(1 << layer.min(31)),
            Group::from_bits_truncate(self.layers.touches(layer)),
            InteractionTestMode::And,
        )
    }

    fn layer_of(&self, h: ColliderHandle) -> u8 {
        self.inner.colliders.get(h).map_or(0, |c| {
            c.collision_groups()
                .memberships
                .bits()
                .trailing_zeros()
                .min(31) as u8
        })
    }

    /// The thing's layer, as Unity's `gameObject.layer`.
    pub fn layer(&self, id: ThingId) -> Option<u8> {
        let (_, c) = self.things.get(&id)?;
        Some(self.layer_of(*c))
    }

    /// Move a thing to another layer, as setting Unity's `gameObject.layer`.
    pub fn set_layer(&mut self, id: ThingId, layer: u8) {
        let Some(&(_, c)) = self.things.get(&id) else {
            return;
        };
        let groups = self.groups(layer.min(31));
        if let Some(c) = self.inner.colliders.get_mut(c) {
            c.set_collision_groups(groups);
        }
    }

    /// Unity's `Physics.IgnoreLayerCollision`, while playing.
    pub fn ignore_layers(&mut self, a: u8, b: u8, ignore: bool) {
        let mut layers = self.layers.clone();
        layers.set_ignore(a, b, ignore);
        self.set_layers(&layers);
    }

    /// Replace the ground with a heightmap: `heights[z * width + x]`, one
    /// point every `spacing` metres from world (0, 0), as in `tf_terrain`.
    pub fn set_ground(&mut self, heights: &[f32], width: usize, depth: usize, spacing: f32) {
        assert_eq!(heights.len(), width * depth, "heights don't match the size");
        assert!(
            width >= 2 && depth >= 2,
            "the ground needs at least 2x2 points"
        );
        if let Some(old) = self.ground.take() {
            self.inner.remove_collider(old);
        }
        // Rapier: row = z, column = x, stored column by column; centred on
        // its own origin; `scale` is the whole size.
        let mut zx = Vec::with_capacity(heights.len());
        for x in 0..width {
            for z in 0..depth {
                zx.push(heights[z * width + x]);
            }
        }
        let size_x = (width - 1) as f32 * spacing;
        let size_z = (depth - 1) as f32 * spacing;
        // Without FIX_INTERNAL_EDGES a box sliding across the ground caught
        // on the edge between each pair of triangles, so Grip 0 still
        // stopped within a few metres and a flat landing lost its bounce.
        let field = ColliderBuilder::heightfield_with_flags(
            rapier3d::parry::utils::Array2::new(depth, width, zx),
            rapier3d::math::Vector::new(size_x, 1.0, size_z),
            rapier3d::parry::shape::HeightFieldFlags::FIX_INTERNAL_EDGES,
        )
        .translation(rapier3d::math::Vector::new(size_x * 0.5, 0.0, size_z * 0.5))
        // The ground lets each thing's own Bounce and Grip decide: it has
        // full grip and no bounce, and things take the slipperier grip and
        // the bouncier bounce of the two (below).
        .friction(1.0)
        .friction_combine_rule(CoefficientCombineRule::Average)
        .restitution(0.0)
        .restitution_combine_rule(CoefficientCombineRule::Average)
        .user_data(GROUND)
        .collision_groups(self.groups(0))
        .active_events(ActiveEvents::COLLISION_EVENTS);
        self.ground = Some(self.inner.colliders.insert(field));
    }

    /// Add a thing. `scale` is its size as a multiple of the model's.
    pub fn add(
        &mut self,
        id: ThingId,
        settings: &Settings,
        shape: &Resolved,
        pose: Pose,
        scale: f32,
    ) -> Result<(), AddError> {
        if !settings.is_active() {
            return Err(AddError::NotActive);
        }
        if self.things.contains_key(&id) {
            return Err(AddError::AlreadyThere);
        }
        let (offset, shared) = shape.shared(scale).ok_or(AddError::BadShape)?;
        let body = match (settings.trigger_zone, settings.moves) {
            (true, _) | (false, Moves::StaysStill) => RigidBodyBuilder::fixed(),
            (false, Moves::PushedByPhysics) => RigidBodyBuilder::dynamic().ccd_enabled(true),
            (false, Moves::MovedByLogic) => RigidBodyBuilder::kinematic_position_based(),
        }
        .pose(rapier3d::math::Pose::from_parts(
            to_r(pose.position),
            quat_to_r(pose.rotation),
        ))
        .user_data(data(id));
        let volume = shared.mass_properties(1.0).mass().max(1e-6);
        let mut collider = ColliderBuilder::new(shared)
            .density(settings.weight_kg.max(0.01) / volume)
            .translation(to_r(offset))
            .user_data(data(id))
            .friction(settings.grip.clamp(0.0, 1.0))
            .restitution(settings.bounce.clamp(0.0, 1.0))
            // Rapier averages by default, so Bounce 1 on the ground's 0 came
            // back a quarter as high and Grip 0 on the ground's 0.7 gripped.
            // The slipperier grip and the bouncier bounce win instead: ice
            // slides on anything and a rubber ball bounces off anything.
            .friction_combine_rule(CoefficientCombineRule::Min)
            .restitution_combine_rule(CoefficientCombineRule::Max)
            .collision_groups(self.groups(settings.layer))
            .active_events(ActiveEvents::COLLISION_EVENTS);
        if settings.trigger_zone {
            collider = collider.sensor(true).active_collision_types(
                ActiveCollisionTypes::default()
                    | ActiveCollisionTypes::FIXED_FIXED
                    | ActiveCollisionTypes::KINEMATIC_FIXED,
            );
        }
        let handles = self.inner.insert(body, collider);
        self.things.insert(id, handles);
        Ok(())
    }

    pub fn remove(&mut self, id: ThingId) -> bool {
        match self.things.remove(&id) {
            Some((body, _)) => {
                self.inner.remove_body(body);
                true
            }
            None => false,
        }
    }

    pub fn contains(&self, id: ThingId) -> bool {
        self.things.contains_key(&id)
    }

    /// Move the world on by one fixed step ([`crate::STEP`]).
    pub fn step(&mut self) {
        // Speeds before the step, for how hard new touches were.
        let before: std::collections::HashMap<RigidBodyHandle, Vec3> = self
            .inner
            .bodies
            .iter()
            .filter(|(_, b)| !b.is_fixed())
            .map(|(h, b)| (h, from_r(b.linvel())))
            .collect();
        let hooks = ();
        self.inner.step_with_events(&hooks, &self.collector);
        while let Ok(e) = self.collisions.try_recv() {
            let (a, b, started) = match e {
                CollisionEvent::Started(a, b, _) => (a, b, true),
                CollisionEvent::Stopped(a, b, _) => (a, b, false),
            };
            let (Some(ca), Some(cb)) = (self.inner.colliders.get(a), self.inner.colliders.get(b))
            else {
                continue;
            };
            let (ta, tb) = (thing_of(ca.user_data), thing_of(cb.user_data));
            if ca.is_sensor() || cb.is_sensor() {
                let (zone, other) = if ca.is_sensor() { (ta, tb) } else { (tb, ta) };
                if let (Some(zone), Some(other)) = (zone, other) {
                    self.events.push(if started {
                        Event::Entered { zone, other }
                    } else {
                        Event::Left { zone, other }
                    });
                }
            } else if self.walkers.contains(&a) || self.walkers.contains(&b) {
                // Walkers report their own touches.
            } else if started {
                let speed_of = |c: &Collider| {
                    c.parent()
                        .and_then(|h| before.get(&h).copied())
                        .unwrap_or(Vec3::ZERO)
                };
                let touch = self.touch(a, b, speed_of(ca) - speed_of(cb));
                self.events.push(Event::Touched {
                    a: ta,
                    b: tb,
                    touch,
                });
            } else {
                self.events.push(Event::Untouched { a: ta, b: tb });
            }
        }
    }

    /// Where colliders `a` and `b` touch, seen from `a`, with `a`'s velocity
    /// less `b`'s before the step.
    fn touch(&self, a: ColliderHandle, b: ColliderHandle, closing: Vec3) -> Touch {
        let Some(pair) = self.inner.contact_pair(a, b) else {
            return Touch::default();
        };
        let Some((manifold, contact)) = pair.find_deepest_contact() else {
            return Touch::default();
        };
        let Some(c1) = self.inner.colliders.get(pair.collider1) else {
            return Touch::default();
        };
        let point = from_r(c1.position().transform_point(contact.local_p1));
        // Rapier's normal points out of collider1, toward collider2.
        let out_of_1 = from_r(manifold.data.normal).normalize_or_zero();
        let normal = if pair.collider1 == a {
            -out_of_1
        } else {
            out_of_1
        };
        Touch {
            point,
            normal,
            speed: (-closing.dot(normal)).max(0.0),
        }
    }

    /// Everything that happened since the last call.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn pose(&self, id: ThingId) -> Option<Pose> {
        let (body, _) = self.things.get(&id)?;
        let b = self.inner.bodies.get(*body)?;
        Some(Pose {
            position: from_r(b.translation()),
            rotation: quat_from_r(*b.rotation()),
        })
    }

    /// Speed in metres per second.
    pub fn velocity(&self, id: ThingId) -> Option<Vec3> {
        let (body, _) = self.things.get(&id)?;
        Some(from_r(self.inner.bodies.get(*body)?.linvel()))
    }

    /// Where a Moved by logic thing should be after the next step.
    pub fn set_target(&mut self, id: ThingId, pose: Pose) {
        if let Some((body, _)) = self.things.get(&id)
            && let Some(b) = self.inner.bodies.get_mut(*body)
        {
            let p = rapier3d::math::Pose::from_parts(to_r(pose.position), quat_to_r(pose.rotation));
            if b.is_kinematic() {
                b.set_next_kinematic_position(p);
            } else {
                b.set_position(p, true);
            }
        }
    }

    /// Make a thing `scale` times the size of its model, keeping its body,
    /// speed and weight. `false` when it isn't in the world or no shape fits.
    pub fn set_scale(
        &mut self,
        id: ThingId,
        settings: &Settings,
        shape: &Resolved,
        scale: f32,
    ) -> bool {
        let Some((_, collider)) = self.things.get(&id) else {
            return false;
        };
        let Some((offset, shared)) = shape.shared(scale) else {
            return false;
        };
        let volume = shared.mass_properties(1.0).mass().max(1e-6);
        let Some(c) = self.inner.colliders.get_mut(*collider) else {
            return false;
        };
        c.set_shape(shared);
        c.set_translation_wrt_parent(to_r(offset));
        c.set_density(settings.weight_kg.max(0.01) / volume);
        true
    }

    /// Carry a thing that is attached to another: game rules place it each
    /// step, so physics stops pushing it, as Unity users set a carried
    /// Rigidbody to kinematic. `false` puts back what its settings say, at
    /// rest. Does nothing to a thing that stays still or isn't in the world.
    pub fn set_carried(&mut self, id: ThingId, settings: &Settings, carried: bool) {
        let Some((body, _)) = self.things.get(&id) else {
            return;
        };
        let Some(b) = self.inner.bodies.get_mut(*body) else {
            return;
        };
        if settings.trigger_zone || settings.moves == Moves::StaysStill {
            return;
        }
        let kind = match (carried, settings.moves) {
            (true, _) | (false, Moves::MovedByLogic) => RigidBodyType::KinematicPositionBased,
            (false, _) => RigidBodyType::Dynamic,
        };
        if b.body_type() != kind {
            b.set_body_type(kind, true);
        }
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
    }

    /// Give a Pushed by physics thing a shove (kg m/s).
    pub fn push(&mut self, id: ThingId, impulse: Vec3) {
        if let Some((body, _)) = self.things.get(&id)
            && let Some(b) = self.inner.bodies.get_mut(*body)
        {
            b.apply_impulse(to_r(impulse), true);
        }
    }

    /// Set a Pushed by physics thing's speed, metres a second.
    pub fn set_velocity(&mut self, id: ThingId, v: Vec3) {
        if let Some(b) = self.body_mut(id)
            && b.is_dynamic()
        {
            b.set_linvel(to_r(v), true);
        }
    }

    /// How fast a thing turns: radians a second about each axis.
    pub fn angular_velocity(&self, id: ThingId) -> Option<Vec3> {
        let (body, _) = self.things.get(&id)?;
        Some(from_r(self.inner.bodies.get(*body)?.angvel()))
    }

    pub fn set_angular_velocity(&mut self, id: ThingId, v: Vec3) {
        if let Some(b) = self.body_mut(id)
            && b.is_dynamic()
        {
            b.set_angvel(to_r(v), true);
        }
    }

    /// A Pushed by physics thing's weight in kg.
    pub fn mass(&self, id: ThingId) -> Option<f32> {
        let (body, _) = self.things.get(&id)?;
        Some(self.inner.bodies.get(*body)?.mass())
    }

    /// Push a Pushed by physics thing, as Unity's `AddForce`. A force or
    /// acceleration acts over one step.
    pub fn add_force(&mut self, id: ThingId, force: Vec3, mode: ForceMode) {
        let Some(b) = self.body_mut(id) else {
            return;
        };
        if !b.is_dynamic() {
            return;
        }
        let mass = b.mass();
        let impulse = match mode {
            ForceMode::Force => force * crate::STEP,
            ForceMode::Acceleration => force * mass * crate::STEP,
            ForceMode::Impulse => force,
            ForceMode::VelocityChange => force * mass,
        };
        b.apply_impulse(to_r(impulse), true);
    }

    /// Whether gravity pulls a thing (Unity's `useGravity`).
    pub fn gravity(&self, id: ThingId) -> Option<bool> {
        let (body, _) = self.things.get(&id)?;
        Some(self.inner.bodies.get(*body)?.gravity_scale() != 0.0)
    }

    pub fn set_gravity(&mut self, id: ThingId, on: bool) {
        if let Some(b) = self.body_mut(id) {
            b.set_gravity_scale(if on { 1.0 } else { 0.0 }, true);
        }
    }

    fn body_mut(&mut self, id: ThingId) -> Option<&mut RigidBody> {
        let (body, _) = self.things.get(&id)?;
        self.inner.bodies.get_mut(*body)
    }

    /// Things whose shapes reach into a ball, trigger zones too, as Unity's
    /// `Physics.OverlapSphere`, on the layers in `mask`. The ground isn't a
    /// thing. Nearest first.
    pub fn overlap_sphere(&self, centre: Vec3, radius: f32, mask: u32) -> Vec<ThingId> {
        let ball = rapier3d::parry::shape::Ball::new(radius.max(0.0));
        let at = rapier3d::math::Pose::from_parts(to_r(centre), rapier3d::math::Rotation::IDENTITY);
        let on = |_: ColliderHandle, c: &Collider| on_layers(c, mask);
        let mut found: Vec<(f32, ThingId)> = self
            .inner
            .intersect_shape(at, &ball, QueryFilter::default().predicate(&on))
            .filter_map(|(_, c)| {
                let t = thing_of(c.user_data)?;
                Some((from_r(c.translation()).distance(centre), t))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found.dedup_by_key(|f| f.1);
        found.into_iter().map(|(_, t)| t).collect()
    }

    /// A ray as Unity's `Physics.Raycast` casts it: shapes the ray starts
    /// inside are not hit, trigger zones are ignored, and it sees only the
    /// layers in `mask` ([`crate::DEFAULT_RAYCAST`] as Unity's default).
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32, mask: u32) -> Option<Hit> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO || max <= 0.0 {
            return None;
        }
        let inside: Vec<ColliderHandle> = self
            .inner
            .intersect_point(to_r(origin), QueryFilter::default().exclude_sensors())
            .map(|(h, _)| h)
            .collect();
        let pred = |h: ColliderHandle, c: &Collider| !inside.contains(&h) && on_layers(c, mask);
        let filter = QueryFilter::default().exclude_sensors().predicate(&pred);
        let ray = Ray::new(to_r(origin), to_r(dir));
        let (handle, hit) = self
            .inner
            .cast_ray_and_get_normal(&ray, max, true, filter)?;
        let collider = self.inner.colliders.get(handle)?;
        Some(Hit {
            thing: thing_of(collider.user_data),
            point: origin + dir * hit.time_of_impact,
            normal: from_r(hit.normal),
            distance: hit.time_of_impact,
        })
    }

    /// The first solid thing or ground along a ray, up to `max` metres.
    /// Trigger zones are ignored. Things added since the last step are seen
    /// after the next [`World::step`].
    pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<Hit> {
        self.ray_except(origin, dir, max, None)
    }

    pub(crate) fn ray_except(
        &self,
        origin: Vec3,
        dir: Vec3,
        max: f32,
        skip: Option<ColliderHandle>,
    ) -> Option<Hit> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        let mut filter = QueryFilter::default().exclude_sensors();
        if let Some(c) = skip {
            filter = filter.exclude_collider(c);
        }
        let ray = Ray::new(to_r(origin), to_r(dir));
        let (handle, hit) = self
            .inner
            .cast_ray_and_get_normal(&ray, max, true, filter)?;
        let collider = self.inner.colliders.get(handle)?;
        Some(Hit {
            thing: thing_of(collider.user_data),
            point: origin + dir * hit.time_of_impact,
            normal: from_r(hit.normal),
            distance: hit.time_of_impact,
        })
    }
}

/// Whether a collider is on one of the layers in `mask`.
fn on_layers(c: &Collider, mask: u32) -> bool {
    c.collision_groups().memberships.bits() & mask != 0
}
