//! Running an effect: making particles, moving them and ending them.
//!
//! The simulation always moves in fixed steps of 1/60 s, so running to a
//! time gives the same picture every time. The preview, the still frame
//! (Reduce motion) and the tests all rely on that.

use crate::curve::{Colour, mix, tint};
use crate::effect::{Effect, Emitter, GRAVITY, Shape, Space, Start, SubWhen};
use glam::{Quat, Vec3};
use tf_core::Rng;

/// Seconds per simulation step.
pub const STEP: f32 = 1.0 / 60.0;
/// Particles in the whole effect at once, whatever the emitters ask.
pub const MAX_PARTICLES: usize = 20_000;
/// A sub-emitter's particles may start sub-emitters, this many levels deep.
const MAX_CHAIN: u8 = 3;
/// The effect moved further than this in one step: it jumped, so trails and
/// "per metre" emitters ignore the move.
const JUMP: f32 = 2.0;
/// A particle this close to an attracting point counts as there, in metres.
const ARRIVED: f32 = 0.15;

/// One particle.
#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    /// World position, or offset from the effect's centre for `Space::Follow`.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Seconds alive.
    pub age: f32,
    /// Seconds it lives.
    pub life: f32,
    /// Start size in metres.
    pub size: f32,
    /// Degrees.
    pub rotation: f32,
    /// Degrees per second at birth.
    pub spin: f32,
    /// Start colour.
    pub colour: Colour,
    /// 0..1, picks the first sprite picture.
    pub pick: f32,
    /// Turning axis for mesh particles.
    pub axis: Vec3,
    pub emitter: usize,
    /// Trail points, oldest first, in world space, with the time each was made.
    pub trail: Vec<(Vec3, f32)>,
    chain: u8,
}

impl Particle {
    /// 0 at birth, 1 at death.
    pub fn t(&self) -> f32 {
        (self.age / self.life.max(1e-4)).clamp(0.0, 1.0)
    }
}

/// How the effect's centre moves in the preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Motion {
    /// Stays at the middle of the stage, on the water.
    #[default]
    Still,
    /// Goes round in a circle 1 m above the water (trails, magic).
    Circle,
    /// Skips across the water like a thrown stone.
    Skip,
}

impl Motion {
    pub const ALL: [Motion; 3] = [Self::Still, Self::Circle, Self::Skip];

    pub fn label(self) -> &'static str {
        match self {
            Self::Still => "Stay still",
            Self::Circle => "Fly in a circle",
            Self::Skip => "Skip across water",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Still => "The effect stays in the middle of the stage.",
            Self::Circle => "The effect flies round in a circle, so you can see trails.",
            Self::Skip => {
                "The effect is carried by a stone that skips across the water. Emitters set to start \"Each time it touches water\" fire at every skip."
            }
        }
    }

    /// Where the effect's centre is at `time` seconds, `height` metres up.
    pub fn origin_at(self, time: f32, height: f32) -> Vec3 {
        match self {
            Self::Still => Vec3::Y * height,
            Self::Circle => {
                let a = time * std::f32::consts::TAU / 3.0;
                Vec3::new(1.5 * a.cos(), 1.0 + height, -1.5 * a.sin())
            }
            Self::Skip => skip_path(time),
        }
    }
}

/// Points where a skipping stone touches the water, along X.
const SKIPS: [f32; 6] = [-3.5, -0.9, 1.3, 2.9, 3.9, 4.5];
/// Metres per second along X.
const SKIP_SPEED: f32 = 5.0;
/// One throw, then a rest, in seconds.
pub const SKIP_PERIOD: f32 = 3.0;
/// How far under the water the stone dips at a touch, in metres.
const DIP: f32 = 0.04;

fn skip_path(time: f32) -> Vec3 {
    let t = time.rem_euclid(SKIP_PERIOD);
    // In from the left, falling from 1.2 m to the first touch.
    let start = Vec3::new(-6.0, 1.2, 0.0);
    let first = (SKIPS[0] - start.x) / SKIP_SPEED;
    if t < first {
        let f = t / first;
        return Vec3::new(
            start.x + (SKIPS[0] - start.x) * f,
            (start.y + DIP) * (1.0 - f * f) - DIP,
            0.0,
        );
    }
    let mut at = first;
    for w in SKIPS.windows(2) {
        let len = w[1] - w[0];
        let dur = len / SKIP_SPEED;
        if t < at + dur {
            let f = (t - at) / dur;
            let height = 0.22 * len;
            // Dips just under the water at each touch, so the touch is seen.
            return Vec3::new(w[0] + len * f, 4.0 * height * f * (1.0 - f) - DIP, 0.0);
        }
        at += dur;
    }
    // Sinks after the last skip.
    Vec3::new(SKIPS[SKIPS.len() - 1], -(t - at).min(1.0), 0.0)
}

