//! A walking player: a capsule that walks over the ground and things,
//! climbs gentle slopes, steps up small ledges, falls and jumps.

use crate::shape::to_r;
use crate::world::{Pose, ThingId, World, from_r};
use rapier3d::control::{CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;
use std::collections::BTreeSet;
use tf_core::glam::{Vec2, Vec3};

/// How the walker moves. Every value shows as a Live value in Play mode.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct WalkerSettings {
    /// Body radius, metres.
    pub radius: f32,
    /// Full height, metres.
    pub height: f32,
    /// Steepest slope it walks up, in degrees.
    pub max_climb_degrees: f32,
    /// Highest ledge it steps up without jumping, metres.
    pub step_height: f32,
    /// Walking speed, metres per second.
    pub speed: f32,
    /// How high a jump rises, metres.
    pub jump_height: f32,
    /// Metres per second per second.
    pub gravity: f32,
    /// How heavy the walker is when it pushes things, kilograms.
    pub weight_kg: f32,
}

/// How far a standing walker may be nudged in one step and still count as
/// standing still, metres.
const STANDING_JITTER: f32 = 0.01;

/// How close a thing must come to the walker's body to count as touching
/// it, metres. The character controller keeps 2 cm away from everything.
const TOUCH_REACH: f32 = 0.06;
/// How far a touching thing must move away before it can touch again,
/// metres, so walking along a wall doesn't touch it over and over.
const TOUCH_LETGO: f32 = 0.15;

/// How much steeper than `max_climb_degrees` ground must be before the
/// walker slides off it, degrees, so ground right at the limit doesn't
/// flicker between standing and sliding.
const SLIDE_MARGIN_DEGREES: f32 = 1.0;

impl Default for WalkerSettings {
    fn default() -> Self {
        Self {
            radius: 0.35,
            height: 1.8,
            max_climb_degrees: 45.0,
            step_height: 0.3,
            speed: 4.0,
            jump_height: 1.2,
            gravity: 9.81,
            weight_kg: 80.0,
        }
    }
}

/// The player's layer: Default.
// shortcut: the player is always on Default; give it a setting when games need
// a player layer of their own.
const PLAYER_LAYER: u8 = 0;

pub struct Walker {
    pub settings: WalkerSettings,
    id: ThingId,
    body: RigidBodyHandle,
    collider: ColliderHandle,
    /// Centre of the capsule.
    center: Vec3,
    fall_speed: f32,
    on_ground: bool,
    /// Standing on ground too steep to climb, so sliding down it.
    sliding: bool,
    /// Things within reach of the body, for touches.
    touching: BTreeSet<ThingId>,
}

impl Walker {
    /// Stand a walker with its feet at `feet`. `id` must not be used by
    /// anything else in the world; trigger zones report it as `other`.
    pub fn new(world: &mut World, id: ThingId, feet: Vec3, settings: WalkerSettings) -> Self {
        let center = Self::clear_start(world, feet + Vec3::Y * settings.height * 0.5, &settings);
        let (body, collider) = world.inner.insert(
            RigidBodyBuilder::kinematic_position_based()
                .translation(to_r(center))
                .user_data(id.0 as u128 + 1),
            ColliderBuilder::capsule_y(Self::half_straight(&settings), settings.radius)
                .user_data(id.0 as u128 + 1)
                .active_events(ActiveEvents::COLLISION_EVENTS)
                .active_collision_types(ActiveCollisionTypes::all())
                .collision_groups(world.groups(PLAYER_LAYER)),
        );
        world.walkers.push(collider);
        Self {
            settings,
            id,
            body,
            collider,
            center,
            fall_speed: 0.0,
            on_ground: false,
            sliding: false,
            touching: BTreeSet::new(),
        }
    }

    /// Raise a start that has the body inside the ground or a thing until it
    /// is clear, at most the walker's height. Feet on a slope put the body's
    /// downhill side into the ground, and the character controller can't
    /// move a body that starts inside something, so it stood stuck there.
    fn clear_start(world: &World, center: Vec3, s: &WalkerSettings) -> Vec3 {
        let body = SharedShape::capsule_y(Self::half_straight(s), s.radius);
        let inside = |c: Vec3| !near(world, c, &body, None, -0.001).is_empty();
        let mut c = center;
        let mut raised = 0.0;
        while inside(c) && raised < s.height {
            raised += 0.02;
            c = center + Vec3::Y * raised;
        }
        if inside(c) { center } else { c }
    }

