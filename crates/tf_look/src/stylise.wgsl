// Painted and ink helpers shared by the scene look and the material nodes.
// The same maths is in Rust (tf_look::stylise) and HLSL
// (unity/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeStylise.hlsl).
// Nothing here reads a uniform, so any shader can include it.

fn tfl_hash12(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn tfl_vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(tfl_hash12(i), tfl_hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(tfl_hash12(i + vec2<f32>(0.0, 1.0)), tfl_hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

// How much light falls on a surface facing `n`, 0..1. `wrap` above 0 lets
// light reach round onto the dark side (soft, for leaves and cloth).
fn tfl_light_amount(n: vec3<f32>, l: vec3<f32>, wrap: f32) -> f32 {
    return clamp((dot(n, l) + wrap) / (1.0 + wrap), 0.0, 1.0);
}

// Light in a few flat bands (toon / cel shading). `steps` bands, each edge
// blurred over `softness` of a band.
fn tfl_toon(x: f32, steps: f32, softness: f32) -> f32 {
    let n = max(floor(steps + 0.5), 1.0);
    let t = clamp(x, 0.0, 1.0) * n;
    let w = clamp(softness, 0.0001, 1.0);
    return (floor(t) + smoothstep(1.0 - w, 1.0, fract(t))) / n;
}

// One set of parallel lines: 1 on a line, 0 between. `w` is the line's
// share of the gap (0..1).
fn tfl_line(q: f32, w: f32) -> f32 {
    let d = abs(fract(q) - 0.5) * 2.0;
    return 1.0 - smoothstep(w, w + 0.12, d);
}

// Pen hatching by light level: 1 where ink is drawn. `p` is in line units
// (one unit = one gap between lines). Lit parts get no lines, mid tones one
// set, darker parts cross-hatching, the darkest a third set.
fn tfl_hatch(light: f32, p: vec2<f32>, width: f32, angle_deg: f32) -> f32 {
    let a = radians(angle_deg);
    let d1 = vec2<f32>(cos(a), sin(a));
    let d2 = vec2<f32>(-d1.y, d1.x);
    let d3 = normalize(d1 + d2);
    let wob = (tfl_vnoise(p * 0.21) - 0.5) * 0.5;
    let w1 = clamp((0.8 - light) / 0.25, 0.0, 1.0);
    let w2 = clamp((0.5 - light) / 0.25, 0.0, 1.0);
    let w3 = clamp((0.25 - light) / 0.2, 0.0, 1.0);
    let l1 = tfl_line(dot(p, d1) + wob, width * w1) * w1;
    let l2 = tfl_line(dot(p, d2) - wob, width * w2) * w2;
    let l3 = tfl_line(dot(p, d3) * 0.83 + wob, width * w3) * w3;
    return max(l1, max(l2, l3));
}

// Paper texture: about 1, a little lighter and darker in soft blotches and
// fibres. Multiply a colour by it. `p` is in grain units.
fn tfl_paper(p: vec2<f32>, strength: f32) -> f32 {
    let g = tfl_vnoise(p) * 0.5
        + tfl_vnoise(p * 3.1 + vec2<f32>(7.0, 3.0)) * 0.3
        + tfl_vnoise(vec2<f32>(p.x * 0.35, p.y * 6.0)) * 0.2;
    return 1.0 + (g - 0.5) * 2.0 * strength;
}

// A painted colour ramp: shadow colour `a`, middle colour `b`, light colour
// `c`. `hardness` 1 gives three flat bands, 0 a smooth blend.
fn tfl_ramp3(x: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, hardness: f32) -> vec3<f32> {
    let h = clamp(1.0 - hardness, 0.02, 1.0) * 0.33;
    let t = clamp(x, 0.0, 1.0);
    let lower = smoothstep(0.33 - h, 0.33 + h, t);
    let upper = smoothstep(0.66 - h, 0.66 + h, t);
    return mix(mix(a, b, lower), c, upper);
}

// An ink line round the outside of a shape, drawn on the surface itself:
// 1 where the surface turns away from the camera.
fn tfl_ink_edge(n: vec3<f32>, v: vec3<f32>, thickness: f32, softness: f32) -> f32 {
    let facing = clamp(dot(n, v), 0.0, 1.0);
    return 1.0 - smoothstep(thickness, thickness + max(softness, 0.0001), facing);
}
