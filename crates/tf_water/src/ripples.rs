//! Rings where things hit the water: stones, splashes, footsteps.
//! This is the API the effects editor calls (for example for rock skips):
//! add an [`Impact`] with [`Ripples::add`], and every water surface shows a
//! ring that spreads out and fades. Rain rings are drawn by the shader
//! from the weather and do not use this list.

use tf_core::glam::{Vec2, Vec3};

/// The most rings shown at once. The oldest goes when a new one comes.
pub const MAX_RIPPLES: usize = 16;
/// How fast a ring spreads, m/s.
pub const RIPPLE_SPEED: f32 = 0.9;
/// How long a ring lasts, seconds.
pub const RIPPLE_LIFETIME: f32 = 4.0;
/// Distance between the little waves in a ring, metres.
pub const RIPPLE_WAVELENGTH: f32 = 0.35;
/// Age at which a ring is shown when motion is held still, seconds.
pub const STILL_AGE: f32 = 0.9;

/// Something hitting the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    /// Where it hits. Only x and z are used: the ring sits on the surface.
    pub position: Vec3,
    /// 0..1: a pebble is about 0.3, a big stone 1.
    pub strength: f32,
    /// Seconds after "now" that it lands (for a stone that skips).
    pub delay: f32,
}

/// One ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripple {
    pub center: Vec2,
    /// Water clock time it started, seconds.
    pub start: f32,
    pub strength: f32,
}

/// The rings showing now, and ones waiting to land.
#[derive(Clone, Debug, Default)]
pub struct Ripples {
    rings: Vec<Ripple>,
}

impl Ripples {
    /// Make a ring at `impact.position`, starting `impact.delay` seconds
    /// after `now` (the water clock).
    pub fn add(&mut self, impact: Impact, now: f32) {
        if impact.strength <= 0.0 {
            return;
        }
        if self.rings.len() == MAX_RIPPLES {
            // Drop the one that started first.
            let oldest = self
                .rings
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.start.total_cmp(&b.1.start))
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.rings.remove(oldest);
        }
        self.rings.push(Ripple {
            center: Vec2::new(impact.position.x, impact.position.z),
            start: now + impact.delay.max(0.0),
            strength: impact.strength.min(1.0),
        });
    }

    /// Forget rings that have faded.
    pub fn prune(&mut self, now: f32) {
        self.rings.retain(|r| now - r.start < RIPPLE_LIFETIME);
    }

    pub fn clear(&mut self) {
        self.rings.clear();
    }

    pub fn len(&self) -> usize {
        self.rings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rings.is_empty()
    }

    pub fn rings(&self) -> &[Ripple] {
        &self.rings
    }

    /// Rings for the GPU: (x, z, age seconds, strength) each, strength 0
    /// for unused slots. A ring that has not landed yet has strength 0.
    /// `still` shows every ring frozen at a fixed age, landed or not, since
    /// the clock stands still while motion is reduced.
    pub fn gpu(&self, now: f32, still: bool) -> [[f32; 4]; MAX_RIPPLES] {
        let mut out = [[0.0; 4]; MAX_RIPPLES];
        for (slot, r) in out.iter_mut().zip(&self.rings) {
            let age = now - r.start;
            let age = if still {
                STILL_AGE
            } else if (0.0..RIPPLE_LIFETIME).contains(&age) {
                age
            } else {
                continue;
            };
            *slot = [r.center.x, r.center.y, age, r.strength];
        }
        out
    }

    /// Height of all rings at (x, z), metres. Same formula as the shader.
    pub fn height_at(&self, x: f32, z: f32, now: f32) -> f32 {
        self.rings
            .iter()
            .map(|r| {
                ring_height(
                    Vec2::new(x, z).distance(r.center),
                    now - r.start,
                    r.strength,
                )
            })
            .sum()
    }
}

/// Height of one ring at distance `d` from its centre, `age` seconds after
/// it started. Shared formula (WGSL `ripple_height`, HLSL in WATER.md):
/// a short train of waves around a front that spreads at RIPPLE_SPEED,
/// fading with age and with distance.
pub fn ring_height(d: f32, age: f32, strength: f32) -> f32 {
    if !(0.0..RIPPLE_LIFETIME).contains(&age) {
        return 0.0;
    }
    let front = age * RIPPLE_SPEED;
    let x = (d - front) / (RIPPLE_WAVELENGTH * 1.5);
    let envelope = (-x * x).exp();
    let fade = (1.0 - age / RIPPLE_LIFETIME).powi(2) / (1.0 + front * 2.0);
    let k = std::f32::consts::TAU / RIPPLE_WAVELENGTH;
    0.04 * strength * envelope * fade * ((d - front) * k).cos()
}