    fn half_straight(s: &WalkerSettings) -> f32 {
        (s.height * 0.5 - s.radius).max(0.0)
    }

    pub fn id(&self) -> ThingId {
        self.id
    }

    /// Where the feet are.
    pub fn feet(&self) -> Vec3 {
        self.center - Vec3::Y * self.settings.height * 0.5
    }

    pub fn on_ground(&self) -> bool {
        self.on_ground
    }

    /// On ground steeper than [`WalkerSettings::max_climb_degrees`], and
    /// sliding down it. A sliding walker isn't on the ground, so it can't
    /// jump.
    pub fn sliding(&self) -> bool {
        self.sliding
    }

    /// One fixed step. `wish` is the wanted direction across the ground
    /// (x, z), length up to 1. Call before [`World::step`].
    pub fn step(&mut self, world: &mut World, wish: Vec2, jump: bool) {
        let s = self.settings;
        let jump = (self.on_ground && jump).then(|| self.jump_speed());
        self.step_moving(world, wish.clamp_length_max(1.0) * s.speed, jump);
    }

    /// The upward speed that rises [`WalkerSettings::jump_height`].
    pub fn jump_speed(&self) -> f32 {
        (2.0 * self.settings.gravity * self.settings.jump_height.max(0.0)).sqrt()
    }

    /// Up and down speed, metres a second: positive rises.
    pub fn vertical_speed(&self) -> f32 {
        -self.fall_speed
    }

    /// Set the up and down speed, such as to cut a jump short.
    pub fn set_vertical_speed(&mut self, up: f32) {
        self.fall_speed = -up;
    }

    /// The first solid thing or ground along a ray, not counting the walker.
    pub fn ray_past(&self, world: &World, origin: Vec3, dir: Vec3, max: f32) -> Option<crate::Hit> {
        world.ray_except(origin, dir, max, Some(self.collider))
    }

