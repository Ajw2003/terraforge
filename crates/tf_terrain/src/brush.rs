use crate::Heightmap;
use crate::erosion::{self, ErosionSettings};
use tf_core::glam::Vec2;

/// What a sculpt brush does to the ground under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BrushMode {
    #[default]
    Raise,
    Lower,
    /// Evens out bumps by blending each point toward its neighbours.
    Smooth,
    /// Pulls the ground toward the height where the stroke started.
    Flatten,
    /// A straight slope between two clicked points. Not painted by
    /// dragging: the editor builds it with [`crate::Ramp`], so
    /// [`Brush::apply`] leaves the ground alone in this mode.
    Ramp,
    /// Wears the ground down like rain and loose soil do: steep spots
    /// crumble and water cuts small channels. See [`crate::erosion`].
    Erode,
}

impl BrushMode {
    pub const ALL: [BrushMode; 6] = [
        Self::Raise,
        Self::Lower,
        Self::Smooth,
        Self::Flatten,
        Self::Ramp,
        Self::Erode,
    ];

    /// Short plain-words name for buttons.
    pub fn label(self) -> &'static str {
        match self {
            Self::Raise => "Raise",
            Self::Lower => "Lower",
            Self::Smooth => "Smooth",
            Self::Flatten => "Flatten",
            Self::Ramp => "Ramp",
            Self::Erode => "Erode",
        }
    }

    /// One sentence saying what the left mouse button will do.
    pub fn help(self) -> &'static str {
        match self {
            Self::Raise => "Builds the ground up under the circle.",
            Self::Lower => "Digs the ground down under the circle.",
            Self::Smooth => "Evens out bumps under the circle.",
            Self::Flatten => "Levels the ground to the height where you first clicked.",
            Self::Ramp => {
                "Click where a slope starts, then where it ends, to build an even slope between them."
            }
            Self::Erode => {
                "Wears the ground down like rain does: steep spots crumble and water cuts small channels."
            }
        }
    }

    /// Name for the History list, in the past tense.
    pub fn history_label(self) -> &'static str {
        match self {
            Self::Raise => "Raised ground",
            Self::Lower => "Lowered ground",
            Self::Smooth => "Smoothed ground",
            Self::Flatten => "Flattened ground",
            Self::Ramp => "Built a ramp",
            Self::Erode => "Eroded ground",
        }
    }

    /// Unit for the Strength setting, shown next to the slider.
    pub fn strength_unit(self) -> &'static str {
        match self {
            Self::Raise | Self::Lower => "m/s",
            _ => "per second",
        }
    }
}

/// How the brush's effect fades from its centre to its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Falloff {
    /// Soft edge: full strength in the middle, easing to nothing.
    #[default]
    Smooth,
    /// Straight fade from middle to edge.
    Linear,
    /// Same strength all the way to the edge.
    Hard,
}

impl Falloff {
    pub const ALL: [Falloff; 3] = [Self::Smooth, Self::Linear, Self::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Soft",
            Self::Linear => "Linear",
            Self::Hard => "Hard",
        }
    }

    /// Weight at `d`, where 0 is the centre and 1 is the edge.
    pub fn weight(self, d: f32) -> f32 {
        if d >= 1.0 {
            return 0.0;
        }
        match self {
            Self::Smooth => {
                let t = 1.0 - d;
                t * t * (3.0 - 2.0 * t)
            }
            Self::Linear => 1.0 - d,
            Self::Hard => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub mode: BrushMode,
    pub falloff: Falloff,
    /// World units.
    pub radius: f32,
    /// Raise/Lower: world units per second at the centre.
    /// Smooth/Flatten/Erode: how fast it works, 0..=1 is gentle, up to 10 is fast.
    pub strength: f32,
    /// Settings for the Erode brush (also used by "Erode whole terrain").
    pub erosion: ErosionSettings,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: BrushMode::Raise,
            falloff: Falloff::Smooth,
            radius: 12.0,
            strength: 10.0,
            erosion: ErosionSettings::default(),
        }
    }
}