/// Things the effect asks of the rest of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxEvent {
    /// Ask the water for a ripple. For the water tools' ripple function.
    Ripple {
        at: Vec3,
        strength: f32,
        radius: f32,
    },
    /// The effect's centre dipped into the water.
    TouchedWater { at: Vec3 },
}

/// The world around the effect.
pub struct Env<'a> {
    pub motion: Motion,
    /// Metres above the water for a still or circling effect.
    pub height: f32,
    /// Height of the water surface in metres, if there is water.
    pub water_level: Option<f32>,
    /// Wind in m/s at a point (from the weather).
    pub wind: &'a dyn Fn(Vec3) -> Vec3,
}

impl Env<'_> {
    /// No wind, water at height 0, effect standing still.
    pub fn calm() -> Env<'static> {
        Env {
            motion: Motion::Still,
            height: 0.0,
            water_level: Some(0.0),
            wind: &|_| Vec3::ZERO,
        }
    }

    /// Where the effect's centre is at `time`.
    pub fn origin_at(&self, time: f32) -> Vec3 {
        self.motion.origin_at(time, self.height)
    }
}

#[derive(Clone, Debug, Default)]
struct EmitterRun {
    /// Part of a particle still owed from the rate.
    carry: f32,
    /// Part of a particle still owed from "per metre".
    distance_carry: f32,
    /// Rounds each burst has fired in this play-through.
    fired: Vec<u32>,
    alive: u32,
}

/// An effect, running.
pub struct Sim {
    /// Seconds since the effect started.
    pub time: f32,
    pub particles: Vec<Particle>,
    runs: Vec<EmitterRun>,
    rng: Rng,
    /// Which play-through we are in (counts repeats).
    round: u32,
    origin: Vec3,
    events: Vec<FxEvent>,
    /// Real time not yet stepped.
    pending: f32,
}

impl Sim {
    pub fn new(effect: &Effect, env: &Env) -> Self {
        Self {
            time: 0.0,
            particles: Vec::new(),
            runs: vec![EmitterRun::default(); effect.emitters.len()],
            rng: Rng::new(effect.seed),
            round: 0,
            origin: env.origin_at(0.0),
            events: Vec::new(),
            pending: 0.0,
        }
    }

    /// Start again from time 0.
    pub fn restart(&mut self, effect: &Effect, env: &Env) {
        *self = Self::new(effect, env);
    }

    /// Where the effect's centre is now.
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    /// Play `seconds` of real time, in whole steps.
    pub fn advance(&mut self, effect: &Effect, env: &Env, seconds: f32) {
        self.pending += seconds.max(0.0);
        // Never more than a second at once, so a slow frame cannot stall.
        self.pending = self.pending.min(1.0);
        while self.pending >= STEP {
            self.pending -= STEP;
            self.step(effect, env);
        }
    }

    /// Show the effect as it is at `time`, stepping from the start if needed.
    pub fn run_to(&mut self, effect: &Effect, env: &Env, time: f32) {
        if time + STEP * 0.5 < self.time {
            self.restart(effect, env);
        }
        while self.time + STEP * 0.5 < time {
            self.step(effect, env);
        }
    }

    /// Events since the last call.
    pub fn take_events(&mut self) -> Vec<FxEvent> {
        std::mem::take(&mut self.events)
    }

    /// Nothing is left and nothing more will come.
    pub fn finished(&self, effect: &Effect) -> bool {
        !effect.repeats && self.time > effect.duration && self.particles.is_empty()
    }

    /// Particles from one emitter, alive now.
    pub fn count_of(&self, emitter: usize) -> u32 {
        self.runs.get(emitter).map_or(0, |r| r.alive)
    }

