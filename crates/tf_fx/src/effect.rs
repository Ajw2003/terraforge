//! What an effect is made of. An effect holds one or more emitters; each
//! emitter makes particles and says how they move and look.
//!
//! Units: metres, seconds and degrees. Y is up. Positions are TerraForge
//! space (right-handed); the Unity export flips X (see `unity.rs`).

use crate::curve::{Colour, CountRange, Curve, Gradient, Range};
use crate::sim::Motion;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// A whole effect: a spell, a splash, a trail.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effect {
    pub name: String,
    pub emitters: Vec<Emitter>,
    /// How long one play lasts, in seconds. Emitters stop making new
    /// particles after this unless the effect repeats.
    pub duration: f32,
    /// Start again from the beginning after `duration`.
    pub repeats: bool,
    /// Picks the random numbers. The same seed gives the same effect.
    pub seed: u64,
    /// How the whole effect is turned, in degrees: x tips it forward
    /// (90 stands a flat ring up like a portal), y turns it around.
    /// Gravity still pulls straight down.
    pub turn: Vec3,
    /// How the preview stage shows this effect. Not exported.
    pub preview: PreviewHints,
}

/// How the preview stage shows an effect. Saved with it, not exported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreviewHints {
    pub motion: Motion,
    /// Metres above the water where the effect's centre sits.
    pub height: f32,
    /// Show it on paper instead of the dark stage (for the ink look).
    pub paper: bool,
}

impl Default for PreviewHints {
    fn default() -> Self {
        Self {
            motion: Motion::Still,
            height: 0.0,
            paper: false,
        }
    }
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            name: "New effect".into(),
            emitters: vec![Emitter::default()],
            duration: 2.0,
            repeats: true,
            seed: 1,
            turn: Vec3::ZERO,
            preview: PreviewHints::default(),
        }
    }
}

impl Effect {
    /// The effect's turn as a rotation.
    pub fn rotation(&self) -> Quat {
        let t = self.turn;
        Quat::from_euler(
            EulerRot::YXZ,
            t.y.to_radians(),
            t.x.to_radians(),
            t.z.to_radians(),
        )
    }

    /// Index of the emitter with this name, if any.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.emitters.iter().position(|e| e.name == name)
    }

    /// A name not used by any emitter yet, built from `base`.
    pub fn free_name(&self, base: &str) -> String {
        if self.find(base).is_none() {
            return base.to_string();
        }
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|n| self.find(n).is_none())
            .expect("some number is free")
    }

    /// Remove emitter `index` and fix sub-emitter links that pointed past it.
    pub fn remove_emitter(&mut self, index: usize) -> Option<Emitter> {
        if index >= self.emitters.len() {
            return None;
        }
        let removed = self.emitters.remove(index);
        for e in &mut self.emitters {
            e.sub_emitters.retain(|s| s.emitter != index);
            for s in &mut e.sub_emitters {
                if s.emitter > index {
                    s.emitter -= 1;
                }
            }
        }
        Some(removed)
    }

    /// Add `other`'s emitters after ours, keeping its sub-emitter links.
    pub fn append(&mut self, other: &Effect) {
        let offset = self.emitters.len();
        for e in &other.emitters {
            let mut e = e.clone();
            e.name = self.free_name(&e.name);
            for s in &mut e.sub_emitters {
                s.emitter += offset;
            }
            self.emitters.push(e);
        }
        self.duration = self.duration.max(other.duration);
    }

    /// Fix values that cannot work (negative sizes, broken links, ...).
    /// Returns a plain note for each fix, so a loaded file can say what changed.
    pub fn repair(&mut self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.duration.is_nan() || self.duration <= 0.0 {
            self.duration = 1.0;
            notes.push("The effect length was not above 0 s, so it is now 1 s.".into());
        }
        let n = self.emitters.len();
        for (i, e) in self.emitters.iter_mut().enumerate() {
            let before = e.sub_emitters.len();
            e.sub_emitters.retain(|s| s.emitter < n && s.emitter != i);
            if e.sub_emitters.len() != before {
                notes.push(format!(
                    "{}: removed a link to an emitter that is not there.",
                    e.name
                ));
            }
            e.start.lifetime = e.start.lifetime.sorted();
            e.start.lifetime.min = e.start.lifetime.min.max(0.01);
            e.start.lifetime.max = e.start.lifetime.max.max(e.start.lifetime.min);
            e.start.size = e.start.size.sorted();
            e.start.size.min = e.start.size.min.max(0.0);
            e.start.speed = e.start.speed.sorted();
            e.start.rotation = e.start.rotation.sorted();
            e.start.spin = e.start.spin.sorted();
            e.spawn.rate = e.spawn.rate.max(0.0);
            e.spawn.per_metre = e.spawn.per_metre.max(0.0);
            e.max_particles = e.max_particles.clamp(1, MAX_PARTICLES_PER_EMITTER);
            e.over_life.colour.tidy();
            e.over_life.size.tidy();
            e.over_life.spin.tidy();
            if let Some(t) = &mut e.trail {
                t.colour.tidy();
                t.lasts = t.lasts.max(0.01);
            }
            if let Look::Sprite(s) = &mut e.look.kind {
                s.columns = s.columns.clamp(1, 16);
                s.rows = s.rows.clamp(1, 16);
            }
        }
        notes
    }

    /// Longest time any particle can live, in seconds.
    pub fn longest_life(&self) -> f32 {
        self.emitters
            .iter()
            .map(|e| e.start.lifetime.max)
            .fold(0.0, f32::max)
    }
}

