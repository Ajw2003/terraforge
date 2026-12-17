// Lakes and rivers. Drawn after the sky, ground and models, reading a copy
// of that picture and its depth, the same way Unity URP water reads
// _CameraOpaqueTexture and _CameraDepthTexture. The maths is ported line by
// line to unity/com.terraforge.companion/Runtime/Water/Shaders; docs/WATER.md
// lists every step. Keep both in step.

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xyz: toward the sun. w: unused.
    sun_dir: vec4<f32>,
    // rgb: sun light colour.
    sun_color: vec4<f32>,
    // rgb: sky colour at the horizon (also the fog colour). a: fog density.
    fog: vec4<f32>,
    // rgb: sky colour straight up.
    sky_top: vec4<f32>,
    // xy: size of the picture in pixels.
    screen: vec4<f32>,
    // xy: (x, z) the wind blows toward. z: speed m/s. w: gusts 0..1.
    wind: vec4<f32>,
    // x: rain 0..1. y: water clock (s). z: 1 when motion is held still.
    rain_time: vec4<f32>,
    // Impact rings: x, z, age (s), strength (0 = empty).
    ripples: array<vec4<f32>, 16>,
};

struct Body {
    shallow: vec4<f32>,     // rgb, a: clearness (m)
    deep: vec4<f32>,        // rgb, a: foam amount
    params: vec4<f32>,      // foam width (m), reflections, refraction, ripples
    ink: vec4<f32>,         // style (0/1), ink lines, ink tones, flow speed (m/s)
    ink_color: vec4<f32>,
    paper: vec4<f32>,
    waves: array<vec4<f32>, 4>, // dir x, dir z, amplitude (m), wavelength (m)
    wave_speed: vec4<f32>,
    wave_shape: vec4<f32>,  // x: steepness
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_depth_2d;
@group(1) @binding(0) var<uniform> body: Body;

const TAU: f32 = 6.2831853;
const RIPPLE_SPEED: f32 = 0.9;
const RIPPLE_LIFETIME: f32 = 4.0;
const RIPPLE_WAVELENGTH: f32 = 0.35;

// ---------- Shared noise (export-notes section 4) ----------

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

// Slope (d/dx, d/dz) of value noise, by small steps.
fn noise_slope(p: vec2<f32>) -> vec2<f32> {
    let e = 0.05;
    let c = value_noise(p);
    return vec2<f32>(value_noise(p + vec2<f32>(e, 0.0)) - c, value_noise(p + vec2<f32>(0.0, e)) - c) / e;
}

// ---------- Sky seen in the water (same as scene.wgsl sky_color) ----------

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var col = mix(frame.fog.rgb, frame.sky_top.rgb, pow(up, 0.6));
    let sun = max(dot(dir, normalize(frame.sun_dir.xyz)), 0.0);
    col += frame.sun_color.rgb * (pow(sun, 400.0) * 2.0 + pow(sun, 8.0) * 0.15);
    if (dir.y < 0.0) {
        col = frame.fog.rgb * 0.9;
    }
    return col;
}

// ---------- Waves ----------

struct Surface {
    offset: vec3<f32>,
    normal: vec3<f32>,
    // Height as a share of the total wave height, -1..1 (1 = crest).
    crest: f32,
};

// Wave direction for this point: lakes use it as given; rivers turn it so
// the waves' +X follows the local flow.
fn wave_dir(d: vec2<f32>, flow: vec2<f32>) -> vec2<f32> {
    if (dot(flow, flow) < 1e-8) {
        return d;
    }
    let f = normalize(flow);
    return vec2<f32>(d.x * f.x - d.y * f.y, d.x * f.y + d.y * f.x);
}