    /// World position of a particle.
    pub fn world_pos(&self, effect: &Effect, p: &Particle) -> Vec3 {
        match effect.emitters.get(p.emitter).map(|e| e.space) {
            Some(Space::Follow) => self.origin + p.pos,
            _ => p.pos,
        }
    }

    /// One fixed step.
    pub fn step(&mut self, effect: &Effect, env: &Env) {
        let dt = STEP;
        if self.runs.len() != effect.emitters.len() {
            // Emitters were added or removed while playing.
            self.runs
                .resize_with(effect.emitters.len(), EmitterRun::default);
            self.particles.retain(|p| p.emitter < effect.emitters.len());
        }
        let before = self.origin;
        self.time += dt;
        let duration = effect.duration.max(STEP);
        let round = (self.time / duration) as u32;
        if effect.repeats && round != self.round {
            self.round = round;
            for r in &mut self.runs {
                r.fired.clear();
            }
        }
        let local = if effect.repeats {
            self.time - round as f32 * duration
        } else {
            self.time
        };
        self.origin = env.origin_at(self.time);
        let moved = self.origin - before;
        let jumped = moved.length() > JUMP;
        let touched = env
            .water_level
            .is_some_and(|w| before.y > w && self.origin.y <= w && !jumped);
        if touched {
            let at = Vec3::new(self.origin.x, env.water_level.unwrap_or(0.0), self.origin.z);
            self.events.push(FxEvent::TouchedWater { at });
        }
        let playing = effect.repeats || self.time <= duration;

        // New particles.
        for (i, e) in effect.emitters.iter().enumerate() {
            if !e.on {
                continue;
            }
            let mut count = 0;
            match e.when {
                Start::Always if playing => {
                    let run = &mut self.runs[i];
                    run.carry += e.spawn.rate * dt;
                    if !jumped {
                        run.distance_carry += e.spawn.per_metre * moved.length();
                    }
                    let whole = run.carry.floor() + run.distance_carry.floor();
                    run.carry -= run.carry.floor();
                    run.distance_carry -= run.distance_carry.floor();
                    count += whole as u32;
                    run.fired.resize(e.spawn.bursts.len(), 0);
                    for (b, burst) in e.spawn.bursts.iter().enumerate() {
                        let rounds = if burst.repeat == 0 && burst.every > 0.0 {
                            u32::MAX
                        } else {
                            burst.repeat.max(1)
                        };
                        loop {
                            let fired = self.runs[i].fired[b];
                            let at = burst.time + fired as f32 * burst.every.max(0.0);
                            if fired >= rounds || at > local || at >= duration {
                                break;
                            }
                            self.runs[i].fired[b] += 1;
                            count += burst.count.sample(&mut self.rng);
                        }
                    }
                }
                Start::TouchWater if touched => {
                    for burst in &e.spawn.bursts {
                        count += burst.count.sample(&mut self.rng);
                    }
                }
                _ => {}
            }
            if count > 0 {
                let at = match e.when {
                    Start::TouchWater => {
                        Vec3::new(self.origin.x, env.water_level.unwrap_or(0.0), self.origin.z)
                    }
                    _ => self.origin,
                };
                self.spawn(effect, i, at, Vec3::ZERO, count, 0);
            }
        }

        // Move, age and end particles.
        let turn = effect.rotation();
        let mut births = Vec::new();
        let mut particles = std::mem::take(&mut self.particles);
        let mut kept = Vec::with_capacity(particles.len());
        for mut p in particles.drain(..) {
            let e = &effect.emitters[p.emitter];
            let follow = e.space == Space::Follow;
            let base = if follow { self.origin } else { Vec3::ZERO };
            let world_before = base + p.pos;
            let mut world = world_before;
            let f = &e.forces;

            let mut acc = Vec3::new(0.0, -GRAVITY * f.gravity, 0.0);
            if f.wind != 0.0 {
                acc += (env.wind)(world) * f.wind;
            }
            let mut arrived = false;
            if let Some(a) = &f.attract {
                let to = self.origin + turn * a.point - world;
                let dist = to.length();
                if dist < ARRIVED {
                    arrived = a.vanish_at_point;
                } else if a.reach <= 0.0 || dist < a.reach {
                    let falloff = if a.reach > 0.0 {
                        1.0 - dist / a.reach
                    } else {
                        1.0
                    };
                    acc += to / dist * a.strength * falloff;
                }
            }
            if f.wander != 0.0 {
                acc += wander_field(world / f.wander_size.max(0.05), self.time) * f.wander;
            }
            p.vel += acc * dt;
            if f.drag > 0.0 {
                p.vel *= (-f.drag * dt).exp();
            }
            world += p.vel * dt;
            if f.swirl != 0.0 {
                let spin = Quat::from_axis_angle(turn * Vec3::Y, (f.swirl * dt).to_radians());
                world = self.origin + spin * (world - self.origin);
            }

            // Water.
            let mut dead = arrived;
            if e.water.notice
                && let Some(level) = env.water_level
                && world_before.y > level
                && world.y <= level
            {
                let at = Vec3::new(world.x, level, world.z);
                if let Some(r) = e.water.ripple {
                    self.events.push(FxEvent::Ripple {
                        at,
                        strength: r.strength,
                        radius: r.radius,
                    });
                }
                births.push((p.emitter, SubWhen::HitWater, at, p.vel, p.chain));
                if e.water.vanish {
                    dead = true;
                } else {
                    world.y = level;
                    p.vel.y = -p.vel.y * e.water.bounce.clamp(0.0, 1.0);
                }
            }

            p.pos = world - if follow { self.origin } else { Vec3::ZERO };
            p.age += dt;
            p.rotation += p.spin * e.over_life.spin.eval(p.t()) * dt;
            if let Some(trail) = &e.trail {
                let far_enough = p
                    .trail
                    .last()
                    .is_none_or(|(q, _)| q.distance(world) >= trail.step);
                if far_enough {
                    p.trail.push((world, self.time));
                }
                let oldest = self.time - trail.lasts;
                let gone = p.trail.iter().take_while(|(_, t)| *t < oldest).count();
                p.trail.drain(..gone);
            }
            if p.age >= p.life {
                births.push((p.emitter, SubWhen::Death, world, p.vel, p.chain));
                dead = true;
            }
            if dead {
                self.runs[p.emitter].alive = self.runs[p.emitter].alive.saturating_sub(1);
            } else {
                kept.push(p);
            }
        }
        self.particles = kept;

        for (from, when, at, vel, chain) in births {
            self.start_sub_emitters(effect, from, when, at, vel, chain);
        }
    }

