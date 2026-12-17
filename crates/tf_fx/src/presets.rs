//! Ready-made effects to start from. Each is an ordinary effect, so every
//! value can be changed after picking it.

use crate::curve::{CountRange, Curve, Gradient, Range, hex, with_alpha};
use crate::effect::*;
use crate::sim::{Motion, SKIP_PERIOD};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Sparks,
    Smoke,
    Splash,
    RippleRing,
    MagicTrail,
    PortalSwirl,
    InkSplatter,
    SkippingStone,
}

/// Ink for the painted ink-on-paper look.
const INK: [f32; 4] = hex(0x23262E);
const INK_SOFT: [f32; 4] = hex(0x3A3F4F);

impl Preset {
    pub const ALL: [Preset; 8] = [
        Self::Sparks,
        Self::Smoke,
        Self::Splash,
        Self::RippleRing,
        Self::MagicTrail,
        Self::PortalSwirl,
        Self::InkSplatter,
        Self::SkippingStone,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sparks => "Sparks",
            Self::Smoke => "Smoke",
            Self::Splash => "Splash",
            Self::RippleRing => "Ripple ring",
            Self::MagicTrail => "Magic trail",
            Self::PortalSwirl => "Portal swirl",
            Self::InkSplatter => "Ink splatter",
            Self::SkippingStone => "Skipping stone",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Sparks => "Hot sparks that fly up, fall and bounce once on the ground.",
            Self::Smoke => "Soft grey smoke that rises slowly and drifts with the wind.",
            Self::Splash => "Water drops thrown up that fall back and ripple where they land.",
            Self::RippleRing => "Rings that spread out flat on the water and fade.",
            Self::MagicTrail => {
                "A glowing ribbon with twinkles, for a spell flying through the air."
            }
            Self::PortalSwirl => {
                "A standing ring of light that swirls and pulls sparkles into its middle."
            }
            Self::InkSplatter => {
                "Ink drops that fly out and leave flat blots where they land, for an ink-on-paper look."
            }
            Self::SkippingStone => {
                "A stone's ink trail, with a splash and a ripple each time it skips."
            }
        }
    }

    pub fn effect(self) -> Effect {
        let mut fx = match self {
            Self::Sparks => sparks(),
            Self::Smoke => smoke(),
            Self::Splash => splash(),
            Self::RippleRing => ripple_ring(),
            Self::MagicTrail => magic_trail(),
            Self::PortalSwirl => portal_swirl(),
            Self::InkSplatter => ink_splatter(),
            Self::SkippingStone => skipping_stone(),
        };
        fx.name = self.label().into();
        fx
    }
}

fn sprite(s: Sprite) -> Look {
    Look::Sprite(SpriteSheet::single(s))
}

fn fade_after(hold: f32) -> Gradient {
    Gradient::from_keys(&[
        (0.0, [1.0; 4]),
        (hold, [1.0; 4]),
        (1.0, [1.0, 1.0, 1.0, 0.0]),
    ])
}

fn sparks() -> Effect {
    let e = Emitter {
        name: "Sparks".into(),
        spawn: Spawn {
            rate: 0.0,
            per_metre: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: CountRange::new(30, 45),
                repeat: 1,
                every: 0.5,
            }],
        },
        shape: Shape::Cone {
            angle: 35.0,
            radius: 0.05,
        },
        start: StartValues {
            lifetime: Range::new(0.5, 1.0),
            speed: Range::new(3.0, 6.0),
            size: Range::new(0.03, 0.06),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [hex(0xFFD27A), hex(0xFF9A3C)],
        },
        forces: Forces {
            gravity: 1.0,
            drag: 0.6,
            ..Default::default()
        },
        over_life: OverLife {
            colour: fade_after(0.6),
            size: Curve::linear(1.0, 0.3),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::Spark),
            blend: Blend::Glow,
            facing: Facing::AlongMotion,
            stretch: 0.04,
            material: String::new(),
        },
        water: WaterHit {
            notice: true,
            vanish: false,
            bounce: 0.35,
            ripple: None,
        },
        ..Default::default()
    };
    Effect {
        emitters: vec![e],
        duration: 1.2,
        ..Default::default()
    }
}