    /// One fixed step at `velocity` across the ground (x, z, metres a
    /// second), leaving the ground at `jump` metres a second upwards if
    /// given. The caller decides when a jump is allowed, so a player can
    /// still jump just after walking off a ledge. Call before [`World::step`].
    pub fn step_moving(&mut self, world: &mut World, velocity: Vec2, jump: Option<f32>) {
        let s = self.settings;
        let dt = crate::STEP;
        let wish = velocity;
        if let Some(up) = jump {
            self.fall_speed = -up;
            self.on_ground = false;
        }
        self.fall_speed += s.gravity * dt;
        let desired = Vec3::new(wish.x, -self.fall_speed, wish.y) * dt;
        let controller = KinematicCharacterController {
            up: rapier3d::math::Vector::Y,
            offset: CharacterLength::Absolute(0.02),
            slide: true,
            // Rapier's own step-up didn't trigger reliably in tests, so the
            // walker steps up ledges itself (below).
            autostep: None,
            max_slope_climb_angle: s.max_climb_degrees.to_radians(),
            min_slope_slide_angle: s.max_climb_degrees.to_radians(),
            // Snapping would hold a sliding walker on the slope.
            snap_to_ground: (!self.sliding).then_some(CharacterLength::Absolute(0.25)),
            ..KinematicCharacterController::default()
        };
        let shape = SharedShape::capsule_y(Self::half_straight(&s), s.radius);
        let filter = QueryFilter::default()
            .exclude_sensors()
            .exclude_rigid_body(self.body)
            .groups(world.groups(PLAYER_LAYER));
        let queries = world.inner.query_pipeline_with_filter(filter);
        let try_move = |from: Vec3, by: Vec3, hits: &mut Vec<CharacterCollision>| {
            let pose = rapier3d::math::Pose::from_translation(to_r(from));
            let m = controller.move_shape(dt, &queries, &*shape, &pose, to_r(by), |c| hits.push(c));
            (
                from + from_r(m.translation),
                m.grounded,
                m.is_sliding_down_slope,
            )
        };
        let was_on_ground = self.on_ground && jump.is_none();
        // What the walker bumped into, to push the things that move.
        let mut hits = Vec::new();
        let mut ignored = Vec::new();
        let (mut center, mut grounded, sliding) = try_move(self.center, desired, &mut hits);
        if was_on_ground
            && grounded
            && !sliding
            && wish.length() < 1e-5
            && self.fall_speed >= 0.0
            && (center - self.center).length() < STANDING_JITTER
        {
            // Standing still on ground it could climb: gravity pressing into
            // a slope comes back out across it a little every step, which
            // made the walker creep a few centimetres a minute. Stay put,
            // unless something shoved it further than that.
            center = self.center;
        }
        let wanted = Vec2::new(desired.x, desired.z);
        let got = Vec2::new(center.x - self.center.x, center.z - self.center.z);
        if was_on_ground && wanted.length() > 1e-5 && got.length() < 0.5 * wanted.length() {
            // Blocked: try stepping up onto a ledge no higher than step_height.
            let (raised, _, _) = try_move(self.center, Vec3::Y * s.step_height, &mut ignored);
            let (across, _, _) =
                try_move(raised, Vec3::new(desired.x, 0.0, desired.z), &mut ignored);
            let (down, down_grounded, _) =
                try_move(across, Vec3::NEG_Y * (s.step_height + 0.05), &mut ignored);
            let gained = Vec2::new(down.x - self.center.x, down.z - self.center.z);
            if down_grounded
                && gained.length() > got.length() + 1e-4
                && down.y - self.center.y <= s.step_height + 0.01
            {
                center = down;
                grounded = true;
            }
        }
        // Rapier's walker stops at things instead of shoving them, so give
        // the things it bumped into the push its blocked movement would give.
        if !hits.is_empty() {
            let inner = &mut world.inner;
            let filter = QueryFilter::default()
                .exclude_sensors()
                .exclude_rigid_body(self.body);
            let mut queries = inner.broad_phase.as_query_pipeline_mut(
                inner.narrow_phase.query_dispatcher(),
                &mut inner.bodies,
                &mut inner.colliders,
                filter,
            );
            controller.solve_character_collision_impulses(
                dt,
                &mut queries,
                &*shape,
                s.weight_kg.max(1.0),
                hits.iter(),
            );
        }
        let moved = (center - self.center) / dt;
        self.center = center;
        // Rapier's controller counts a slope too steep to climb as ground,
        // so the walker stood on it, stopped falling every step and could
        // jump its way up. Slide off it instead, falling as on ice.
        self.sliding = self.too_steep_below(world, &shape);
        self.on_ground = grounded && !self.sliding;
        if self.on_ground && self.fall_speed > 0.0 {
            self.fall_speed = 0.0;
        }
        self.touch(world, moved);
        if let Some(b) = world.inner.bodies.get_mut(self.body) {
            b.set_next_kinematic_position(rapier3d::math::Pose::from_translation(to_r(
                self.center,
            )));
        }
    }

