// Lakes and rivers. Drawn after the sky, ground and models, reading a copy
// of that picture and its depth, the same way Unity URP water reads
// _CameraOpaqueTexture and _CameraDepthTexture. The maths is ported line by
// line to unity/com.terraforge.companion/Runtime/Water/Shaders; docs/WATER.md
// lists every step. Keep both in step.

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xy: size of the picture in pixels. z: 1 when motion is held still.
    screen: vec4<f32>,
    // Impact rings: x, z, age (s), strength (0 = empty).
    ripples: array<vec4<f32>, 16>,
    // x: the clock wrapped to CLOCK_WRAP seconds (s). y: 0..1, how much of the
    // pattern from just before the wrap to mix in (see surface_detail).
    clock: vec4<f32>,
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
    wave_shape: vec4<f32>,  // x: steepness. y: mesh spacing (m), 0 = not known
    // How far each wave has travelled, as an angle 0..2pi. Worked out on the
    // CPU in double precision so the waves never break up after hours.
    wave_phase: vec4<f32>,
};

// Binding 1 of group 0 is the shared `weather` uniform (tf_weather's
// weather.wgsl is placed in front of this file): wind, rain, sky, light,
// fog and the clock all come from there.
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(2) var scene_color: texture_2d<f32>;
@group(0) @binding(3) var scene_depth: texture_depth_2d;
@group(1) @binding(0) var<uniform> body: Body;

const TAU: f32 = 6.2831853;
const RIPPLE_SPEED: f32 = 0.9;
const RIPPLE_LIFETIME: f32 = 4.0;
const RIPPLE_WAVELENGTH: f32 = 0.35;
// The clock the small waves, foam and rain use goes back to 0 after this many
// seconds (tf_water::gpu::CLOCK_WRAP), so their numbers stay small.
const CLOCK_WRAP: f32 = 3600.0;
// Seconds before the wrap over which the pattern after it is mixed in.
const CLOCK_FADE: f32 = 8.0;

// ---------- Noise (the water's own) ----------

// PCG hash of a cell. Integer maths, so the pattern does not repeat for
// billions of cells and is the same on every graphics card.
fn pcg2d(v_in: vec2<u32>) -> vec2<u32> {
    var v = v_in * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    return v;
}

// Random unit direction for a cell corner.
fn cell_dir(i: vec2<i32>) -> vec2<f32> {
    let a = f32(pcg2d(bitcast<vec2<u32>>(i)).x >> 8u) * (TAU / 16777216.0);
    return vec2<f32>(cos(a), sin(a));
}

// Gradient noise, about -0.7..0.7: x the value, yz its slope (d/dx, d/dy),
// worked out exactly rather than by small steps.
fn gnoise(p: vec2<f32>) -> vec3<f32> {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ga = cell_dir(i);
    let gb = cell_dir(i + vec2<i32>(1, 0));
    let gc = cell_dir(i + vec2<i32>(0, 1));
    let gd = cell_dir(i + vec2<i32>(1, 1));
    let va = dot(ga, f);
    let vb = dot(gb, f - vec2<f32>(1.0, 0.0));
    let vc = dot(gc, f - vec2<f32>(0.0, 1.0));
    let vd = dot(gd, f - vec2<f32>(1.0, 1.0));
    let k = va - vb - vc + vd;
    let v = va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * k;
    let d = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
        + du * (vec2<f32>(vb - va, vc - va) + u.yx * k);
    return vec3<f32>(v, d);
}

// Turn by an angle given as (cos, sin).
fn turn(v: vec2<f32>, cs: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(v.x * cs.x - v.y * cs.y, v.x * cs.y + v.y * cs.x);
}

// ---------- Sky seen in the water (the sky of scene.wgsl without stars) ----------