/// No emitter makes more particles than this at once, so a typo cannot
/// freeze the editor.
pub const MAX_PARTICLES_PER_EMITTER: u32 = 5000;

/// One source of particles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Emitter {
    pub name: String,
    /// Off emitters make nothing but keep their settings.
    pub on: bool,
    pub when: Start,
    pub spawn: Spawn,
    pub shape: Shape,
    pub start: StartValues,
    pub forces: Forces,
    pub over_life: OverLife,
    pub look: LookSettings,
    pub trail: Option<Trail>,
    pub water: WaterHit,
    /// Other emitters started by this one's particles.
    pub sub_emitters: Vec<SubEmitter>,
    /// World: particles stay where they were made when the effect moves
    /// (smoke behind a torch). Follow: they move with the effect.
    pub space: Space,
    pub max_particles: u32,
}

impl Default for Emitter {
    fn default() -> Self {
        Self {
            name: "Emitter".into(),
            on: true,
            when: Start::Always,
            spawn: Spawn::default(),
            shape: Shape::Cone {
                angle: 25.0,
                radius: 0.1,
            },
            start: StartValues::default(),
            forces: Forces::default(),
            over_life: OverLife::default(),
            look: LookSettings::default(),
            trail: None,
            water: WaterHit::default(),
            sub_emitters: Vec::new(),
            space: Space::World,
            max_particles: 1000,
        }
    }
}

/// When an emitter makes particles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Start {
    /// From the moment the effect plays, for its length.
    #[default]
    Always,
    /// Each time the effect's centre dips into the water (a skipping stone).
    /// Fires its bursts once per touch.
    TouchWater,
    /// Only when another emitter's particles start it (see `SubEmitter`).
    FromOtherEmitter,
}

impl Start {
    pub const ALL: [Start; 3] = [Self::Always, Self::TouchWater, Self::FromOtherEmitter];

    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "When the effect plays",
            Self::TouchWater => "Each time it touches water",
            Self::FromOtherEmitter => "Only from another emitter",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Always => "Makes particles from the start, for the length of the effect.",
            Self::TouchWater => {
                "Fires its bursts each time the effect's centre dips into the water, like a skipping stone."
            }
            Self::FromOtherEmitter => {
                "Waits until another emitter's particles start it, for example sparks when a drop dies."
            }
        }
    }
}

/// How many particles, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spawn {
    /// Particles made each second.
    pub rate: f32,
    /// Particles made for each metre the effect moves (good for trails).
    pub per_metre: f32,
    pub bursts: Vec<Burst>,
}

impl Default for Spawn {
    fn default() -> Self {
        Self {
            rate: 20.0,
            per_metre: 0.0,
            bursts: Vec::new(),
        }
    }
}

impl Spawn {
    /// Bursts only.
    pub fn burst(count: CountRange) -> Self {
        Self {
            rate: 0.0,
            per_metre: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count,
                repeat: 1,
                every: 0.5,
            }],
        }
    }

    /// Particles from one round of every burst, at their middle count.
    pub fn burst_total(&self) -> u32 {
        self.bursts
            .iter()
            .map(|b| (b.count.min + b.count.max) / 2)
            .sum()
    }
}