// Sum of the four Gerstner waves at rest position p (x, z). Waves shrink
// where the water is shallow (under 1.5 m) so they never climb the shore.
fn gerstner(p: vec2<f32>, t: f32, flow: vec2<f32>, depth: f32) -> Surface {
    let damp = smoothstep(0.0, 1.5, depth);
    let q = body.wave_shape.x;
    var offset = vec3<f32>(0.0);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let w = body.waves[i];
        let d = wave_dir(w.xy, flow);
        let a = w.z * damp;
        let k = TAU / max(w.w, 0.05);
        // Rivers carry their waves downstream.
        let speed = body.wave_speed[i] + dot(d, flow);
        let theta = k * dot(d, p) - k * speed * t;
        let s = sin(theta);
        let c = cos(theta);
        offset.x += d.x * q * a * c;
        offset.z += d.y * q * a * c;
        offset.y += a * s;
        let ka = k * a;
        n.x -= d.x * ka * c;
        n.z -= d.y * ka * c;
        n.y -= q * ka * s;
        total += a;
    }
    var out: Surface;
    out.offset = offset;
    out.normal = normalize(n);
    out.crest = select(0.0, offset.y / total, total > 1e-5);
    return out;
}

// ---------- Ripples ----------

// Height of one impact ring (same as tf_water::ripples::ring_height).
fn ripple_height(d: f32, age: f32, strength: f32) -> f32 {
    if (age < 0.0 || age >= RIPPLE_LIFETIME) {
        return 0.0;
    }
    let front = age * RIPPLE_SPEED;
    let x = (d - front) / (RIPPLE_WAVELENGTH * 1.5);
    let envelope = exp(-x * x);
    let fade = pow(1.0 - age / RIPPLE_LIFETIME, 2.0) / (1.0 + front * 2.0);
    return 0.04 * strength * envelope * fade * cos((d - front) * TAU / RIPPLE_WAVELENGTH);
}

struct Rings {
    // Surface slope (d/dx, d/dz) the rings add.
    slope: vec2<f32>,
    // 0..1, where ink lines go on the rings.
    ink: f32,
};

fn impact_rings(p: vec2<f32>) -> Rings {
    var out: Rings;
    out.slope = vec2<f32>(0.0);
    out.ink = 0.0;
    for (var i = 0; i < 16; i++) {
        let r = frame.ripples[i];
        if (r.w <= 0.0) {
            continue;
        }
        let to = p - r.xy;
        let d = length(to);
        let e = 0.02;
        let dh = (ripple_height(d + e, r.z, r.w) - ripple_height(d - e, r.z, r.w)) / (2.0 * e);
        out.slope += select(vec2<f32>(0.0), to / d, d > 1e-4) * dh;
        // Ink: a line on each crest of the ring.
        let h = ripple_height(d, r.z, r.w) / (0.04 * r.w);
        out.ink = max(out.ink, smoothstep(0.25, 0.6, h));
    }
    return out;
}

// Rain: little rings that start at random spots, two layers of 0.5 m cells.
fn rain_rings(p: vec2<f32>, t: f32, rain: f32) -> Rings {
    var out: Rings;
    out.slope = vec2<f32>(0.0);
    out.ink = 0.0;
    if (rain <= 0.0) {
        return out;
    }
    for (var layer = 0; layer < 2; layer++) {
        let cell = 0.5;
        let q = p / cell + vec2<f32>(f32(layer) * 0.5, f32(layer) * 0.37);
        let id = floor(q) + vec2<f32>(f32(layer) * 17.0, 0.0);
        let centre = vec2<f32>(hash12(id), hash12(id + 5.3)) * 0.4 - 0.2;
        let f = fract(q) - 0.5 - centre;
        let phase = fract(t * 0.9 + hash12(id + 11.7));
        let falls = step(hash12(id + 3.1), rain);
        let radius = phase * 0.3;
        let d = length(f);
        let wave = sin((d - radius) * 60.0) * (1.0 - smoothstep(0.0, 0.08, abs(d - radius))) * (1.0 - phase);
        out.slope += select(vec2<f32>(0.0), f / d, d > 1e-4) * wave * falls * 0.6;
        out.ink = max(out.ink, falls * (1.0 - phase) * (1.0 - smoothstep(0.0, 0.02, abs(d - radius))));
    }
    return out;
}