    fn start_sub_emitters(
        &mut self,
        effect: &Effect,
        from: usize,
        when: SubWhen,
        at: Vec3,
        vel: Vec3,
        chain: u8,
    ) {
        if chain >= MAX_CHAIN {
            return;
        }
        let subs = &effect.emitters[from].sub_emitters;
        for s in subs.iter().filter(|s| s.when == when) {
            let Some(child) = effect.emitters.get(s.emitter) else {
                continue;
            };
            if !child.on || self.rng.next_f32() >= s.chance {
                continue;
            }
            let mut count = 0;
            for b in &child.spawn.bursts {
                count += b.count.sample(&mut self.rng);
            }
            if count == 0 {
                count = 1;
            }
            let keep = vel * s.keep_speed.clamp(0.0, 1.0);
            self.spawn(effect, s.emitter, at, keep, count, chain + 1);
        }
    }

    /// Make `count` particles of emitter `index` around world point `at`.
    fn spawn(
        &mut self,
        effect: &Effect,
        index: usize,
        at: Vec3,
        inherit: Vec3,
        count: u32,
        chain: u8,
    ) {
        let e = &effect.emitters[index];
        let turn = effect.rotation();
        let mut births = Vec::new();
        for _ in 0..count {
            if self.runs[index].alive >= e.max_particles || self.particles.len() >= MAX_PARTICLES {
                break;
            }
            let p = self.make_particle(e, turn, index, at, inherit, chain);
            let world = match e.space {
                Space::Follow => self.origin + p.pos,
                Space::World => p.pos,
            };
            births.push((world, p.vel));
            self.runs[index].alive += 1;
            self.particles.push(p);
        }
        if e.sub_emitters.iter().any(|s| s.when == SubWhen::Birth) {
            for (world, vel) in births {
                self.start_sub_emitters(effect, index, SubWhen::Birth, world, vel, chain);
            }
        }
    }