/// Many particles at once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    /// Seconds after the effect starts.
    pub time: f32,
    pub count: CountRange,
    /// How many times it fires. 0 means again and again for the whole effect.
    pub repeat: u32,
    /// Seconds between repeats.
    pub every: f32,
}

/// Where new particles appear and which way they first move.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// From one spot, every direction.
    Point,
    /// From inside a ball, moving outward. `surface`: only from its skin.
    Sphere { radius: f32, surface: bool },
    /// The top half of a ball: outward and up.
    Hemisphere { radius: f32 },
    /// Upward in a cone. `angle` is how far from straight up, in degrees.
    Cone { angle: f32, radius: f32 },
    /// From inside a box, moving up.
    Box { size: Vec3 },
    /// A flat ring on the ground, moving outward. `edge`: only from its edge.
    Ring { radius: f32, edge: bool },
    /// Along a line on the X axis, moving up.
    Line { length: f32 },
}

impl Shape {
    pub const NAMES: [&'static str; 7] = [
        "Point",
        "Ball",
        "Half ball",
        "Cone",
        "Box",
        "Flat ring",
        "Line",
    ];

    pub fn name(&self) -> &'static str {
        Self::NAMES[self.index()]
    }

    pub fn index(&self) -> usize {
        match self {
            Self::Point => 0,
            Self::Sphere { .. } => 1,
            Self::Hemisphere { .. } => 2,
            Self::Cone { .. } => 3,
            Self::Box { .. } => 4,
            Self::Ring { .. } => 5,
            Self::Line { .. } => 6,
        }
    }

    pub fn help(&self) -> &'static str {
        match self {
            Self::Point => "All particles start at the centre and fly in any direction.",
            Self::Sphere { .. } => "Particles start inside a ball and fly outward.",
            Self::Hemisphere { .. } => {
                "Particles start in the top half of a ball and fly up and out."
            }
            Self::Cone { .. } => "Particles fly upward, spreading out like a fountain.",
            Self::Box { .. } => "Particles start anywhere in a box and fly up.",
            Self::Ring { .. } => "Particles start on a flat ring on the ground and fly outward.",
            Self::Line { .. } => "Particles start along a line and fly up.",
        }
    }

    /// A shape of kind `index` with sensible sizes, keeping the size of `self`
    /// where it makes sense.
    pub fn with_index(&self, index: usize) -> Self {
        let r = self.rough_size().max(0.05);
        match index {
            0 => Self::Point,
            1 => Self::Sphere {
                radius: r,
                surface: false,
            },
            2 => Self::Hemisphere { radius: r },
            3 => Self::Cone {
                angle: 25.0,
                radius: r,
            },
            4 => Self::Box {
                size: Vec3::splat(r * 2.0),
            },
            5 => Self::Ring {
                radius: r,
                edge: true,
            },
            _ => Self::Line { length: r * 2.0 },
        }
    }

    fn rough_size(&self) -> f32 {
        match *self {
            Self::Point => 0.2,
            Self::Sphere { radius, .. }
            | Self::Hemisphere { radius }
            | Self::Cone { radius, .. }
            | Self::Ring { radius, .. } => radius,
            Self::Box { size } => size.max_element() * 0.5,
            Self::Line { length } => length * 0.5,
        }
    }
}

/// Values each particle starts with, picked at random between two numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartValues {
    /// Seconds.
    pub lifetime: Range,
    /// Metres per second, in the direction the shape gives.
    pub speed: Range,
    /// Metres across.
    pub size: Range,
    /// Degrees.
    pub rotation: Range,
    /// Degrees per second.
    pub spin: Range,
    /// Each particle gets a colour between these two.
    pub colour: [Colour; 2],
}

impl Default for StartValues {
    fn default() -> Self {
        Self {
            lifetime: Range::new(1.0, 1.5),
            speed: Range::new(1.5, 2.5),
            size: Range::new(0.15, 0.25),
            rotation: Range::new(0.0, 360.0),
            spin: Range::fixed(0.0),
            colour: [[1.0; 4], [1.0; 4]],
        }
    }
}