impl Brush {
    /// Apply one frame of the brush centred on world `center` (x, z).
    /// `flatten_to` is used only by Flatten. Returns true if any height changed.
    pub fn apply(&self, hm: &mut Heightmap, center: Vec2, dt: f32, flatten_to: f32) -> bool {
        if self.radius <= 0.0 || dt <= 0.0 {
            return false;
        }
        let s = hm.spacing();
        let Some((x0, z0, x1, z1)) = hm.points_in_circle(center, self.radius) else {
            return false;
        };
        let weight = |x: usize, z: usize| {
            let p = Vec2::new(x as f32, z as f32) * s;
            self.falloff.weight(p.distance(center) / self.radius)
        };
        match self.mode {
            BrushMode::Ramp => return false,
            BrushMode::Erode => return self.erode(hm, center, dt),
            _ => {}
        }

        // Smooth reads neighbours, so read from a copy of the original.
        let before = (self.mode == BrushMode::Smooth).then(|| hm.clone());
        let mut changed = false;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let w = weight(x, z);
                if w <= 0.0 {
                    continue;
                }
                let h = hm.get(x, z);
                let blend = (self.strength * w * dt).min(1.0);
                let new_h = match self.mode {
                    BrushMode::Raise => h + self.strength * w * dt,
                    BrushMode::Lower => h - self.strength * w * dt,
                    BrushMode::Flatten => h + (flatten_to - h) * blend,
                    BrushMode::Smooth => {
                        let src = before.as_ref().unwrap();
                        h + (neighbour_average(src, x, z) - h) * blend
                    }
                    BrushMode::Ramp | BrushMode::Erode => unreachable!("handled above"),
                };
                if new_h != h {
                    hm.set(x, z, new_h);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Grid points one frame of this brush at world `center` may change:
    /// the circle, and for Erode also how far its drops dig and soil slides.
    /// `None` when the brush has no size or the area misses the grid.
    pub fn changed_area(
        &self,
        hm: &Heightmap,
        center: Vec2,
    ) -> Option<(usize, usize, usize, usize)> {
        if self.radius <= 0.0 {
            return None;
        }
        let reach = match self.mode {
            BrushMode::Erode => {
                // A drop digs up to `k` cells around its rounded position,
                // and crumbling moves soil one point past its area.
                let k = (self.erosion.clamped().channel_width / hm.spacing() * 0.5)
                    .max(0.5)
                    .ceil();
                (k + 2.0) * hm.spacing()
            }
            _ => 0.0,
        };
        hm.points_in_circle(center, self.radius + reach)
    }

    /// One frame of the Erode brush: crumble steep spots, then run a few
    /// rain drops that start inside the circle.
    fn erode(&self, hm: &mut Heightmap, center: Vec2, dt: f32) -> bool {
        let weight = |p: Vec2| self.falloff.weight(p.distance(center) / self.radius);
        let rate = (self.strength * 0.1 * dt).min(1.0);
        erosion::erode_in_circle(hm, center, self.radius, rate, &self.erosion, weight)
    }
}

fn neighbour_average(hm: &Heightmap, x: usize, z: usize) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for dz in -1i32..=1 {
        for dx in -1i32..=1 {
            let nx = x as i32 + dx;
            let nz = z as i32 + dz;
            if nx >= 0 && nz >= 0 && (nx as usize) < hm.width() && (nz as usize) < hm.depth() {
                sum += hm.get(nx as usize, nz as usize);
                n += 1.0;
            }
        }
    }
    sum / n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Heightmap {
        Heightmap::flat(21, 21, 1.0)
    }

    #[test]
    fn falloff_is_full_at_centre_and_zero_at_edge() {
        for f in Falloff::ALL {
            assert_eq!(f.weight(0.0), 1.0, "{f:?}");
            assert_eq!(f.weight(1.0), 0.0, "{f:?}");
        }
        assert!(Falloff::Smooth.weight(0.5) > 0.0 && Falloff::Smooth.weight(0.5) < 1.0);
    }

    #[test]
    fn raise_lifts_centre_most_and_leaves_outside_alone() {
        let mut hm = grid();
        let brush = Brush {
            radius: 5.0,
            strength: 2.0,
            ..Default::default()
        };
        assert!(brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 0.0));
        assert_eq!(hm.get(10, 10), 2.0);
        assert!(hm.get(12, 10) > 0.0 && hm.get(12, 10) < 2.0);
        assert_eq!(hm.get(16, 10), 0.0);
        assert_eq!(hm.get(0, 0), 0.0);
    }