fn smoke() -> Effect {
    let e = Emitter {
        name: "Smoke".into(),
        spawn: Spawn {
            rate: 10.0,
            ..Default::default()
        },
        shape: Shape::Cone {
            angle: 15.0,
            radius: 0.3,
        },
        start: StartValues {
            lifetime: Range::new(3.0, 4.0),
            speed: Range::new(0.4, 0.8),
            size: Range::new(0.6, 0.9),
            rotation: Range::new(0.0, 360.0),
            spin: Range::new(-20.0, 20.0),
            colour: [
                with_alpha(hex(0x8A8D92), 0.6),
                with_alpha(hex(0x6E7278), 0.5),
            ],
        },
        forces: Forces {
            gravity: -0.03,
            wind: 0.6,
            drag: 0.3,
            wander: 0.35,
            wander_size: 1.5,
            ..Default::default()
        },
        over_life: OverLife {
            colour: Gradient::fade_in_out(),
            size: Curve::linear(0.5, 1.8),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::SmokeSheet),
            ..Default::default()
        },
        max_particles: 300,
        ..Default::default()
    };
    Effect {
        emitters: vec![e],
        duration: 4.0,
        ..Default::default()
    }
}

fn drops(name: &str, colour: [[f32; 4]; 2], look: Look, little: usize) -> Emitter {
    Emitter {
        name: name.into(),
        spawn: Spawn::burst(CountRange::new(24, 32)),
        shape: Shape::Cone {
            angle: 30.0,
            radius: 0.15,
        },
        start: StartValues {
            lifetime: Range::new(1.0, 1.4),
            speed: Range::new(2.5, 4.5),
            size: Range::new(0.05, 0.1),
            rotation: Range::new(0.0, 360.0),
            spin: Range::fixed(0.0),
            colour,
        },
        forces: Forces {
            gravity: 1.0,
            drag: 0.2,
            ..Default::default()
        },
        over_life: OverLife {
            colour: Gradient::solid([1.0; 4]),
            ..Default::default()
        },
        look: LookSettings {
            kind: look,
            facing: Facing::AlongMotion,
            stretch: 0.03,
            ..Default::default()
        },
        water: WaterHit {
            notice: true,
            vanish: true,
            bounce: 0.0,
            ripple: Some(RippleAsk {
                strength: 0.3,
                radius: 0.25,
            }),
        },
        sub_emitters: vec![SubEmitter {
            when: SubWhen::HitWater,
            emitter: little,
            chance: 0.6,
            keep_speed: 0.0,
        }],
        ..Default::default()
    }
}