/// What pushes particles once they are moving.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Forces {
    /// 1 = normal Earth gravity (9.81 m/s² down), 0 = none, below 0 = floats up.
    pub gravity: f32,
    /// How much the weather's wind pushes: 0 = not at all, 1 = fully.
    pub wind: f32,
    /// Air slowing particles down, per second. 0 = no slowing.
    pub drag: f32,
    /// Pull toward a point (a portal's centre).
    pub attract: Option<Attract>,
    /// Turn around the effect's upright axis, in degrees per second.
    pub swirl: f32,
    /// Random, smooth push that makes smoke and magic wander, in m/s².
    pub wander: f32,
    /// How big the wander's swirls are, in metres.
    pub wander_size: f32,
}

impl Default for Forces {
    fn default() -> Self {
        Self {
            gravity: 0.0,
            wind: 0.0,
            drag: 0.0,
            attract: None,
            swirl: 0.0,
            wander: 0.0,
            wander_size: 1.0,
        }
    }
}

/// Earth's pull, in m/s².
pub const GRAVITY: f32 = 9.81;

/// Pull toward a point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attract {
    /// Where, relative to the effect's centre, in metres.
    pub point: Vec3,
    /// m/s² at the point. Below 0 pushes away.
    pub strength: f32,
    /// Particles further than this (metres) feel nothing. 0 = everywhere.
    pub reach: f32,
    /// Particles that reach the point vanish (sucked into a portal).
    pub vanish_at_point: bool,
}

impl Default for Attract {
    fn default() -> Self {
        Self {
            point: Vec3::ZERO,
            strength: 4.0,
            reach: 0.0,
            vanish_at_point: false,
        }
    }
}

/// How a particle changes from birth (0) to death (1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverLife {
    /// Multiplies the start colour. Opacity fades live here.
    pub colour: Gradient,
    /// Multiplies the start size.
    pub size: Curve,
    /// Multiplies the start spin.
    pub spin: Curve,
}

impl Default for OverLife {
    fn default() -> Self {
        Self {
            colour: Gradient::fade_out(),
            size: Curve::constant(1.0),
            spin: Curve::constant(1.0),
        }
    }
}

/// How particles are drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookSettings {
    pub kind: Look,
    pub blend: Blend,
    pub facing: Facing,
    /// For `Facing::AlongMotion`: how long a streak is per m/s of speed, in seconds.
    pub stretch: f32,
    /// A material made in the material editor, by file path. Empty uses the
    /// plain particle look. The preview always uses the plain look.
    pub material: String,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            kind: Look::Sprite(SpriteSheet::single(Sprite::SoftDot)),
            blend: Blend::Normal,
            facing: Facing::Camera,
            stretch: 0.05,
            material: String::new(),
        }
    }
}

/// Flat pictures or small 3D shapes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Look {
    Sprite(SpriteSheet),
    Mesh(ParticleMesh),
}

/// A picture, or a grid of pictures played as a flip book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteSheet {
    pub picture: Picture,
    pub columns: u32,
    pub rows: u32,
    /// How many times the flip book plays over a particle's life. 0 = each
    /// particle keeps one picture.
    pub cycles: f32,
    /// Start each particle on a random picture of the sheet.
    pub random_start: bool,
}

impl Default for SpriteSheet {
    fn default() -> Self {
        Self::single(Sprite::SoftDot)
    }
}

impl SpriteSheet {
    pub fn single(sprite: Sprite) -> Self {
        let (columns, rows) = sprite.grid();
        Self {
            picture: Picture::Builtin(sprite),
            columns,
            rows,
            cycles: 0.0,
            random_start: columns * rows > 1,
        }
    }

    pub fn frames(&self) -> u32 {
        self.columns.max(1) * self.rows.max(1)
    }

    /// Which picture of the sheet to show, given the particle's age (0..1)
    /// and its random start (0..1).
    pub fn frame_at(&self, t: f32, start: f32) -> u32 {
        let n = self.frames();
        let first = if self.random_start {
            (start * n as f32) as u32
        } else {
            0
        };
        let played = (t.clamp(0.0, 1.0) * self.cycles * n as f32) as u32;
        (first + played) % n
    }
}

