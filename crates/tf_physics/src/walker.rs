//! A walking player: a capsule that walks over the ground and things,
//! climbs gentle slopes, steps up small ledges, falls and jumps.

use crate::shape::to_r;
use crate::world::{Pose, ThingId, World, from_r};
use rapier3d::control::{CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;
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

pub struct Walker {
    pub settings: WalkerSettings,
    id: ThingId,
    body: RigidBodyHandle,
    collider: ColliderHandle,
    /// Centre of the capsule.
    center: Vec3,
    fall_speed: f32,
    on_ground: bool,
}

impl Walker {
    /// Stand a walker with its feet at `feet`. `id` must not be used by
    /// anything else in the world; trigger zones report it as `other`.
    pub fn new(world: &mut World, id: ThingId, feet: Vec3, settings: WalkerSettings) -> Self {
        let center = feet + Vec3::Y * settings.height * 0.5;
        let (body, collider) = world.inner.insert(
            RigidBodyBuilder::kinematic_position_based()
                .translation(to_r(center))
                .user_data(id.0 as u128 + 1),
            ColliderBuilder::capsule_y(Self::half_straight(&settings), settings.radius)
                .user_data(id.0 as u128 + 1)
                .active_events(ActiveEvents::COLLISION_EVENTS)
                .active_collision_types(ActiveCollisionTypes::all()),
        );
        Self {
            settings,
            id,
            body,
            collider,
            center,
            fall_speed: 0.0,
            on_ground: false,
        }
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
            snap_to_ground: Some(CharacterLength::Absolute(0.25)),
            ..KinematicCharacterController::default()
        };
        let shape = SharedShape::capsule_y(Self::half_straight(&s), s.radius);
        let filter = QueryFilter::default()
            .exclude_sensors()
            .exclude_rigid_body(self.body);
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
        self.center = center;
        self.on_ground = grounded;
        if self.on_ground && self.fall_speed > 0.0 {
            self.fall_speed = 0.0;
        }
        if let Some(b) = world.inner.bodies.get_mut(self.body) {
            b.set_next_kinematic_position(rapier3d::math::Pose::from_translation(to_r(
                self.center,
            )));
        }
    }

    /// Take the walker out of the world.
    pub fn remove(self, world: &mut World) {
        world.inner.remove_collider(self.collider);
        world.inner.remove_body(self.body);
    }

    pub fn pose(&self) -> Pose {
        Pose::at(self.feet())
    }
}