fn ring(name: &str, colour: [f32; 4], grow: f32, life: f32) -> Emitter {
    Emitter {
        name: name.into(),
        spawn: Spawn::burst(CountRange::fixed(1)),
        shape: Shape::Point,
        start: StartValues {
            lifetime: Range::fixed(life),
            speed: Range::fixed(0.0),
            size: Range::fixed(0.4),
            rotation: Range::new(0.0, 360.0),
            spin: Range::fixed(0.0),
            colour: [colour, colour],
        },
        over_life: OverLife {
            colour: Gradient::fade_out(),
            size: Curve::linear(1.0, grow),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::Ring),
            facing: Facing::Flat,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn splash() -> Effect {
    let water = [
        with_alpha(hex(0xDDEFFF), 0.9),
        with_alpha(hex(0xB8D8F0), 0.8),
    ];
    let mut little = Emitter {
        name: "Little splashes".into(),
        when: Start::FromOtherEmitter,
        spawn: Spawn::burst(CountRange::new(2, 4)),
        shape: Shape::Hemisphere { radius: 0.02 },
        start: StartValues {
            lifetime: Range::new(0.25, 0.4),
            speed: Range::new(0.5, 1.0),
            size: Range::new(0.02, 0.04),
            colour: water,
            ..Default::default()
        },
        forces: Forces {
            gravity: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    little.look.kind = sprite(Sprite::SoftDot);
    Effect {
        emitters: vec![
            drops("Drops", water, sprite(Sprite::SoftDot), 1),
            little,
            ring("Ring", with_alpha(hex(0xE8F4FF), 0.8), 6.0, 1.2),
        ],
        duration: 1.6,
        ..Default::default()
    }
}

fn ripple_ring() -> Effect {
    let mut e = ring("Rings", with_alpha(hex(0xE8F4FF), 0.8), 6.0, 1.6);
    e.spawn.bursts[0].repeat = 3;
    e.spawn.bursts[0].every = 0.45;
    Effect {
        emitters: vec![e],
        duration: 2.4,
        ..Default::default()
    }
}

fn magic_trail() -> Effect {
    let ribbon = Emitter {
        name: "Ribbon".into(),
        spawn: Spawn {
            rate: 0.0,
            per_metre: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: CountRange::fixed(1),
                repeat: 0,
                every: 3.0,
            }],
        },
        shape: Shape::Point,
        start: StartValues {
            lifetime: Range::fixed(3.0),
            speed: Range::fixed(0.0),
            size: Range::fixed(0.18),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [hex(0xE6D8FF), hex(0xE6D8FF)],
        },
        over_life: OverLife {
            colour: Gradient::solid([1.0; 4]),
            ..Default::default()
        },
        look: LookSettings {
            kind: sprite(Sprite::SoftDot),
            blend: Blend::Glow,
            ..Default::default()
        },
        trail: Some(Trail {
            lasts: 0.6,
            width: 1.0,
            colour: Gradient::from_keys(&[
                (0.0, hex(0xD9C6FF)),
                (0.5, with_alpha(hex(0x8F7CFF), 0.6)),
                (1.0, with_alpha(hex(0x6FA8DC), 0.0)),
            ]),
            step: 0.04,
        }),
        space: Space::Follow,
        max_particles: 1,
        ..Default::default()
    };
    let twinkles = Emitter {
        name: "Twinkles".into(),
        spawn: Spawn {
            rate: 6.0,
            per_metre: 12.0,
            bursts: Vec::new(),
        },
        shape: Shape::Sphere {
            radius: 0.08,
            surface: false,
        },
        start: StartValues {
            lifetime: Range::new(0.6, 1.0),
            speed: Range::new(0.1, 0.4),
            size: Range::new(0.05, 0.1),
            rotation: Range::new(0.0, 360.0),
            spin: Range::new(-90.0, 90.0),
            colour: [hex(0xB98CFF), hex(0x7FD1FF)],
        },
        forces: Forces {
            gravity: -0.05,
            wander: 0.6,
            wander_size: 0.5,
            ..Default::default()
        },
        over_life: OverLife {
            colour: fade_after(0.5),
            size: Curve::linear(1.0, 0.0),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::Star),
            blend: Blend::Glow,
            ..Default::default()
        },
        ..Default::default()
    };
    Effect {
        emitters: vec![ribbon, twinkles],
        duration: 3.0,
        preview: PreviewHints {
            motion: Motion::Circle,
            height: 0.0,
            paper: false,
        },
        ..Default::default()
    }
}

fn portal_swirl() -> Effect {
    let swirl = Emitter {
        name: "Swirl".into(),
        spawn: Spawn {
            rate: 70.0,
            ..Default::default()
        },
        shape: Shape::Ring {
            radius: 1.2,
            edge: true,
        },
        start: StartValues {
            lifetime: Range::new(1.5, 2.5),
            speed: Range::new(0.0, 0.2),
            size: Range::new(0.06, 0.12),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [hex(0x6FE3FF), hex(0xB07CFF)],
        },
        forces: Forces {
            swirl: 120.0,
            drag: 1.0,
            attract: Some(Attract {
                point: Vec3::ZERO,
                strength: 1.5,
                reach: 0.0,
                vanish_at_point: true,
            }),
            ..Default::default()
        },
        over_life: OverLife {
            colour: Gradient::fade_in_out(),
            size: crate::curve::CurveShape::GrowThenShrink.curve(),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::SoftDot),
            blend: Blend::Glow,
            ..Default::default()
        },
        space: Space::Follow,
        ..Default::default()
    };
    let rim = Emitter {
        name: "Rim".into(),
        spawn: Spawn {
            rate: 40.0,
            ..Default::default()
        },
        shape: Shape::Ring {
            radius: 1.25,
            edge: true,
        },
        start: StartValues {
            lifetime: Range::new(0.6, 1.0),
            speed: Range::fixed(0.0),
            size: Range::new(0.08, 0.14),
            rotation: Range::new(0.0, 360.0),
            spin: Range::new(-120.0, 120.0),
            colour: [hex(0xCFF6FF), hex(0xD9C6FF)],
        },
        forces: Forces {
            swirl: 200.0,
            ..Default::default()
        },
        over_life: OverLife {
            colour: Gradient::fade_in_out(),
            size: Curve::constant(1.0),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::Star),
            blend: Blend::Glow,
            ..Default::default()
        },
        space: Space::Follow,
        ..Default::default()
    };
    let core = Emitter {
        name: "Core glow".into(),
        spawn: Spawn {
            rate: 0.0,
            per_metre: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: CountRange::fixed(1),
                repeat: 0,
                every: 0.5,
            }],
        },
        shape: Shape::Point,
        start: StartValues {
            lifetime: Range::fixed(1.0),
            speed: Range::fixed(0.0),
            size: Range::fixed(2.2),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [with_alpha(hex(0x5A3D9A), 0.35); 2],
        },
        over_life: OverLife {
            colour: Gradient::fade_in_out(),
            size: Curve::from_keys(&[(0.0, 0.9), (0.5, 1.0), (1.0, 0.9)]),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: sprite(Sprite::SoftDot),
            blend: Blend::Glow,
            ..Default::default()
        },
        space: Space::Follow,
        ..Default::default()
    };
    Effect {
        emitters: vec![swirl, rim, core],
        duration: 4.0,
        turn: Vec3::new(90.0, 0.0, 0.0),
        preview: PreviewHints {
            motion: Motion::Still,
            height: 1.4,
            paper: false,
        },
        ..Default::default()
    }
}