    fn make_particle(
        &mut self,
        e: &Emitter,
        turn: Quat,
        index: usize,
        at: Vec3,
        inherit: Vec3,
        chain: u8,
    ) -> Particle {
        let rng = &mut self.rng;
        let (offset, dir) = sample_shape(&e.shape, rng);
        let (offset, dir) = (turn * offset, turn * dir);
        let speed = e.start.speed.sample(rng);
        let world = at + offset;
        let pos = match e.space {
            Space::Follow => world - self.origin,
            Space::World => world,
        };
        let colour = mix(e.start.colour[0], e.start.colour[1], rng.next_f32());
        Particle {
            pos,
            vel: dir * speed + inherit,
            age: 0.0,
            life: e.start.lifetime.sample(rng).max(0.01),
            size: e.start.size.sample(rng).max(0.0),
            rotation: e.start.rotation.sample(rng),
            spin: e.start.spin.sample(rng),
            colour,
            pick: rng.next_f32(),
            axis: random_dir(rng),
            emitter: index,
            trail: Vec::new(),
            chain,
        }
    }

    /// How a particle looks now: its colour and size after the over-life
    /// changes.
    pub fn look_of(&self, effect: &Effect, p: &Particle) -> (Colour, f32) {
        let e = &effect.emitters[p.emitter];
        let t = p.t();
        let colour = tint(p.colour, e.over_life.colour.eval(t));
        let size = p.size * e.over_life.size.eval(t).max(0.0);
        (colour, size)
    }
}

/// A random direction, all equally likely.
fn random_dir(rng: &mut Rng) -> Vec3 {
    let z = rng.range(-1.0, 1.0);
    let a = rng.range(0.0, std::f32::consts::TAU);
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(r * a.cos(), z, r * a.sin())
}

/// Where a new particle starts (offset from the centre) and which way it flies.
pub fn sample_shape(shape: &Shape, rng: &mut Rng) -> (Vec3, Vec3) {
    match *shape {
        Shape::Point => (Vec3::ZERO, random_dir(rng)),
        Shape::Sphere { radius, surface } => {
            let d = random_dir(rng);
            let r = if surface {
                radius
            } else {
                radius * rng.next_f32().cbrt()
            };
            (d * r, d)
        }
        Shape::Hemisphere { radius } => {
            let mut d = random_dir(rng);
            d.y = d.y.abs();
            (d * radius * rng.next_f32().cbrt(), d)
        }
        Shape::Cone { angle, radius } => {
            let frac = rng.next_f32().sqrt();
            let a = rng.range(0.0, std::f32::consts::TAU);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let tilt = (angle.clamp(0.0, 90.0) * frac).to_radians();
            (out * radius * frac, Vec3::Y * tilt.cos() + out * tilt.sin())
        }
        Shape::Box { size } => {
            let o = Vec3::new(
                rng.range(-0.5, 0.5),
                rng.range(-0.5, 0.5),
                rng.range(-0.5, 0.5),
            ) * size;
            (o, Vec3::Y)
        }
        Shape::Ring { radius, edge } => {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let r = if edge {
                radius
            } else {
                radius * rng.next_f32().sqrt()
            };
            (out * r, out)
        }
        Shape::Line { length } => (Vec3::new(rng.range(-0.5, 0.5) * length, 0.0, 0.0), Vec3::Y),
    }
}