/// Where a sprite's picture comes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Picture {
    Builtin(Sprite),
    /// A .png file. White parts take the particle's colour.
    File(String),
}

/// Pictures that come with TerraForge. All are white, so particles can be
/// any colour, and are written next to a Unity export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sprite {
    SoftDot,
    Spark,
    Puff,
    Ring,
    Star,
    /// Four ragged ink blots in a 2 by 2 sheet.
    InkBlots,
    /// Four soft smoke puffs in a 2 by 2 sheet.
    SmokeSheet,
}

impl Sprite {
    pub const ALL: [Sprite; 7] = [
        Self::SoftDot,
        Self::Spark,
        Self::Puff,
        Self::Ring,
        Self::Star,
        Self::InkBlots,
        Self::SmokeSheet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SoftDot => "Soft dot",
            Self::Spark => "Spark streak",
            Self::Puff => "Puff",
            Self::Ring => "Ring",
            Self::Star => "Twinkle star",
            Self::InkBlots => "Ink blots (2 by 2 sheet)",
            Self::SmokeSheet => "Smoke puffs (2 by 2 sheet)",
        }
    }

    /// File name used in a Unity export.
    pub fn file_stem(self) -> &'static str {
        match self {
            Self::SoftDot => "tf_soft_dot",
            Self::Spark => "tf_spark",
            Self::Puff => "tf_puff",
            Self::Ring => "tf_ring",
            Self::Star => "tf_star",
            Self::InkBlots => "tf_ink_blots",
            Self::SmokeSheet => "tf_smoke_sheet",
        }
    }

    /// Columns and rows of pictures in it.
    pub fn grid(self) -> (u32, u32) {
        match self {
            Self::InkBlots | Self::SmokeSheet => (2, 2),
            _ => (1, 1),
        }
    }
}

/// Small 3D shapes for mesh particles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleMesh {
    Cube,
    Pebble,
    Shard,
    Petal,
}

impl ParticleMesh {
    pub const ALL: [ParticleMesh; 4] = [Self::Cube, Self::Pebble, Self::Shard, Self::Petal];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::Pebble => "Pebble",
            Self::Shard => "Crystal shard",
            Self::Petal => "Petal or leaf",
        }
    }

    pub fn file_stem(self) -> &'static str {
        match self {
            Self::Cube => "tf_cube",
            Self::Pebble => "tf_pebble",
            Self::Shard => "tf_shard",
            Self::Petal => "tf_petal",
        }
    }
}

/// How particle colours mix with what is behind them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    /// Covers what is behind, by its opacity (smoke, ink).
    #[default]
    Normal,
    /// Adds light to what is behind (fire, sparks, magic).
    Glow,
}

/// Which way sprites face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Facing {
    /// Always toward the camera.
    #[default]
    Camera,
    /// Lying flat on the ground or water (ripples, ink splats).
    Flat,
    /// Stretched along the way they move (sparks, rain).
    AlongMotion,
}

impl Facing {
    pub const ALL: [Facing; 3] = [Self::Camera, Self::Flat, Self::AlongMotion];

    pub fn label(self) -> &'static str {
        match self {
            Self::Camera => "Face the camera",
            Self::Flat => "Lie flat",
            Self::AlongMotion => "Stretch along motion",
        }
    }
}

/// A ribbon left behind each particle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trail {
    /// How long a point of the ribbon stays, in seconds.
    pub lasts: f32,
    /// Ribbon width as a share of the particle's size (1 = as wide).
    pub width: f32,
    /// Colour from the head (0) to the tail (1). The ribbon keeps its own
    /// colour, so the particle itself can be see-through.
    pub colour: Gradient,
    /// Metres the particle moves before the ribbon gets a new point.
    pub step: f32,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            lasts: 0.4,
            width: 0.6,
            colour: Gradient::fade_out(),
            step: 0.05,
        }
    }
}

/// What happens when particles reach the water.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterHit {
    /// Particles notice the water at all.
    pub notice: bool,
    /// Particles vanish when they reach the water.
    pub vanish: bool,
    /// How much of their speed bounces back up (0..1) if they do not vanish.
    pub bounce: f32,
    /// Ask the water to make a ripple where a particle lands.
    pub ripple: Option<RippleAsk>,
}

