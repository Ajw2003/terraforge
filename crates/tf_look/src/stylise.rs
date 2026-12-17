//! The painted and ink helpers on the CPU, for node previews and tests.
//! Same maths as `stylise.wgsl` and the Unity `TerraForgeStylise.hlsl`.

fn fract(x: f32) -> f32 {
    x - x.floor()
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn hash12(p: [f32; 2]) -> f32 {
    let q = [fract(p[0] * 0.1031), fract(p[1] * 0.1030)];
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[0] + 33.33);
    let r = [q[0] + d, q[1] + d];
    fract((r[0] + r[1]) * r[0])
}

pub fn value_noise(p: [f32; 2]) -> f32 {
    let i = [p[0].floor(), p[1].floor()];
    let f = [p[0] - i[0], p[1] - i[1]];
    let u = f.map(|t| t * t * (3.0 - 2.0 * t));
    let h = |x: f32, y: f32| hash12([i[0] + x, i[1] + y]);
    mix(
        mix(h(0.0, 0.0), h(1.0, 0.0), u[0]),
        mix(h(0.0, 1.0), h(1.0, 1.0), u[0]),
        u[1],
    )
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How much light falls on a surface facing `n`, 0..1.
pub fn light_amount(n: [f32; 3], l: [f32; 3], wrap: f32) -> f32 {
    ((dot3(n, l) + wrap) / (1.0 + wrap)).clamp(0.0, 1.0)
}

/// Light in `steps` flat bands.
pub fn toon(x: f32, steps: f32, softness: f32) -> f32 {
    let n = (steps + 0.5).floor().max(1.0);
    let t = x.clamp(0.0, 1.0) * n;
    let w = softness.clamp(0.0001, 1.0);
    (t.floor() + smoothstep(1.0 - w, 1.0, fract(t))) / n
}

fn line(q: f32, w: f32) -> f32 {
    let d = (fract(q) - 0.5).abs() * 2.0;
    1.0 - smoothstep(w, w + 0.12, d)
}

/// Pen hatching by light level: 1 where ink is drawn.
pub fn hatch(light: f32, p: [f32; 2], width: f32, angle_deg: f32) -> f32 {
    let a = angle_deg.to_radians();
    let d1 = [a.cos(), a.sin()];
    let d2 = [-d1[1], d1[0]];
    let s = [d1[0] + d2[0], d1[1] + d2[1]];
    let len = (s[0] * s[0] + s[1] * s[1]).sqrt();
    let d3 = [s[0] / len, s[1] / len];
    let dot2 = |d: [f32; 2]| p[0] * d[0] + p[1] * d[1];
    let wob = (value_noise([p[0] * 0.21, p[1] * 0.21]) - 0.5) * 0.5;
    let w1 = ((0.8 - light) / 0.25).clamp(0.0, 1.0);
    let w2 = ((0.5 - light) / 0.25).clamp(0.0, 1.0);
    let w3 = ((0.25 - light) / 0.2).clamp(0.0, 1.0);
    let l1 = line(dot2(d1) + wob, width * w1) * w1;
    let l2 = line(dot2(d2) - wob, width * w2) * w2;
    let l3 = line(dot2(d3) * 0.83 + wob, width * w3) * w3;
    l1.max(l2.max(l3))
}

/// Paper texture: about 1, a little lighter and darker.
pub fn paper(p: [f32; 2], strength: f32) -> f32 {
    let g = value_noise(p) * 0.5
        + value_noise([p[0] * 3.1 + 7.0, p[1] * 3.1 + 3.0]) * 0.3
        + value_noise([p[0] * 0.35, p[1] * 6.0]) * 0.2;
    1.0 + (g - 0.5) * 2.0 * strength
}

/// Painted three-colour ramp.
pub fn ramp3(x: f32, a: [f32; 3], b: [f32; 3], c: [f32; 3], hardness: f32) -> [f32; 3] {
    let h = (1.0 - hardness).clamp(0.02, 1.0) * 0.33;
    let t = x.clamp(0.0, 1.0);
    let lower = smoothstep(0.33 - h, 0.33 + h, t);
    let upper = smoothstep(0.66 - h, 0.66 + h, t);
    std::array::from_fn(|k| mix(mix(a[k], b[k], lower), c[k], upper))
}

/// Ink line round the outside of a shape.
pub fn ink_edge(n: [f32; 3], v: [f32; 3], thickness: f32, softness: f32) -> f32 {
    let facing = dot3(n, v).clamp(0.0, 1.0);
    1.0 - smoothstep(thickness, thickness + softness.max(0.0001), facing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toon_makes_flat_bands() {
        // Three bands: everything in a band gets the same light.
        assert_eq!(toon(0.1, 3.0, 0.0001), 0.0);
        assert_eq!(toon(0.4, 3.0, 0.0001), 1.0 / 3.0);
        assert_eq!(toon(0.5, 3.0, 0.0001), 1.0 / 3.0);
        assert_eq!(toon(0.8, 3.0, 0.0001), 2.0 / 3.0);
        assert_eq!(toon(1.0, 3.0, 0.0001), 1.0);
        // Never goes down as light goes up.
        let mut last = 0.0;
        for i in 0..=100 {
            let v = toon(i as f32 / 100.0, 4.0, 0.2);
            assert!(v >= last - 1e-6, "{v} < {last}");
            last = v;
        }
    }

    #[test]
    fn hatching_follows_light() {
        let coverage = |light: f32| {
            let mut ink = 0.0;
            for y in 0..40 {
                for x in 0..40 {
                    ink += hatch(light, [x as f32 * 0.137, y as f32 * 0.191], 0.35, 45.0);
                }
            }
            ink / 1600.0
        };
        assert_eq!(coverage(1.0), 0.0, "lit parts have no lines");
        let mid = coverage(0.55);
        let dark = coverage(0.1);
        assert!(mid > 0.02, "mid tones get lines: {mid}");
        assert!(dark > mid * 1.5, "dark parts get more ink: {dark} vs {mid}");
    }

    #[test]
    fn paper_stays_near_one() {
        for i in 0..200 {
            let v = paper([i as f32 * 0.31, i as f32 * 0.17], 0.3);
            assert!((0.7..=1.3).contains(&v), "{v}");
        }
        assert_eq!(paper([3.0, 4.0], 0.0), 1.0);
    }

    #[test]
    fn ramp_uses_its_three_colours() {
        let (a, b, c) = ([0.1, 0.1, 0.3], [0.5, 0.5, 0.5], [1.0, 0.9, 0.7]);
        assert_eq!(ramp3(0.0, a, b, c, 1.0), a);
        assert_eq!(ramp3(0.5, a, b, c, 1.0), b);
        assert_eq!(ramp3(1.0, a, b, c, 1.0), c);
    }

    #[test]
    fn ink_edge_is_on_the_outline() {
        assert_eq!(ink_edge([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], 0.25, 0.1), 0.0);
        assert_eq!(ink_edge([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.25, 0.1), 1.0);
    }
}