    /// Whether the ground just under the walker is too steep to stand on.
    /// A capsule cast finds what the body rests on; a ray straight down from
    /// the bottom of the body checks it is a slope and not just the edge of
    /// a ledge the walker stands at, whose corner also looks steep.
    fn too_steep_below(&self, world: &World, shape: &SharedShape) -> bool {
        let s = self.settings;
        let limit = (s.max_climb_degrees + SLIDE_MARGIN_DEGREES).to_radians();
        let filter = QueryFilter::default()
            .exclude_sensors()
            .exclude_rigid_body(self.body)
            .groups(world.groups(PLAYER_LAYER));
        let queries = world.inner.query_pipeline_with_filter(filter);
        let pose = rapier3d::math::Pose::from_translation(to_r(self.center));
        let options = rapier3d::parry::query::ShapeCastOptions {
            max_time_of_impact: 0.1,
            target_distance: 0.0,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let Some((_, hit)) =
            queries.cast_shape(&pose, rapier3d::math::Vector::NEG_Y, &**shape, options)
        else {
            return false;
        };
        let up = from_r(hit.normal1).normalize_or_zero();
        let angle = up.dot(Vec3::Y).clamp(-1.0, 1.0).acos();
        if angle <= limit || up.y <= 1e-3 {
            // Gentle enough, or a wall beside it.
            return false;
        }
        let sphere = self.center - Vec3::Y * Self::half_straight(&s);
        let reach = s.radius / angle.cos().max(0.05) + 0.1;
        self.ray_past(world, sphere, Vec3::NEG_Y, reach)
            .is_some_and(|h| h.normal.dot(Vec3::Y).clamp(-1.0, 1.0).acos() > limit)
    }

    /// Report a touch for each thing that came within reach of the body
    /// since the last step, and an untouch for each that moved away. The
    /// ground isn't reported. `moved` is the walker's velocity this step.
    fn touch(&mut self, world: &mut World, moved: Vec3) {
        let s = self.settings;
        let body = SharedShape::capsule_y(Self::half_straight(&s), s.radius);
        let within = |margin: f32| -> Vec<(ThingId, crate::Touch)> {
            near(world, self.center, &body, Some(self.body), margin)
                .into_iter()
                .filter_map(|n| {
                    let t = crate::world::thing_of(n.data)?;
                    let normal = -n.normal;
                    let closing = moved - world.velocity(t).unwrap_or(Vec3::ZERO);
                    let speed = (-closing.dot(normal)).max(0.0);
                    (t != self.id).then_some((
                        t,
                        crate::Touch {
                            point: n.point,
                            normal,
                            speed,
                        },
                    ))
                })
                .collect()
        };
        let close = within(TOUCH_REACH);
        let held: BTreeSet<ThingId> = within(TOUCH_LETGO).into_iter().map(|(t, _)| t).collect();
        for &(t, touch) in &close {
            if !self.touching.contains(&t) {
                world.events.push(crate::Event::Touched {
                    a: Some(self.id),
                    b: Some(t),
                    touch,
                });
            }
        }
        let close: BTreeSet<ThingId> = close.into_iter().map(|(t, _)| t).collect();
        let touching: BTreeSet<ThingId> = held
            .into_iter()
            .filter(|t| close.contains(t) || self.touching.contains(t))
            .collect();
        for &t in self.touching.difference(&touching) {
            world.events.push(crate::Event::Untouched {
                a: Some(self.id),
                b: Some(t),
            });
        }
        self.touching = touching;
    }

    /// Take the walker out of the world.
    pub fn remove(self, world: &mut World) {
        world.walkers.retain(|&c| c != self.collider);
        world.inner.remove_collider(self.collider);
        world.inner.remove_body(self.body);
    }

    pub fn pose(&self) -> Pose {
        Pose::at(self.feet())
    }
}

/// The user data of every solid collider (not trigger zones) closer than
/// `margin` to `shape` standing at `center`; a negative margin finds only
/// what it is inside. Uses contact tests, which work with the ground's
/// heightfield where intersection tests don't.
fn near(
    world: &World,
    center: Vec3,
    shape: &SharedShape,
    skip: Option<RigidBodyHandle>,
    margin: f32,
) -> Vec<Near> {
    let inner = &world.inner;
    let pose = rapier3d::math::Pose::from_translation(to_r(center));
    let reach = margin.max(0.0);
    let mut aabb = shape.compute_aabb(&pose);
    aabb.mins -= rapier3d::math::Vector::splat(reach);
    aabb.maxs += rapier3d::math::Vector::splat(reach);
    let dispatcher = inner.narrow_phase.query_dispatcher();
    let mut filter = QueryFilter::default()
        .exclude_sensors()
        .groups(world.groups(PLAYER_LAYER));
    if let Some(body) = skip {
        filter = filter.exclude_rigid_body(body);
    }
    let queries = inner.query_pipeline_with_filter(filter);
    let mut found = Vec::new();
    // The boxes are where things were at the last step: a little out of
    // date for things that move, which `margin` and the next step cover.
    for (_, c) in queries.intersect_aabb_conservative(aabb) {
        let pos12 = pose.inv_mul(c.position());
        if let Ok(Some(contact)) = dispatcher.contact(&pos12, &**shape, c.shape(), reach)
            && contact.dist < margin
        {
            found.push(Near {
                data: c.user_data,
                point: from_r(pose.transform_point(contact.point1)),
                normal: from_r(pose.rotation * contact.normal1),
            });
        }
    }
    found
}

/// A collider [`near`] found: its user data, and the closest point on the
/// shape with the direction from the shape toward it, in the world.
struct Near {
    data: u128,
    point: Vec3,
    normal: Vec3,
}
