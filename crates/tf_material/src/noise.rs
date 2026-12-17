//! The shared noise from export-notes.md section 4, on the CPU. The same
//! maths is written in WGSL and HLSL in `codegen.rs`.

fn fract(x: f32) -> f32 {
    x - x.floor()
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
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(h(0.0, 0.0), h(1.0, 0.0), u[0]),
        lerp(h(0.0, 1.0), h(1.0, 1.0), u[0]),
        u[1],
    )
}

/// Four layers of value noise, 0..1.
pub fn fbm(p: [f32; 2]) -> f32 {
    let mut q = p;
    let mut sum = 0.0;
    let mut amp = 0.5;
    for _ in 0..4 {
        sum += value_noise(q) * amp;
        q = [q[0] * 2.03 + 17.0, q[1] * 2.03 + 9.0];
        amp *= 0.5;
    }
    sum / 0.9375
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_between_0_and_1() {
        for i in 0..400 {
            let p = [i as f32 * 0.37, i as f32 * 0.11];
            let v = fbm(p);
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
    }
}
