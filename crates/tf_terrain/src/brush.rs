use crate::Heightmap;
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
}

impl BrushMode {
    pub const ALL: [BrushMode; 4] = [Self::Raise, Self::Lower, Self::Smooth, Self::Flatten];

    /// Short plain-words name for buttons.
    pub fn label(self) -> &'static str {
        match self {
            Self::Raise => "Raise",
            Self::Lower => "Lower",
            Self::Smooth => "Smooth",
            Self::Flatten => "Flatten",
        }
    }

    /// One sentence saying what the left mouse button will do.
    pub fn help(self) -> &'static str {
        match self {
            Self::Raise => "Builds the ground up under the circle.",
            Self::Lower => "Digs the ground down under the circle.",
            Self::Smooth => "Evens out bumps under the circle.",
            Self::Flatten => "Levels the ground to the height where you first clicked.",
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
    /// Smooth/Flatten: how fast it gets there, 0..=1 is gentle, up to 10 is fast.
    pub strength: f32,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: BrushMode::Raise,
            falloff: Falloff::Smooth,
            radius: 12.0,
            strength: 10.0,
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
        let x0 = ((center.x - self.radius) / s).floor().max(0.0) as usize;
        let z0 = ((center.y - self.radius) / s).floor().max(0.0) as usize;
        let x1 = (((center.x + self.radius) / s).ceil() as isize).min(hm.width() as isize - 1);
        let z1 = (((center.y + self.radius) / s).ceil() as isize).min(hm.depth() as isize - 1);
        if x1 < 0 || z1 < 0 || x0 as isize > x1 || z0 as isize > z1 {
            return false;
        }
        let (x1, z1) = (x1 as usize, z1 as usize);

        // Smooth reads neighbours, so read from a copy of the original.
        let before = (self.mode == BrushMode::Smooth).then(|| hm.clone());
        let mut changed = false;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f32, z as f32) * s;
                let w = self.falloff.weight(p.distance(center) / self.radius);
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
                };
                if new_h != h {
                    hm.set(x, z, new_h);
                    changed = true;
                }
            }
        }
        changed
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
        };
        brush.apply(&mut hm, Vec2::new(10.0, 10.0), 1.0, 4.0);
        assert_eq!(hm.get(10, 10), 4.0);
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
}