fn water_sky(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var col = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, pow(up, 0.5));
    var cloud = 0.0;
    if (dir.y > 0.0) {
        let xz = frame.camera_pos.xz + dir.xz / max(dir.y, 0.02) * CLOUD_HEIGHT;
        cloud = cloud_density(xz) * smoothstep(0.0, 0.18, dir.y);
    }
    let sun = max(dot(dir, normalize(weather.sun_dir.xyz)), 0.0);
    let light = weather.light_color.rgb;
    col += light * pow(sun, 8.0) * 0.15 * (1.0 - cloud);
    let lit = weather.sky_horizon.rgb * 1.1 + light * 0.3;
    let cloud_col = mix(lit, weather.sky_horizon.rgb * 0.4, weather.clouds.y);
    col = mix(col, cloud_col, cloud * 0.92);
    let haze = fog_amount(frame.camera_pos.xyz, frame.camera_pos.xyz + dir * 400.0);
    return mix(col, weather.fog_color.rgb, haze);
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
// `px` is the size of a pixel there (m, 0 in the vertex shader): waves
// shorter than a few pixels fade out instead of sparkling. The vertex shader
// also leaves out waves too short for the mesh to follow (`spacing`), which
// would otherwise fold the triangles; the fragment shader still shades them.
fn gerstner(p: vec2<f32>, flow: vec2<f32>, depth: f32, px: f32, spacing: f32) -> Surface {
    let damp = smoothstep(0.0, 1.5, depth);
    let q = body.wave_shape.x;
    var offset = vec3<f32>(0.0);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let w = body.waves[i];
        let d = wave_dir(w.xy, flow);
        let wl = max(w.w, 0.05);
        let fade = smoothstep(1.5, 3.0, wl / max(px, 1e-6)) * smoothstep(2.0, 4.0, wl / max(spacing, 1e-6));
        let a = w.z * damp * fade;
        let k = TAU / wl;
        // Only the part of a turn: big numbers lose their fine digits.
        let theta = TAU * fract(dot(d, p) / wl) - body.wave_phase[i];
        let s = sin(theta);
        let c = cos(theta);
        offset.x += d.x * q * a * c;
        offset.z += d.y * q * a * c;
        offset.y += a * s;
        let ka = k * a;
        n.x -= d.x * ka * c;
        n.z -= d.y * ka * c;
        n.y -= q * ka * s;
        total += w.z * damp;
    }
    var out: Surface;
    out.offset = offset;
    out.normal = normalize(n);
    out.crest = select(0.0, offset.y / total, total > 1e-5);
    return out;
}

// ---------- Small waves ----------

struct Detail {
    // Surface slope (d/dx, d/dz) the small waves add.
    slope: vec2<f32>,
    // 0..1, breaks the foam into patches.
    breakup: f32,
    // -0.5..0.5, slow wobble for the ink style's wave-top lines.
    wobble: f32,
};

// Four layers of noise at unrelated sizes, each turned its own way and
// drifting a little differently, under a much larger noise that makes the
// water rougher in some places than others (gusts), so no pattern repeats.
// Layers smaller than about two pixels (`px`, m) fade out.
fn surface_detail(p: vec2<f32>, flow: vec2<f32>, t: f32, px: f32) -> Detail {
    let wind_amt = clamp(weather.wind.z / 10.0, 0.0, 1.0);
    let flow_speed = length(flow);
    var drift = weather.wind.xy * t * (0.2 + 0.05 * weather.wind.z);
    if (flow_speed > 1e-4) {
        drift = flow * t;
    }
    // Size (cycles per metre), turn, weight and drift speed of each layer.
    let sizes = vec4<f32>(0.43, 0.97, 2.13, 4.71);
    let weights = vec4<f32>(0.42, 0.30, 0.18, 0.10);
    let speeds = vec4<f32>(0.55, 0.85, 1.2, 1.65);
    var turns = array<vec2<f32>, 4>(
        vec2<f32>(0.9524, 0.3051),
        vec2<f32>(-0.5646, 0.8253),
        vec2<f32>(-0.6347, -0.7728),
        vec2<f32>(0.2108, -0.9775),
    );
    // How far each layer's drift leans off the wind (cos, sin).
    var leans = array<vec2<f32>, 4>(
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.9394, 0.3429),
        vec2<f32>(0.8776, -0.4794),
        vec2<f32>(0.6967, 0.7174),
    );
    var slope = vec2<f32>(0.0);
    var value = 0.0;
    for (var i = 0; i < 4; i++) {
        let fade = 1.0 - smoothstep(0.6, 1.2, px * sizes[i]);
        let moved = p - turn(drift, leans[i]) * speeds[i];
        let n = gnoise(turn(moved, turns[i]) * sizes[i] + vec2<f32>(f32(i) * 37.1, f32(i) * 11.3));
        // Slope in the world: undo the layer's turn.
        let g = n.yz;
        let world = vec2<f32>(g.x * turns[i].x + g.y * turns[i].y, -g.x * turns[i].y + g.y * turns[i].x);
        slope += world * weights[i] * fade;
        value += n.x * weights[i];
    }
    // Rough and calm patches, tens of metres across, drifting slowly.
    let gust = gnoise(turn(p - drift * 0.3, vec2<f32>(0.8660, 0.5)) * 0.021 + vec2<f32>(5.2, 1.7)).x;
    let rough = 0.55 + 0.9 * smoothstep(-0.45, 0.45, gust);
    let strength = (0.03 + 0.25 * wind_amt + 0.08 * min(flow_speed, 3.0)) * 1.35;

    let b = gnoise(turn(p - drift * 0.3 - vec2<f32>(t * 0.15, 0.0), vec2<f32>(0.3584, 0.9336)) * 2.31);
    var out: Detail;
    out.slope = slope * strength * rough;
    out.breakup = clamp(0.5 + 0.8 * b.x + 0.35 * value, 0.0, 1.0);
    out.wobble = clamp(value, -0.5, 0.5);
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
        let h = pcg2d(bitcast<vec2<u32>>(vec2<i32>(floor(q)) + vec2<i32>(layer * 7919, 0)));
        let r = vec4<f32>(vec4<u32>(h, h.yx * 747796405u) >> vec4<u32>(8u)) / 16777216.0;
        // Rings stay inside their cell (centre within 0.15, at most 0.25 wide,
        // plus their 0.08 m edge), so none is cut off by the cell's side.
        let centre = r.xy * 0.3 - 0.15;
        let f = fract(q) - 0.5 - centre;
        let phase = fract(t * 0.9 + r.z);
        let falls = step(r.w, rain);
        let radius = phase * 0.25;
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
    @location(1) flow: vec2<f32>,
    @location(2) rest: vec2<f32>,
    @location(3) depth: f32,
    @location(4) level: f32,
};