// ---------- Vertex ----------

struct WaterIn {
    @location(0) position: vec3<f32>,
    @location(1) flow: vec2<f32>,
    @location(2) depth: f32,
};

struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) flow: vec2<f32>,
    @location(3) rest: vec2<f32>,
    @location(4) crest: f32,
    @location(5) level: f32,
};

@vertex
fn vs_water(in: WaterIn) -> WaterOut {
    let t = frame.rain_time.y;
    let s = gerstner(in.position.xz, t, in.flow, in.depth);
    let world = in.position + s.offset;
    var out: WaterOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = s.normal;
    out.flow = in.flow;
    out.rest = in.position.xz;
    out.crest = s.crest;
    out.level = in.position.y;
    return out;
}

// ---------- Fragment ----------

// World position of what was drawn at pixel `px` with depth `z`.
fn world_at(px: vec2<f32>, z: f32) -> vec3<f32> {
    let ndc = vec2<f32>(px.x / frame.screen.x * 2.0 - 1.0, 1.0 - px.y / frame.screen.y * 2.0);
    let p = frame.inv_view_proj * vec4<f32>(ndc, z, 1.0);
    return p.xyz / p.w;
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_water(in: WaterOut) -> @location(0) vec4<f32> {
    let t = frame.rain_time.y;
    let cam = frame.camera_pos.xyz;
    let v = normalize(cam - in.world);
    let l = normalize(frame.sun_dir.xyz);
    let wind_amt = clamp(frame.wind.z / 10.0, 0.0, 1.0);
    let flow_speed = length(in.flow);

    // Small waves on top of the big ones: two layers of noise that drift
    // with the wind, or downstream on a river.
    var drift = frame.wind.xy * t * (0.2 + 0.05 * frame.wind.z);
    if (flow_speed > 1e-4) {
        drift = in.flow * t;
    }
    let detail = noise_slope(in.rest * 0.7 - drift * 0.7) * 0.6
        + noise_slope(in.rest * 1.9 + vec2<f32>(drift.y, -drift.x) * 0.9 - drift * 1.6) * 0.4;
    let detail_strength = 0.03 + 0.25 * wind_amt + 0.08 * min(flow_speed, 3.0);

    let ripple_amount = body.params.w;
    let hits = impact_rings(in.rest);
    let rain = rain_rings(in.rest, t, frame.rain_time.x);
    let slope = detail * detail_strength + (hits.slope + rain.slope) * ripple_amount;
    let n = normalize(in.normal + vec3<f32>(-slope.x, 0.0, -slope.y));

    // What lies behind the water, and how much water is in between.
    let px = in.clip.xy;
    let size = vec2<i32>(frame.screen.xy) - 1;
    let here = clamp(vec2<i32>(px), vec2<i32>(0), size);
    let behind = world_at(px, textureLoad(scene_depth, here, 0));
    let vertical = max(in.level - behind.y, 0.0);

    // Refraction: look through the water a little sideways. Keep the
    // straight view when the bent one would land on something in front.
    let bend = n.xz * body.params.z * 40.0 * (frame.screen.y / 1080.0) * clamp(vertical, 0.0, 1.0);
    var rpx = clamp(vec2<i32>(px + bend), vec2<i32>(0), size);
    var rz = textureLoad(scene_depth, rpx, 0);
    if (rz < in.clip.z) {
        rpx = here;
        rz = textureLoad(scene_depth, here, 0);
    }
    let seen = textureLoad(scene_color, rpx, 0).rgb;
    let seen_at = world_at(vec2<f32>(rpx) + 0.5, rz);
    let through = distance(in.world, seen_at);

    // Water colour: the ground tinted, fading into deep water.
    let clear = body.shallow.a;
    let ambient = mix(frame.fog.rgb, frame.sky_top.rgb, 0.6) * 0.6;
    let deep_lit = body.deep.rgb * (frame.sun_color.rgb * 0.5 * max(l.y, 0.0) + ambient);
    let tint = mix(vec3<f32>(1.0), body.shallow.rgb, clamp(through / clear * 2.0, 0.0, 1.0));
    let transmit = exp(-through / clear);
    let under = mix(deep_lit, seen * tint, transmit);

    // Sky reflection (Fresnel) and the sun's glint, faded at the very edge.
    var r = reflect(-v, n);
    r.y = abs(r.y);
    let edge = smoothstep(0.0, 0.15, vertical);
    let fresnel = (0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0)) * body.params.y * edge;
    let h = normalize(l + v);
    let glint = pow(max(dot(n, h), 0.0), 300.0) * 2.0 * body.params.y * edge * step(0.0, l.y);

    // Foam: along the shore, broken up and drifting; whitecaps in strong wind.
    let foam_w = max(body.params.x, 0.01);
    let shore = 1.0 - smoothstep(0.0, foam_w, vertical);
    let breakup = value_noise(in.rest * 2.5 + drift * 0.3 + vec2<f32>(t * 0.15, 0.0));
    let bands = 0.5 + 0.5 * sin(vertical / foam_w * 12.0 - t * 1.5);
    let caps = smoothstep(0.6, 1.0, in.crest) * smoothstep(5.0, 12.0, frame.wind.z) * breakup;
    let foam = clamp(
        body.deep.a * (shore * smoothstep(0.35, 0.75, breakup * 0.6 + bands * 0.4 + shore * 0.3) + caps),
        0.0, 1.0,
    );
    let foam_col = frame.sun_color.rgb * max(l.y, 0.0) * 0.8 + ambient * 1.2;

    var col: vec3<f32>;
    if (body.ink.x < 0.5) {
        col = mix(under, sky_color(r), fresnel) + frame.sun_color.rgb * glint;
        col = mix(col, foam_col, foam);
    } else {
        // Ink on paper: flat washes, a few tones, inked lines.
        let tones = body.ink.z;
        let wash = mix(body.shallow.rgb, body.deep.rgb, 1.0 - transmit);
        let shade = clamp(0.7 + 0.3 * dot(n, l) + 0.4 * fresnel, 0.0, 1.2);
        let stepped = floor(shade * tones + 0.5) / tones;
        col = mix(body.paper.rgb, wash, 0.85) * stepped;
        // Shallows show the painted ground below.
        col = mix(seen, col, smoothstep(0.0, foam_w * 0.5 + 0.05, vertical));
        // Foam as bare paper.
        col = mix(col, body.paper.rgb, step(0.5, foam));
        // Lines: the shoreline drawn at a fixed depth, a fainter one further
        // out, wave tops in wind, and every ripple ring.
        let fw = fwidth(vertical) * 1.5 + 0.01;
        let shore_line = 1.0 - smoothstep(0.0, fw, abs(vertical - foam_w * 0.3));
        let far_line = (1.0 - smoothstep(0.0, fw, abs(vertical - foam_w * 2.0))) * 0.5;
        let top = in.crest + (value_noise(in.rest * 1.3 + drift) - 0.5) * 0.5;
        let fc = fwidth(top) * 1.5 + 0.01;
        let crest_line = (1.0 - smoothstep(0.0, fc, abs(top - 0.85))) * smoothstep(1.0, 4.0, frame.wind.z);
        let lines = max(max(shore_line, far_line), max(crest_line, max(hits.ink, rain.ink * 0.7) * ripple_amount));
        col = mix(col, body.ink_color.rgb, clamp(lines * body.ink.y, 0.0, 1.0) * edge);
    }

    // Distance fog, as on the ground.
    let dist = distance(in.world, cam);
    let fog_amount = clamp(1.0 - exp(-dist * frame.fog.a), 0.0, 1.0);
    col = mix(col, frame.fog.rgb, fog_amount);
    return vec4<f32>(col, 1.0);
}