impl Default for WaterHit {
    fn default() -> Self {
        Self {
            notice: false,
            vanish: true,
            bounce: 0.3,
            ripple: None,
        }
    }
}

/// A ripple asked of the water system. Strength 0..1, radius in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RippleAsk {
    pub strength: f32,
    pub radius: f32,
}

/// Start another emitter at a particle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubEmitter {
    pub when: SubWhen,
    /// Index of the emitter to start, in `Effect::emitters`.
    pub emitter: usize,
    /// 0..1: chance it happens for each particle.
    pub chance: f32,
    /// 0..1: how much of the parent particle's speed the new particles keep.
    pub keep_speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubWhen {
    /// When a particle is made.
    Birth,
    /// When a particle's life ends.
    Death,
    /// When a particle reaches the water.
    HitWater,
}

impl SubWhen {
    pub const ALL: [SubWhen; 3] = [Self::Birth, Self::Death, Self::HitWater];

    pub fn label(self) -> &'static str {
        match self {
            Self::Birth => "When a particle starts",
            Self::Death => "When a particle ends",
            Self::HitWater => "When a particle hits water",
        }
    }
}

/// Where particles live once made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Space {
    /// They stay where they were made when the effect moves.
    #[default]
    World,
    /// They move along with the effect.
    Follow,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linked() -> Effect {
        let mut fx = Effect::default();
        let mut b = Emitter {
            name: "B".into(),
            ..Default::default()
        };
        b.sub_emitters.push(SubEmitter {
            when: SubWhen::Death,
            emitter: 2,
            chance: 1.0,
            keep_speed: 0.0,
        });
        fx.emitters.push(b);
        fx.emitters.push(Emitter {
            name: "C".into(),
            ..Default::default()
        });
        fx
    }

    #[test]
    fn removing_an_emitter_fixes_links() {
        let mut fx = linked();
        fx.remove_emitter(0);
        assert_eq!(fx.emitters[0].sub_emitters[0].emitter, 1);
        fx.remove_emitter(1);
        assert!(fx.emitters[0].sub_emitters.is_empty());
    }

    #[test]
    fn appending_keeps_links_and_names_unique() {
        let mut fx = linked();
        let other = linked();
        fx.append(&other);
        assert_eq!(fx.emitters.len(), 6);
        assert_eq!(fx.emitters[4].sub_emitters[0].emitter, 5);
        let mut names: Vec<_> = fx.emitters.iter().map(|e| e.name.clone()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 6);
    }

    #[test]
    fn repair_fixes_broken_values() {
        let mut fx = linked();
        fx.duration = -1.0;
        fx.emitters[1].sub_emitters[0].emitter = 9;
        fx.emitters[0].start.lifetime = Range::new(3.0, -1.0);
        fx.emitters[0].max_particles = 0;
        let notes = fx.repair();
        assert_eq!(notes.len(), 2);
        assert_eq!(fx.duration, 1.0);
        assert!(fx.emitters[1].sub_emitters.is_empty());
        assert!(fx.emitters[0].start.lifetime.min > 0.0);
        assert!(fx.emitters[0].start.lifetime.min <= fx.emitters[0].start.lifetime.max);
        assert_eq!(fx.emitters[0].max_particles, 1);
    }

    #[test]
    fn sprite_frames_play_and_wrap() {
        let mut s = SpriteSheet {
            picture: Picture::Builtin(Sprite::SmokeSheet),
            columns: 2,
            rows: 2,
            cycles: 1.0,
            random_start: false,
        };
        assert_eq!(s.frame_at(0.0, 0.9), 0);
        assert_eq!(s.frame_at(0.5, 0.9), 2);
        assert_eq!(s.frame_at(0.99, 0.9), 3);
        s.cycles = 0.0;
        s.random_start = true;
        assert_eq!(s.frame_at(0.7, 0.9), 3);
        assert_eq!(s.frame_at(0.7, 0.1), 0);
    }

    #[test]
    fn shapes_switch_kind_and_keep_size() {
        let cone = Shape::Cone {
            angle: 10.0,
            radius: 0.5,
        };
        for i in 0..Shape::NAMES.len() {
            assert_eq!(cone.with_index(i).index(), i);
        }
        assert_eq!(
            cone.with_index(1),
            Shape::Sphere {
                radius: 0.5,
                surface: false
            }
        );
    }
}
