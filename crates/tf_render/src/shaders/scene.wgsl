// Sky, lit terrain, and falling rain and snow. The shared `weather`
// uniform and its helpers (wind_at, fog_amount, cloud_density...) come from
// tf_weather's weather.wgsl, which is placed in front of this file.
// Characters and placed objects (objects.wgsl, appended) use the same
// weather light and fog.

struct Scene {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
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

fn hash13(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var col = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, pow(up, 0.5));

    // Clouds on a flat layer high above, fading out toward the horizon.
    var cloud = 0.0;
    if (dir.y > 0.0) {
        let xz = scene.camera_pos.xz + dir.xz / max(dir.y, 0.02) * CLOUD_HEIGHT;
        cloud = cloud_density(xz) * smoothstep(0.0, 0.18, dir.y);
    }

    // Stars at night, hidden by clouds.
    let cell = floor(dir * 300.0);
    let star = step(0.9975, hash13(cell)) * weather.sky_zenith.w * (1.0 - cloud) * step(0.0, dir.y);
    col += vec3<f32>(star * 0.8);

    // Sun glow and disc, and a small moon at night.
    let sun = max(dot(dir, normalize(weather.sun_dir.xyz)), 0.0);
    let light = weather.light_color.rgb;
    col += light * (pow(sun, 8.0) * 0.15 + pow(sun, 600.0) * 3.0) * (1.0 - cloud);
    let moon = max(dot(dir, normalize(weather.light_dir.xyz)), 0.0);
    col += vec3<f32>(0.6, 0.65, 0.75) * step(0.9995, moon) * (1.0 - weather.sun_dir.w) * (1.0 - cloud);

    // Cloud colour: lit from the sky and light, darker underneath in bad weather.
    let lit = weather.sky_horizon.rgb * 1.1 + light * 0.3;
    let cloud_col = mix(lit, weather.sky_horizon.rgb * 0.4, weather.clouds.y);
    col = mix(col, cloud_col, cloud * 0.92);

    // Below the horizon and through thick fog, fade to the fog colour.
    // A short distance, so haze softens the horizon without washing out the sky.
    let far = dir * 400.0;
    let haze = select(fog_amount(scene.camera_pos.xyz, scene.camera_pos.xyz + far), 1.0, dir.y < 0.0);
    return mix(col, weather.fog_color.rgb, haze);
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
    // Colour comes from the paint layers (grass, dirt, rock...), then the
    // weather makes it wet or snowy.
    let albedo = apply_wet_and_snow(in.color.rgb, n, in.world);

    let l = normalize(weather.light_dir.xyz);
    let light = weather.light_color.rgb * cloud_shadow(in.world);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (light * diffuse + ambient);
    if (look_on()) {
        col = look_light(albedo, n, in.world, 0.0, 0.0);
    }

    // Wet ground shines where it reflects the light.
    let view = normalize(scene.camera_pos.xyz - in.world);
    let shine = pow(max(dot(reflect(-l, n), view), 0.0), 40.0);
    col += light * shine * weather.precip.z * 0.35;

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

    // Height fog and distance haze.
    col = mix(col, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));

    return vec4<f32>(col, 1.0);
}

// ---------- Rain and snow ----------
// Each drop or flake is one quad in a box that follows the camera. Its place
// comes from its number and the clock, so nothing is stored. When the clock
// is frozen (Reduce motion) they hang still.

const PRECIP_BOX: f32 = 36.0;

struct PrecipOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) is_snow: f32,
};

fn hash11(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.5453);
}

@vertex
fn vs_precip(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> PrecipOut {
    let rain_count = u32(weather.time.y);
    let is_snow = i >= rain_count;
    let id = f32(i);
    let seed = vec3<f32>(hash11(id + 0.1), hash11(id + 7.3), hash11(id + 13.7));
    let t = weather.time.x;
    let cam = scene.camera_pos.xyz;

    var fall = 9.0;
    var carried = 0.6;
    if (is_snow) {
        fall = 1.1 + seed.x * 0.5;
        carried = 0.9;
    }
    let wind = wind_at(cam) * carried;
    let vel = vec3<f32>(wind.x, -fall, wind.z);
    var p = seed * PRECIP_BOX + vel * t;
    if (is_snow) {
        p.x += sin(t * 1.3 + seed.y * 40.0) * 0.4;
        p.z += cos(t * 1.1 + seed.z * 40.0) * 0.4;
    }
    let local = (fract((p - cam) / PRECIP_BOX) - 0.5) * PRECIP_BOX;
    let centre = cam + local;

    // Corner of the quad: x across (-1..1), y along (0..1).
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let c = corners[v];
    let to_cam = normalize(cam - centre);
    var world: vec3<f32>;
    if (is_snow) {
        let right = normalize(cross(to_cam, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(right, to_cam);
        world = centre + (right * c.x + up * (c.y * 2.0 - 1.0)) * 0.035;
    } else {
        // A thin streak along the direction the drop falls.
        let along = normalize(vel);
        let side = normalize(cross(along, to_cam));
        world = centre + side * c.x * 0.012 - along * c.y * 0.7;
    }

    var out: PrecipOut;
    out.pos = scene.view_proj * vec4<f32>(world, 1.0);
    out.uv = vec2<f32>(c.x, c.y * 2.0 - 1.0);
    let edge_fade = 1.0 - smoothstep(PRECIP_BOX * 0.3, PRECIP_BOX * 0.5, length(local));
    out.alpha = select(0.22, 0.85, is_snow) * edge_fade;
    out.is_snow = select(0.0, 1.0, is_snow);
    return out;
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
fn fs_precip(in: PrecipOut) -> @location(0) vec4<f32> {
    var a = in.alpha;
    if (in.is_snow > 0.5) {
        // Round flakes.
        a *= 1.0 - smoothstep(0.6, 1.0, length(in.uv));
    } else {
        a *= 1.0 - abs(in.uv.x);
    }
    let brightness = 0.25 + 0.75 * weather.sun_dir.w;
    let col = mix(weather.sky_horizon.rgb, vec3<f32>(0.95), 0.6) * brightness;
    return vec4<f32>(col, a);
}

@fragment
fn fs_model(in: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    // Same light, sky, wet, snow and fog as the terrain, from the weather.
    let albedo = apply_wet_and_snow(in.color, n, in.world);
    let l = normalize(weather.light_dir.xyz);
    let light = weather.light_color.rgb * cloud_shadow(in.world);
    // Soft wrap lighting so the shaded side still shows its shape.
    let diffuse = clamp((dot(n, l) + 0.3) / 1.3, 0.0, 1.0);
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.5;
    var col = albedo * (light * diffuse * 0.85 + ambient);
    if (look_on()) {
        col = look_light(albedo, n, in.world, 0.3, 0.0);
    }
    col = mix(col, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    return vec4<f32>(col, 1.0);
}