/// Where a skipping stone touches the water. `first` is the first touch,
/// `dir` the direction it travels (x, z), `speed` m/s along the water
/// (a good throw is 10 to 15 m/s), at most `max_skips` touches. Each hop is
/// shorter and slower than the last, and the stone sinks with a bigger
/// splash at the end. Use it from the effects editor's rock skip.
pub fn skip_impacts(first: Vec3, dir: Vec2, speed: f32, max_skips: u32) -> Vec<Impact> {
    let dir = dir.normalize_or(Vec2::X);
    let mut out = Vec::new();
    let mut pos = Vec2::new(first.x, first.z);
    let (mut v, mut t) = (speed.max(0.0), 0.0f32);
    for i in 0..max_skips {
        let last = i + 1 == max_skips || v < 2.0;
        out.push(Impact {
            position: Vec3::new(pos.x, first.y, pos.y),
            strength: if last { 0.8 } else { 0.25 + 0.03 * v.min(15.0) },
            delay: t,
        });
        if last {
            break;
        }
        // Hop: up speed is a fifth of the forward speed; air time 2 v_up / g.
        let air = 2.0 * (v * 0.2) / crate::GRAVITY;
        pos += dir * v * air;
        t += air;
        v *= 0.8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Impact {
        Impact {
            position: Vec3::new(x, 0.0, z),
            strength: 1.0,
            delay: 0.0,
        }
    }

    #[test]
    fn rings_spread_and_fade() {
        let mut r = Ripples::default();
        r.add(at(0.0, 0.0), 10.0);
        let front = |t: f32| t * RIPPLE_SPEED;
        let near = r.height_at(front(1.0), 0.0, 11.0).abs();
        let far = r.height_at(front(1.0) + 3.0, 0.0, 11.0).abs();
        assert!(near > far * 10.0, "{near} {far}");
        let early = r.height_at(front(0.5), 0.0, 10.5).abs();
        let late = r.height_at(front(3.5), 0.0, 13.5).abs();
        assert!(early > late);
        assert_eq!(r.height_at(0.0, 0.0, 10.0 + RIPPLE_LIFETIME + 0.1), 0.0);
        r.prune(10.0 + RIPPLE_LIFETIME + 0.1);
        assert!(r.is_empty());
    }

    #[test]
    fn keeps_at_most_max_rings_dropping_the_oldest() {
        let mut r = Ripples::default();
        for i in 0..MAX_RIPPLES + 3 {
            r.add(at(i as f32, 0.0), i as f32);
        }
        assert_eq!(r.len(), MAX_RIPPLES);
        assert_eq!(r.rings()[0].center.x, 3.0);
        assert!(r.rings().iter().all(|g| g.start >= 3.0));
    }

    #[test]
    fn gpu_slots_wait_for_delayed_rings_and_hold_still() {
        let mut r = Ripples::default();
        r.add(at(1.0, 2.0), 0.0);
        r.add(
            Impact {
                delay: 5.0,
                ..at(3.0, 3.0)
            },
            0.0,
        );
        let g = r.gpu(1.0, false);
        assert_eq!(g[0], [1.0, 2.0, 1.0, 1.0]);
        assert_eq!(g[1][3], 0.0, "not landed yet");
        let still = r.gpu(2.0, true);
        assert_eq!(still[0][2], STILL_AGE);
        assert!(g[2..].iter().all(|s| s[3] == 0.0));
    }

    #[test]
    fn skips_get_shorter_and_end_in_a_splash() {
        let hits = skip_impacts(Vec3::new(0.0, 5.0, 0.0), Vec2::new(0.0, 1.0), 14.0, 8);
        assert!(hits.len() >= 4, "{}", hits.len());
        let gaps: Vec<f32> = hits
            .windows(2)
            .map(|w| w[1].position.z - w[0].position.z)
            .collect();
        assert!(gaps.windows(2).all(|g| g[1] < g[0]));
        assert!(hits.windows(2).all(|w| w[1].delay > w[0].delay));
        assert!(
            hits.iter()
                .all(|h| h.position.x == 0.0 && h.position.y == 5.0)
        );
        assert!(hits.last().unwrap().strength > hits[1].strength);
        assert_eq!(skip_impacts(Vec3::ZERO, Vec2::X, 0.0, 5).len(), 1);
    }

    #[test]
    fn weak_impacts_are_ignored() {
        let mut r = Ripples::default();
        r.add(
            Impact {
                strength: 0.0,
                ..at(0.0, 0.0)
            },
            0.0,
        );
        assert!(r.is_empty());
    }
}
