use crate::{Ground, Instance, Placements, SizeSettings, weighted_pick};
use tf_core::Rng;
use tf_core::glam::Vec2;

/// Settings for painting objects onto the ground.
///
/// A stroke is a trail of dabs. Each dab fills its circle up to the
/// density, keeping objects at least `spacing` apart, so going over the same
/// place again does not pile objects up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterBrush {
    /// Circle radius, in metres.
    pub radius: f32,
    /// How many objects to aim for in every 100 square metres (a 10 x 10 m patch).
    pub density: f32,
    /// Closest two objects may stand, in metres, centre to centre.
    pub spacing: f32,
    pub size: SizeSettings,
    /// Turn each object to a random direction.
    pub random_turn: bool,
    /// 0 = objects stand straight up, 1 = they lean square to the slope.
    pub follow_slope: f32,
    /// Steepest ground to place on, in degrees. 90 places everywhere.
    pub max_slope: f32,
    /// How far to push each object into the ground, in metres.
    pub sink: f32,
}

impl Default for ScatterBrush {
    fn default() -> Self {
        Self {
            radius: 10.0,
            density: 4.0,
            spacing: 2.5,
            size: SizeSettings::default(),
            random_turn: true,
            follow_slope: 0.0,
            max_slope: 40.0,
            sink: 0.0,
        }
    }
}

impl ScatterBrush {
    /// How many objects a full circle holds at this density.
    pub fn target_count(&self) -> f32 {
        let area = std::f32::consts::PI * self.radius * self.radius;
        self.density.max(0.0) * area / 100.0
    }

    /// While dragging, start a new dab once the brush has moved this far
    /// from the last one (half the radius).
    pub fn dab_step(&self) -> f32 {
        self.radius * 0.5
    }