fn blots() -> Look {
    Look::Sprite(SpriteSheet::single(Sprite::InkBlots))
}

fn splats() -> Emitter {
    Emitter {
        name: "Splats".into(),
        when: Start::FromOtherEmitter,
        spawn: Spawn::burst(CountRange::fixed(1)),
        shape: Shape::Point,
        start: StartValues {
            lifetime: Range::new(2.0, 2.5),
            speed: Range::fixed(0.0),
            size: Range::new(0.2, 0.45),
            rotation: Range::new(0.0, 360.0),
            spin: Range::fixed(0.0),
            colour: [with_alpha(INK, 0.95), with_alpha(INK_SOFT, 0.9)],
        },
        over_life: OverLife {
            colour: fade_after(0.75),
            size: Curve::from_keys(&[(0.0, 0.4), (0.08, 1.0), (1.0, 1.05)]),
            spin: Curve::constant(1.0),
        },
        look: LookSettings {
            kind: blots(),
            facing: Facing::Flat,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn ink_splatter() -> Effect {
    let mut drops = drops("Ink drops", [INK, INK_SOFT], blots(), 1);
    drops.look.facing = Facing::Camera;
    drops.start.size = Range::new(0.08, 0.18);
    drops.start.speed = Range::new(1.5, 3.5);
    drops.spawn = Spawn::burst(CountRange::new(14, 20));
    drops.shape = Shape::Hemisphere { radius: 0.1 };
    drops.water.ripple = None;
    drops.sub_emitters[0].chance = 1.0;
    let spray = Emitter {
        name: "Fine spray".into(),
        spawn: Spawn::burst(CountRange::new(24, 32)),
        shape: Shape::Cone {
            angle: 45.0,
            radius: 0.05,
        },
        start: StartValues {
            lifetime: Range::new(0.4, 0.7),
            speed: Range::new(2.0, 5.0),
            size: Range::new(0.02, 0.04),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [INK, INK_SOFT],
        },
        forces: Forces {
            gravity: 1.0,
            drag: 0.5,
            ..Default::default()
        },
        over_life: OverLife {
            colour: fade_after(0.7),
            ..Default::default()
        },
        look: LookSettings {
            kind: sprite(Sprite::SoftDot),
            facing: Facing::AlongMotion,
            stretch: 0.03,
            ..Default::default()
        },
        ..Default::default()
    };
    Effect {
        emitters: vec![drops, splats(), spray],
        duration: 2.5,
        preview: PreviewHints {
            motion: Motion::Still,
            height: 0.0,
            paper: true,
        },
        ..Default::default()
    }
}

fn skipping_stone() -> Effect {
    let trail = Emitter {
        name: "Ink trail".into(),
        spawn: Spawn {
            rate: 0.0,
            per_metre: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: CountRange::fixed(1),
                repeat: 1,
                every: 1.0,
            }],
        },
        shape: Shape::Point,
        start: StartValues {
            lifetime: Range::fixed(SKIP_PERIOD),
            speed: Range::fixed(0.0),
            size: Range::fixed(0.1),
            rotation: Range::fixed(0.0),
            spin: Range::fixed(0.0),
            colour: [with_alpha(INK, 0.0); 2],
        },
        trail: Some(Trail {
            lasts: 0.35,
            width: 0.8,
            colour: Gradient::from_keys(&[
                (0.0, with_alpha(INK, 0.9)),
                (1.0, with_alpha(INK_SOFT, 0.0)),
            ]),
            step: 0.05,
        }),
        over_life: OverLife {
            colour: Gradient::solid([1.0; 4]),
            ..Default::default()
        },
        space: Space::Follow,
        max_particles: 1,
        ..Default::default()
    };
    let mut drops = drops("Skip splash", [INK, INK_SOFT], blots(), 2);
    drops.when = Start::TouchWater;
    drops.spawn = Spawn::burst(CountRange::new(8, 12));
    drops.start.speed = Range::new(1.2, 2.5);
    drops.start.lifetime = Range::new(0.5, 0.8);
    drops.look.facing = Facing::Camera;
    drops.water.ripple = Some(RippleAsk {
        strength: 0.2,
        radius: 0.15,
    });
    let mut splat = splats();
    splat.start.size = Range::new(0.08, 0.16);
    splat.start.lifetime = Range::new(0.8, 1.2);
    let mut ring = ring("Skip ripple", with_alpha(INK, 0.7), 5.0, 1.2);
    ring.when = Start::TouchWater;
    Effect {
        emitters: vec![trail, drops, splat, ring],
        duration: SKIP_PERIOD,
        preview: PreviewHints {
            motion: Motion::Skip,
            height: 0.0,
            paper: true,
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Env, Sim};

    #[test]
    fn every_preset_is_valid_and_makes_particles() {
        for p in Preset::ALL {
            let mut fx = p.effect();
            let before = fx.clone();
            assert!(fx.repair().is_empty(), "{} needed repair", p.label());
            assert_eq!(fx, before, "{} changed on repair", p.label());
            let env = Env {
                motion: fx.preview.motion,
                height: fx.preview.height,
                ..Env::calm()
            };
            let mut sim = Sim::new(&fx, &env);
            let mut most = 0;
            for _ in 0..120 {
                sim.step(&fx, &env);
                most = most.max(sim.particles.len());
            }
            assert!(most > 0, "{} made nothing", p.label());
            assert_eq!(fx.name, p.label());
            assert!(!p.help().is_empty());
        }
    }

    #[test]
    fn splash_ripples_where_drops_land() {
        let fx = Preset::Splash.effect();
        let env = Env::calm();
        let mut sim = Sim::new(&fx, &env);
        sim.run_to(&fx, &env, 1.5);
        let ripples = sim
            .take_events()
            .into_iter()
            .filter(|e| matches!(e, crate::FxEvent::Ripple { .. }))
            .count();
        assert!(ripples > 5, "{ripples}");
    }
}
