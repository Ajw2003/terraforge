// Sky background, lit terrain and models, sharing one uniform block.

struct Scene {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xyz: direction toward the sun. w: unused.
    sun_dir: vec4<f32>,
    // rgb: sun light colour. a: unused.
    sun_color: vec4<f32>,
    // rgb: sky colour at the horizon (also the fog colour). a: fog density.
    fog: vec4<f32>,
    // rgb: sky colour straight up.
    sky_top: vec4<f32>,
    // xy: brush centre (world x, z). z: radius. w: 1 when the brush is shown.
    brush: vec4<f32>,
    // x: grid spacing in world units (0 = off). y: max terrain height for tinting.
    misc: vec4<f32>,
    // A second fixed ring, e.g. where a ramp starts. Same layout as brush.
    marker: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: Scene;

// ---------- Sky ----------

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    // One triangle that covers the screen.
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    let ndc = uv * 2.0 - 1.0;
    var out: SkyOut;
    out.pos = vec4<f32>(ndc, 1.0, 1.0);
    out.ndc = ndc;
    return out;
}

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var col = mix(scene.fog.rgb, scene.sky_top.rgb, pow(up, 0.6));
    // Soft glow around the sun.
    let sun = max(dot(dir, normalize(scene.sun_dir.xyz)), 0.0);
    col += scene.sun_color.rgb * (pow(sun, 400.0) * 2.0 + pow(sun, 8.0) * 0.15);
    // Below the horizon fades to fog.
    if (dir.y < 0.0) {
        col = scene.fog.rgb * 0.9;
    }
    return col;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let far = scene.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(far.xyz / far.w - scene.camera_pos.xyz);
    return vec4<f32>(sky_color(dir), 1.0);
}

// ---------- Terrain ----------

struct TerrainIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // rgb: painted ground colour (linear). a: preview highlight.
    @location(2) color: vec4<f32>,
};

struct TerrainOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};

@vertex
fn vs_terrain(in: TerrainIn) -> TerrainOut {
    var out: TerrainOut;
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.color = in.color;
    return out;
}

fn grid_line(coord: vec2<f32>) -> f32 {
    let w = fwidth(coord);
    let g = abs(fract(coord - 0.5) - 0.5) / w;
    return 1.0 - clamp(min(g.x, g.y), 0.0, 1.0);
}

@fragment
fn fs_terrain(in: TerrainOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    // Colour comes from the paint layers (grass, dirt, rock...).
    let albedo = in.color.rgb;

    let l = normalize(scene.sun_dir.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(scene.fog.rgb, scene.sky_top.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (scene.sun_color.rgb * diffuse + ambient);

    // Faint grid so distances are easy to judge.
    if (scene.misc.x > 0.0) {
        col = mix(col, col * 0.75, grid_line(in.world.xz / scene.misc.x) * 0.5);
    }

    // Preview: ground a pending change would alter, in the calm accent blue.
    let accent = vec3<f32>(0.16, 0.39, 0.72);
    col = mix(col, accent, clamp(in.color.a, 0.0, 1.0) * 0.45);

    // Brush outline: a clear ring plus a light tint inside.
    if (scene.brush.w > 0.5) {
        let d = distance(in.world.xz, scene.brush.xy);
        let r = scene.brush.z;
        let ring_w = max(fwidth(d) * 1.5, r * 0.015);
        let ring = 1.0 - smoothstep(0.0, ring_w, abs(d - r));
        let inside = 1.0 - step(r, d);
        let brush_col = vec3<f32>(0.95, 0.80, 0.35);
        col = mix(col, brush_col, inside * 0.12);
        col = mix(col, brush_col, ring);
    }

    // Fixed marker ring (for example where a ramp starts), in accent blue.
    if (scene.marker.w > 0.5) {
        let d = distance(in.world.xz, scene.marker.xy);
        let r = scene.marker.z;
        let ring_w = max(fwidth(d) * 1.5, r * 0.015);
        let ring = 1.0 - smoothstep(0.0, ring_w, abs(d - r));
        col = mix(col, vec3<f32>(0.44, 0.66, 0.86), ring);
    }

    // Distance fog toward the horizon colour.
    let dist = distance(in.world, scene.camera_pos.xyz);
    let fog_amount = 1.0 - exp(-dist * scene.fog.a);
    col = mix(col, scene.fog.rgb, clamp(fog_amount, 0.0, 1.0));

    return vec4<f32>(col, 1.0);
}

// ---------- Models (characters) ----------

struct ModelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct ModelOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs_model(in: ModelIn) -> ModelOut {
    var out: ModelOut;
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.color = in.color;
    return out;
}

@fragment
fn fs_model(in: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    let l = normalize(scene.sun_dir.xyz);
    // Soft wrap lighting so the shaded side still shows its shape.
    let diffuse = clamp((dot(n, l) + 0.3) / 1.3, 0.0, 1.0);
    let ambient = mix(scene.fog.rgb, scene.sky_top.rgb, 0.5 + 0.5 * n.y) * 0.5;
    var col = in.color * (scene.sun_color.rgb * diffuse * 0.85 + ambient);
    let dist = distance(in.world, scene.camera_pos.xyz);
    let fog_amount = 1.0 - exp(-dist * scene.fog.a);
    col = mix(col, scene.fog.rgb, clamp(fog_amount, 0.0, 1.0));
    return vec4<f32>(col, 1.0);
}