// The vertex shader only moves the surface; normals, crests and small
// waves are all worked out per pixel, so the mesh's triangles never show.
@vertex
fn vs_water(in: WaterIn) -> WaterOut {
    let s = gerstner(in.position.xz, in.flow, in.depth, 0.0, body.wave_shape.y);
    let world = in.position + s.offset;
    var out: WaterOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.flow = in.flow;
    out.rest = in.position.xz;
    out.depth = in.depth;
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
    let t = frame.clock.x;
    let cam = frame.camera_pos.xyz;
    let v = normalize(cam - in.world);
    let l = normalize(weather.light_dir.xyz);
    let light = weather.light_color.rgb * cloud_shadow(in.world);
    // Size of this pixel on the water, metres.
    let fw = fwidth(in.rest);
    let pix = max(fw.x, fw.y);

    let wave = gerstner(in.rest, in.flow, in.depth, pix, 0.0);
    var detail = surface_detail(in.rest, in.flow, t, pix);
    // Just before the clock wraps, mix in the pattern that follows it.
    if (frame.clock.y > 0.0) {
        let after = surface_detail(in.rest, in.flow, t - CLOCK_WRAP, pix);
        detail.slope = mix(detail.slope, after.slope, frame.clock.y);
        detail.breakup = mix(detail.breakup, after.breakup, frame.clock.y);
        detail.wobble = mix(detail.wobble, after.wobble, frame.clock.y);
    }

    let ripple_amount = body.params.w;
    let hits = impact_rings(in.rest);
    let rain = rain_rings(in.rest, t, weather.precip.x);
    // Rain rings are 0.5 m apart: far off they would only sparkle.
    let rain_fade = 1.0 - smoothstep(0.04, 0.1, pix);
    let slope = detail.slope + (hits.slope + rain.slope * rain_fade) * ripple_amount;
    let n = normalize(wave.normal + vec3<f32>(-slope.x, 0.0, -slope.y));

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
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.6) * 0.6;
    let deep_lit = body.deep.rgb * (light * 0.5 * max(l.y, 0.0) + ambient);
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
    let breakup = detail.breakup;
    // A quarter turn a second, so the bands line up again when the clock wraps.
    let bands = 0.5 + 0.5 * sin(vertical / foam_w * 12.0 - t * TAU * 0.25);
    let caps = smoothstep(0.6, 1.0, wave.crest) * smoothstep(5.0, 12.0, weather.wind.z) * breakup;
    let foam = clamp(
        body.deep.a * (shore * smoothstep(0.35, 0.75, breakup * 0.6 + bands * 0.4 + shore * 0.3) + caps),
        0.0, 1.0,
    );
    let foam_col = light * max(l.y, 0.0) * 0.8 + ambient * 1.2;

    var col: vec3<f32>;
    if (body.ink.x < 0.5) {
        col = mix(under, water_sky(r), fresnel) + light * glint;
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
        let top = wave.crest + detail.wobble * 0.8;
        let fc = fwidth(top) * 1.5 + 0.01;
        let crest_line = (1.0 - smoothstep(0.0, fc, abs(top - 0.85))) * smoothstep(2.5, 6.0, weather.wind.z);
        let lines = max(max(shore_line, far_line), max(crest_line, max(hits.ink, rain.ink * 0.7) * ripple_amount));
        col = mix(col, body.ink_color.rgb, clamp(lines * body.ink.y, 0.0, 1.0) * edge);
    }

    // Fog, as on the ground.
    col = mix(col, weather.fog_color.rgb, fog_amount(cam, in.world));
    return vec4<f32>(col, 1.0);
}