/// A smooth, made-up push that changes slowly in space and time. About -1..1
/// on each axis.
pub fn wander_field(p: Vec3, t: f32) -> Vec3 {
    Vec3::new(
        (p.y * 1.7 + t * 0.9 + 1.3).sin() * 0.6 + (p.z * 1.1 - t * 0.6).cos() * 0.4,
        (p.z * 1.5 + t * 0.8 + 2.1).sin() * 0.6 + (p.x * 1.3 + t * 0.5).cos() * 0.4,
        (p.x * 1.6 - t * 0.7 + 0.4).sin() * 0.6 + (p.y * 1.2 + t * 0.9).cos() * 0.4,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{CountRange, Range};
    use crate::effect::{Attract, Burst, RippleAsk, Spawn, SubEmitter, Trail, WaterHit};

    fn one(e: Emitter) -> Effect {
        Effect {
            emitters: vec![e],
            ..Default::default()
        }
    }

    fn burst(n: u32) -> Emitter {
        Emitter {
            spawn: Spawn::burst(CountRange::fixed(n)),
            ..Default::default()
        }
    }

    #[test]
    fn rate_makes_about_rate_per_second() {
        let mut e = Emitter::default();
        e.spawn.rate = 30.0;
        e.start.lifetime = Range::fixed(5.0);
        let fx = one(e);
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        let n = sim.particles.len();
        assert!((29..=31).contains(&n), "{n}");
        assert_eq!(sim.count_of(0), n as u32);
    }

    #[test]
    fn same_seed_same_picture() {
        let fx = crate::presets::Preset::Sparks.effect();
        let env = Env::calm();
        let mut a = Sim::new(&fx, &env);
        let mut b = Sim::new(&fx, &env);
        a.run_to(&fx, &env, 0.8);
        b.advance(&fx, &env, 0.4);
        b.advance(&fx, &env, 0.4);
        b.run_to(&fx, &env, 0.8);
        assert_eq!(a.particles, b.particles);
        // Going back steps again from the start and gives the same frame.
        b.run_to(&fx, &env, 0.3);
        b.run_to(&fx, &env, 0.8);
        assert_eq!(a.particles, b.particles);
    }

    #[test]
    fn bursts_fire_once_per_round_and_repeat_with_the_effect() {
        let mut e = burst(10);
        e.start.lifetime = Range::fixed(0.2);
        let fx = Effect {
            duration: 1.0,
            repeats: true,
            ..one(e)
        };
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 0.1);
        assert_eq!(sim.particles.len(), 10);
        sim.run_to(&fx, &env, 0.9);
        assert_eq!(sim.particles.len(), 0);
        sim.run_to(&fx, &env, 1.1);
        assert_eq!(sim.particles.len(), 10);
    }

    #[test]
    fn repeating_bursts() {
        let mut e = Emitter {
            spawn: Spawn {
                rate: 0.0,
                per_metre: 0.0,
                bursts: vec![Burst {
                    time: 0.0,
                    count: CountRange::fixed(5),
                    repeat: 3,
                    every: 0.2,
                }],
            },
            ..Default::default()
        };
        e.start.lifetime = Range::fixed(5.0);
        let fx = Effect {
            duration: 2.0,
            repeats: false,
            ..one(e)
        };
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        assert_eq!(sim.particles.len(), 15);
    }

    #[test]
    fn non_repeating_effect_finishes() {
        let mut e = burst(5);
        e.start.lifetime = Range::fixed(0.3);
        let fx = Effect {
            duration: 0.5,
            repeats: false,
            ..one(e)
        };
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        assert!(sim.finished(&fx));
    }

    #[test]
    fn gravity_pulls_down_and_drag_slows() {
        let mut e = burst(1);
        e.shape = Shape::Point;
        e.start.speed = Range::fixed(0.0);
        e.start.lifetime = Range::fixed(5.0);
        e.forces.gravity = 1.0;
        let fx = one(e.clone());
        let env = Env {
            water_level: None,
            ..Env::calm()
        };
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        let fall = -sim.particles[0].pos.y;
        assert!((fall - 0.5 * GRAVITY).abs() < 0.2, "{fall}");

        e.forces.drag = 2.0;
        let fx = one(e);
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        assert!(-sim.particles[0].pos.y < fall * 0.6);
    }

    #[test]
    fn wind_pushes_along_its_direction() {
        let mut e = burst(1);
        e.shape = Shape::Point;
        e.start.speed = Range::fixed(0.0);
        e.start.lifetime = Range::fixed(5.0);
        e.forces.wind = 1.0;
        let fx = one(e);
        let env = Env {
            motion: Motion::Still,
            height: 0.0,
            water_level: None,
            wind: &|_| Vec3::new(3.0, 0.0, 0.0),
        };
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        let p = sim.particles[0].pos;
        assert!(p.x > 1.0 && p.z.abs() < 1e-4, "{p}");
    }

    #[test]
    fn attract_pulls_in_and_can_swallow() {
        let mut e = burst(20);
        e.shape = Shape::Ring {
            radius: 2.0,
            edge: true,
        };
        e.start.speed = Range::fixed(0.0);
        e.start.lifetime = Range::fixed(10.0);
        e.forces.attract = Some(Attract {
            point: Vec3::ZERO,
            strength: 8.0,
            reach: 0.0,
            vanish_at_point: true,
        });
        e.forces.drag = 3.0;
        let fx = Effect {
            repeats: false,
            duration: 10.0,
            ..one(e)
        };
        let env = Env {
            water_level: None,
            ..Env::calm()
        };
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 0.5);
        let mean: f32 =
            sim.particles.iter().map(|p| p.pos.length()).sum::<f32>() / sim.particles.len() as f32;
        assert!(mean < 2.0, "{mean}");
        sim.run_to(&fx, &env, 6.0);
        assert!(sim.particles.len() < 20);
    }

    #[test]
    fn swirl_turns_around_the_centre() {
        let mut e = burst(1);
        e.shape = Shape::Ring {
            radius: 1.0,
            edge: true,
        };
        e.start.speed = Range::fixed(0.0);
        e.start.lifetime = Range::fixed(5.0);
        e.forces.swirl = 90.0;
        let fx = one(e);
        let env = Env {
            water_level: None,
            ..Env::calm()
        };
        let mut sim = Sim::new(&fx, &env);
        sim.step(&fx, &env);
        let start = sim.particles[0].pos;
        sim.run_to(&fx, &env, 1.0 + STEP);
        let end = sim.particles[0].pos;
        assert!((end.length() - 1.0).abs() < 1e-3);
        let angle = start.angle_between(end).to_degrees();
        assert!((angle - 90.0).abs() < 2.0, "{angle}");
    }

    #[test]
    fn water_hits_make_ripples_and_sub_emitters() {
        let mut drop = burst(5);
        drop.shape = Shape::Point;
        drop.start.speed = Range::fixed(3.0);
        drop.start.lifetime = Range::fixed(5.0);
        drop.forces.gravity = 1.0;
        drop.water = WaterHit {
            notice: true,
            vanish: true,
            bounce: 0.0,
            ripple: Some(RippleAsk {
                strength: 0.5,
                radius: 0.3,
            }),
        };
        drop.sub_emitters.push(SubEmitter {
            when: SubWhen::HitWater,
            emitter: 1,
            chance: 1.0,
            keep_speed: 0.0,
        });
        let mut splash = burst(3);
        splash.when = Start::FromOtherEmitter;
        splash.start.lifetime = Range::fixed(5.0);
        let fx = Effect {
            emitters: vec![drop, splash],
            ..Default::default()
        };
        let env = Env {
            motion: Motion::Still,
            height: 0.0,
            water_level: Some(-0.5),
            wind: &|_| Vec3::ZERO,
        };
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.8);
        let ripples = sim
            .take_events()
            .iter()
            .filter(|e| matches!(e, FxEvent::Ripple { .. }))
            .count();
        // Drops that fly upward come down and hit; drops that start downward hit at once.
        assert!(ripples >= 1, "{ripples}");
        assert_eq!(sim.count_of(1), ripples as u32 * 3);
        assert_eq!(sim.count_of(0), 5 - ripples as u32);
    }

    #[test]
    fn death_sub_emitters_start_where_particles_end() {
        let mut parent = burst(4);
        parent.start.lifetime = Range::fixed(0.25);
        parent.sub_emitters.push(SubEmitter {
            when: SubWhen::Death,
            emitter: 1,
            chance: 1.0,
            keep_speed: 0.0,
        });
        let mut child = burst(2);
        child.when = Start::FromOtherEmitter;
        child.start.lifetime = Range::fixed(5.0);
        let fx = Effect {
            emitters: vec![parent, child],
            repeats: false,
            ..Default::default()
        };
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 0.5);
        assert_eq!(sim.count_of(0), 0);
        assert_eq!(sim.count_of(1), 8);
    }

    #[test]
    fn sub_emitter_chains_stop() {
        // An emitter that starts itself at every birth must not run away.
        let mut e = burst(2);
        e.sub_emitters.push(SubEmitter {
            when: SubWhen::Birth,
            emitter: 0,
            chance: 1.0,
            keep_speed: 0.0,
        });
        let fx = one(e);
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.step(&fx, &env);
        assert!(sim.particles.len() <= 2 + 4 + 8 + 16);
    }

    #[test]
    fn max_particles_is_kept() {
        let mut e = burst(500);
        e.max_particles = 50;
        let fx = one(e);
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.step(&fx, &env);
        assert_eq!(sim.particles.len(), 50);
    }

    #[test]
    fn trails_keep_recent_points_only() {
        let mut e = burst(1);
        e.shape = Shape::Point;
        e.start.lifetime = Range::fixed(5.0);
        e.trail = Some(Trail {
            lasts: 0.25,
            step: 0.0,
            ..Default::default()
        });
        let fx = one(e);
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 2.0);
        let n = sim.particles[0].trail.len();
        assert!((14..=16).contains(&n), "{n}");
    }

    #[test]
    fn skipping_stone_touches_water_at_each_skip() {
        let mut splash = burst(4);
        splash.when = Start::TouchWater;
        splash.start.lifetime = Range::fixed(0.2);
        let fx = Effect {
            duration: SKIP_PERIOD,
            ..one(splash)
        };
        let env = Env {
            motion: Motion::Skip,
            ..Env::calm()
        };
        let mut sim = Sim::new(&fx, &env);
        let mut touches = 0;
        let mut made = 0;
        let mut last = 0;
        while sim.time < SKIP_PERIOD - STEP {
            sim.step(&fx, &env);
            touches += sim
                .take_events()
                .iter()
                .filter(|e| matches!(e, FxEvent::TouchedWater { .. }))
                .count();
            let n = sim.particles.len();
            if n > last {
                made += n - last;
            }
            last = n;
        }
        assert_eq!(touches, SKIPS.len());
        assert_eq!(made, SKIPS.len() * 4);
    }

    #[test]
    fn follow_space_moves_with_the_effect() {
        let mut e = burst(1);
        e.shape = Shape::Point;
        e.start.speed = Range::fixed(0.0);
        e.start.lifetime = Range::fixed(5.0);
        e.space = Space::Follow;
        let fx = one(e.clone());
        let env = Env {
            motion: Motion::Circle,
            height: 0.0,
            water_level: None,
            wind: &|_| Vec3::ZERO,
        };
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        let p = &sim.particles[0];
        assert!(sim.world_pos(&fx, p).distance(sim.origin()) < 1e-4);

        e.space = Space::World;
        let fx = one(e);
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.0);
        let p = &sim.particles[0];
        assert!(sim.world_pos(&fx, p).distance(sim.origin()) > 0.5);
    }

    #[test]
    fn shapes_start_where_they_say() {
        let mut rng = Rng::new(9);
        for _ in 0..200 {
            let (o, d) = sample_shape(
                &Shape::Cone {
                    angle: 30.0,
                    radius: 0.5,
                },
                &mut rng,
            );
            assert!(o.y == 0.0 && o.length() <= 0.5 + 1e-5);
            assert!(d.angle_between(Vec3::Y).to_degrees() <= 30.0 + 1e-3);
            let (o, d) = sample_shape(
                &Shape::Ring {
                    radius: 2.0,
                    edge: true,
                },
                &mut rng,
            );
            assert!((o.length() - 2.0).abs() < 1e-4 && d.y == 0.0);
            let (o, d) = sample_shape(&Shape::Hemisphere { radius: 1.0 }, &mut rng);
            assert!(d.y >= 0.0 && o.length() <= 1.0 + 1e-5);
        }
    }

    #[test]
    fn turning_the_effect_stands_a_ring_up() {
        let mut e = burst(40);
        e.shape = Shape::Ring {
            radius: 1.0,
            edge: true,
        };
        e.start.speed = Range::fixed(0.0);
        let fx = Effect {
            turn: Vec3::new(90.0, 0.0, 0.0),
            ..one(e)
        };
        let env = Env {
            water_level: None,
            ..Env::calm()
        };
        let mut sim = Sim::new(&fx, &env);
        sim.step(&fx, &env);
        // Standing up: the ring is in the X-Y plane, so particles go above and below.
        assert!(sim.particles.iter().all(|p| p.pos.z.abs() < 1e-4));
        assert!(sim.particles.iter().any(|p| p.pos.y > 0.5));
    }

    #[test]
    fn editing_while_playing_is_safe() {
        let mut fx = crate::presets::Preset::PortalSwirl.effect();
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 0.5);
        fx.remove_emitter(0);
        sim.step(&fx, &env);
        fx.emitters.push(Emitter::default());
        fx.emitters.push(Emitter::default());
        sim.step(&fx, &env);
        assert!(sim.particles.iter().all(|p| p.emitter < fx.emitters.len()));
    }
}