    #[test]
    fn lower_digs_down() {
        let mut hm = grid();
        let brush = Brush {
            mode: BrushMode::Lower,
            radius: 3.0,
            strength: 1.0,
            ..Default::default()
        };
        brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 0.0);
        assert_eq!(hm.get(10, 10), -1.0);
    }

    #[test]
    fn smooth_shrinks_a_spike() {
        let mut hm = grid();
        hm.set(10, 10, 9.0);
        let brush = Brush {
            mode: BrushMode::Smooth,
            radius: 3.0,
            strength: 1.0,
            ..Default::default()
        };
        brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 0.0);
        assert!(hm.get(10, 10) < 9.0);
        assert!(hm.get(11, 10) > 0.0, "neighbours should rise a little");
    }

    #[test]
    fn flatten_moves_toward_target() {
        let mut hm = grid();
        let brush = Brush {
            mode: BrushMode::Flatten,
            radius: 3.0,
            strength: 1.0,
            falloff: Falloff::Hard,
            ..Default::default()
        };
        brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 4.0);
        assert_eq!(hm.get(10, 10), 4.0);
    }

    #[test]
    fn ramp_mode_does_not_paint() {
        let mut hm = grid();
        let brush = Brush {
            mode: BrushMode::Ramp,
            ..Default::default()
        };
        assert!(!brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 0.0));
        assert_eq!(hm, grid());
    }

    #[test]
    fn erode_softens_a_spike_and_stays_inside() {
        let mut hm = Heightmap::flat(41, 41, 1.0);
        for z in 18..=22 {
            for x in 18..=22 {
                hm.set(x, z, 12.0);
            }
        }
        let brush = Brush {
            mode: BrushMode::Erode,
            radius: 8.0,
            strength: 10.0,
            falloff: Falloff::Smooth,
            ..Default::default()
        };
        for _ in 0..30 {
            brush.apply(&mut hm, Vec2::new(20.0, 20.0), 0.1, 0.0);
        }
        assert!(hm.get(20, 18) < 12.0, "the edge of the block wears down");
        let foot: f32 = (14..=16).map(|z| hm.get(20, z)).sum();
        assert!(foot > 0.0, "soil lands around the foot");
        assert_eq!(hm.get(0, 0), 0.0);
        assert_eq!(hm.get(40, 40), 0.0);
        assert!(hm.heights().iter().all(|h| h.is_finite()));
    }

    #[test]
    fn every_mode_has_words() {
        for m in BrushMode::ALL {
            assert!(!m.label().is_empty() && m.help().ends_with('.'));
            assert!(!m.history_label().is_empty());
        }
    }

    #[test]
    fn brush_off_the_grid_is_safe() {
        let mut hm = grid();
        let brush = Brush::default();
        assert!(!brush.apply(&mut hm, Vec2::new(-500.0, -500.0), 1.0, 0.0));
        assert!(!brush.apply(&mut hm, Vec2::new(500.0, 500.0), 1.0, 0.0));
    }

    #[test]
    fn brush_at_corner_touches_only_inside() {
        let mut hm = grid();
        let brush = Brush {
            radius: 4.0,
            strength: 1.0,
            ..Default::default()
        };
        assert!(brush.apply(&mut hm, Vec2::ZERO, 1.0, 0.0));
        assert_eq!(hm.get(0, 0), 1.0);
    }

    #[test]
    fn changed_area_holds_every_change() {
        for spacing in [1.0, 0.5] {
            for mode in BrushMode::ALL {
                if mode == BrushMode::Ramp {
                    continue;
                }
                let mut hm = Heightmap::flat(129, 129, spacing);
                crate::add_hills(&mut hm, 3, 20.0);
                let brush = Brush {
                    mode,
                    radius: 6.0 * spacing,
                    strength: 8.0,
                    erosion: ErosionSettings {
                        channel_width: 20.0 * spacing,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                for i in 0..20 {
                    let c = Vec2::new(64.0 + (i % 5) as f32, 64.0 - (i % 3) as f32) * spacing;
                    let before = hm.clone();
                    let (x0, z0, x1, z1) = brush.changed_area(&hm, c).unwrap();
                    brush.apply(&mut hm, c, 0.1, 3.0);
                    for z in 0..hm.depth() {
                        for x in 0..hm.width() {
                            if hm.get(x, z) != before.get(x, z) {
                                assert!(
                                    (x0..=x1).contains(&x) && (z0..=z1).contains(&z),
                                    "{mode:?} at spacing {spacing} changed ({x}, {z}) outside {:?}",
                                    (x0, z0, x1, z1)
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
