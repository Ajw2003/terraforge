// Sky background and lit terrain, sharing one uniform block.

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
};

struct TerrainOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@vertex
fn vs_terrain(in: TerrainIn) -> TerrainOut {
    var out: TerrainOut;
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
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
    let slope = 1.0 - n.y;
    let height = in.world.y / max(scene.misc.y, 1.0);

    // Calm, natural colours: grass on flat ground, rock on slopes, snow up high.
    let grass = vec3<f32>(0.30, 0.42, 0.22);
    let rock = vec3<f32>(0.42, 0.40, 0.37);
    let snow = vec3<f32>(0.88, 0.89, 0.91);
    var albedo = mix(grass, rock, smoothstep(0.25, 0.45, slope));
    albedo = mix(albedo, snow, smoothstep(0.75, 0.9, height) * (1.0 - smoothstep(0.4, 0.6, slope)));

    let l = normalize(scene.sun_dir.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(scene.fog.rgb, scene.sky_top.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (scene.sun_color.rgb * diffuse + ambient);

    // Faint grid so distances are easy to judge.
    if (scene.misc.x > 0.0) {
        col = mix(col, col * 0.75, grid_line(in.world.xz / scene.misc.x) * 0.5);
    }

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

    // Distance fog toward the horizon colour.
    let dist = distance(in.world, scene.camera_pos.xyz);
    let fog_amount = 1.0 - exp(-dist * scene.fog.a);
    col = mix(col, scene.fog.rgb, clamp(fog_amount, 0.0, 1.0));

    return vec4<f32>(col, 1.0);
}