    /// Plan one dab centred on `center` (x, z): the objects a click there
    /// would add. Nothing is changed. The same inputs and `seed` always give
    /// the same plan, which is what makes the preview honest.
    ///
    /// `choices` are (object, weight) pairs; see [`weighted_pick`]. Only
    /// objects in `choices` count toward the density and the spacing, so you
    /// can paint grass between trees that are already there.
    pub fn plan(
        &self,
        ground: &impl Ground,
        center: Vec2,
        existing: &Placements,
        choices: &[(u32, f32)],
        seed: u64,
    ) -> Vec<Instance> {
        let objects: Vec<u32> = choices
            .iter()
            .filter(|(_, w)| *w > 0.0)
            .map(|(o, _)| *o)
            .collect();
        if objects.is_empty() || self.radius <= 0.0 || self.density <= 0.0 {
            return Vec::new();
        }
        let mut rng = Rng::new(seed);
        let spacing = self.spacing.max(0.0);
        let mut taken = existing.nearby(center, self.radius + spacing, Some(&objects));
        let already = taken
            .iter()
            .filter(|p| p.distance_squared(center) <= self.radius * self.radius)
            .count() as f32;
        // Round the fraction up or down at random so low densities still place something.
        let want = (self.target_count() - already + rng.next_f32())
            .floor()
            .max(0.0) as usize;

        let min_up = self.max_slope.clamp(0.0, 90.0).to_radians().cos();
        let mut out = Vec::with_capacity(want);
        let attempts = want * 30 + 30;
        for _ in 0..attempts {
            if out.len() >= want {
                break;
            }
            // Even spread over the circle's area.
            let r = self.radius * rng.next_f32().sqrt();
            let a = rng.next_f32() * std::f32::consts::TAU;
            let p = center + Vec2::new(a.cos(), a.sin()) * r;
            // Draw the rest of this candidate's numbers now, so rejecting it
            // does not shift the numbers of the next candidate.
            let pick_roll = rng.next_u64();
            let size_roll = rng.next_u64();
            let turn = rng.next_f32() * std::f32::consts::TAU;

            if !ground.contains(p.x, p.y) {
                continue;
            }
            if spacing > 0.0
                && taken
                    .iter()
                    .any(|q| q.distance_squared(p) < spacing * spacing)
            {
                continue;
            }
            if ground.normal_at(p.x, p.y).y < min_up - 1e-6 {
                continue;
            }
            let Some(object) = weighted_pick(choices, &mut Rng::new(pick_roll)) else {
                continue;
            };
            taken.push(p);
            out.push(Instance {
                id: 0,
                object,
                x: p.x,
                z: p.y,
                sink: self.sink,
                yaw: if self.random_turn { turn } else { 0.0 },
                follow_slope: self.follow_slope.clamp(0.0, 1.0),
                scale: self.size.sample(&mut Rng::new(size_roll)),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlatGround, SizeMode};
    use tf_terrain::Heightmap;

    const GROUND: FlatGround = FlatGround {
        height: 0.0,
        size: 200.0,
    };
    const MIDDLE: Vec2 = Vec2::new(100.0, 100.0);

    #[test]
    fn same_seed_same_plan_and_new_seed_new_plan() {
        let brush = ScatterBrush::default();
        let none = Placements::default();
        let a = brush.plan(&GROUND, MIDDLE, &none, &[(0, 1.0)], 42);
        let b = brush.plan(&GROUND, MIDDLE, &none, &[(0, 1.0)], 42);
        let c = brush.plan(&GROUND, MIDDLE, &none, &[(0, 1.0)], 43);
        assert!(!a.is_empty());
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn fills_to_density_inside_the_circle_with_spacing() {
        let brush = ScatterBrush {
            radius: 10.0,
            density: 5.0,
            spacing: 1.5,
            ..Default::default()
        };
        let plan = brush.plan(&GROUND, MIDDLE, &Placements::default(), &[(0, 1.0)], 1);
        // 5 per 100 m² over 314 m² is 15.7.
        assert!((15..=16).contains(&plan.len()), "{}", plan.len());
        for (i, a) in plan.iter().enumerate() {
            assert!(a.position_2d().distance(MIDDLE) <= 10.0 + 1e-4);
            for b in &plan[i + 1..] {
                assert!(a.position_2d().distance(b.position_2d()) >= 1.5);
            }
        }
    }

    #[test]
    fn painting_the_same_spot_again_adds_almost_nothing() {
        let brush = ScatterBrush::default();
        let mut placed = Placements::default();
        placed.extend(brush.plan(&GROUND, MIDDLE, &placed, &[(0, 1.0)], 1));
        let first = placed.len();
        let again = brush.plan(&GROUND, MIDDLE, &placed, &[(0, 1.0)], 2);
        assert!(again.len() <= 1, "first {first}, again {}", again.len());
    }

    #[test]
    fn other_objects_do_not_block_this_brush() {
        let brush = ScatterBrush::default();
        let mut placed = Placements::default();
        placed.extend(brush.plan(&GROUND, MIDDLE, &placed, &[(7, 1.0)], 1));
        let grass = brush.plan(&GROUND, MIDDLE, &placed, &[(8, 1.0)], 2);
        assert!(grass.len() >= 10, "{}", grass.len());
    }

    #[test]
    fn nothing_outside_the_ground() {
        let brush = ScatterBrush::default();
        let plan = brush.plan(&GROUND, Vec2::ZERO, &Placements::default(), &[(0, 1.0)], 3);
        assert!(!plan.is_empty());
        assert!(plan.iter().all(|i| i.x >= 0.0 && i.z >= 0.0));
    }

    #[test]
    fn steep_ground_is_skipped() {
        // A 45 degree slope everywhere.
        let mut hm = Heightmap::flat(101, 101, 1.0);
        for z in 0..101 {
            for x in 0..101 {
                hm.set(x, z, x as f32);
            }
        }
        let center = Vec2::new(50.0, 50.0);
        let steep_ok = ScatterBrush {
            max_slope: 50.0,
            ..Default::default()
        };
        let too_steep = ScatterBrush {
            max_slope: 30.0,
            ..Default::default()
        };
        let none = Placements::default();
        assert!(!steep_ok.plan(&hm, center, &none, &[(0, 1.0)], 1).is_empty());
        assert!(
            too_steep
                .plan(&hm, center, &none, &[(0, 1.0)], 1)
                .is_empty()
        );
    }

    #[test]
    fn sizes_and_choices_come_through() {
        let brush = ScatterBrush {
            density: 30.0,
            spacing: 0.5,
            size: SizeSettings {
                mode: SizeMode::Random,
                smallest: 0.5,
                largest: 2.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let plan = brush.plan(
            &GROUND,
            MIDDLE,
            &Placements::default(),
            &[(1, 1.0), (2, 1.0)],
            4,
        );
        assert!(plan.iter().all(|i| (0.5..=2.0).contains(&i.scale)));
        assert!(plan.iter().any(|i| i.object == 1) && plan.iter().any(|i| i.object == 2));
        assert!(plan.iter().any(|i| i.scale < 1.0) && plan.iter().any(|i| i.scale > 1.5));
    }

    #[test]
    fn nothing_to_place_plans_nothing() {
        let brush = ScatterBrush::default();
        assert!(
            brush
                .plan(&GROUND, MIDDLE, &Placements::default(), &[], 1)
                .is_empty()
        );
    }
}
