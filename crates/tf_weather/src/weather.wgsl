// Shared weather for any TerraForge shader. Prepend `tf_weather::WGSL` to a
// shader and bind `WeatherUniforms` at group 0, binding 1.
// Keep `wind_at` the same as `WeatherState::wind_at` in state.rs.

struct Weather {
    // xyz: toward the sun (below the horizon at night). w: daylight 0..1.
    sun_dir: vec4<f32>,
    // xyz: toward the main light (sun by day, moon at night).
    light_dir: vec4<f32>,
    // rgb: main light colour and strength.
    light_color: vec4<f32>,
    // rgb: sky straight up. w: how visible stars are.
    sky_zenith: vec4<f32>,
    // rgb: sky at the horizon.
    sky_horizon: vec4<f32>,
    // x: cloud cover. y: cloud darkness. zw: cloud drift in metres (x, z).
    clouds: vec4<f32>,
    // rgb: fog colour. w: haze density per metre everywhere.
    fog_color: vec4<f32>,
    // x: fog density per metre at the fog floor. y: fog floor height. z: thinning per metre.
    fog: vec4<f32>,
    // xy: direction the wind blows toward (x, z). z: speed m/s. w: gusts 0..1.
    wind: vec4<f32>,
    // x: rain. y: snowfall. z: wetness. w: snow on the ground.
    precip: vec4<f32>,
    // x: animation seconds. y: number of rain drops drawn (set by the renderer).
    time: vec4<f32>,
};

@group(0) @binding(1) var<uniform> weather: Weather;

const CLOUD_HEIGHT: f32 = 1500.0;

// Wind at a point in m/s, with gusts that roll downwind. y is always 0.
fn wind_at(pos: vec3<f32>) -> vec3<f32> {
    let d = weather.wind.xy;
    let p = pos.x * d.x + pos.z * d.y;
    let q = -pos.x * d.y + pos.z * d.x;
    let travel = p - weather.time.x * (weather.wind.z * 0.8 + 1.0);
    let w = 0.6 * sin(travel * 0.07 + q * 0.013) + 0.4 * sin(travel * 0.19 - q * 0.05 + 1.7);
    let v = d * weather.wind.z * (1.0 + weather.wind.w * w);
    return vec3<f32>(v.x, 0.0, v.y);
}

// How much fog sits between two points: 0 = clear air, 1 = only fog.
fn fog_amount(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let dist = distance(a, b);
    let falloff = weather.fog.z;
    let start = weather.fog.x * exp(-falloff * max(a.y - weather.fog.y, 0.0));
    let k = falloff * (b.y - a.y);
    var height_fog = start * dist;
    if (abs(k) > 0.001) {
        height_fog = start * dist * (1.0 - exp(-k)) / k;
    }
    let total = height_fog + weather.fog_color.w * dist;
    return clamp(1.0 - exp(-total), 0.0, 1.0);
}

fn hash12(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += value_noise(q) * amp;
        q = q * 2.03 + vec2<f32>(17.0, 9.0);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

// Cloud thickness 0..1 above a ground point (x, z).
fn cloud_density(xz: vec2<f32>) -> f32 {
    let cover = weather.clouds.x;
    let n = fbm((xz - weather.clouds.zw) / 900.0);
    let edge = 1.0 - cover * 1.15;
    return smoothstep(edge, edge + 0.18, n);
}

// How much light reaches a point through the clouds: 1 = full, lower = shadow.
fn cloud_shadow(world: vec3<f32>) -> f32 {
    let l = normalize(weather.light_dir.xyz);
    let up = max(l.y, 0.1);
    let xz = world.xz + l.xz / up * (CLOUD_HEIGHT - world.y);
    return 1.0 - 0.65 * cloud_density(xz);
}

// How much snow shows (0..1) where `amount` of snow meets a patch of noise
// `blotch` (0..1), with a soft edge `soft` wide. None at all when `amount`
// is 0: the low edge never drops below 0, so the low spots of the noise do
// not turn white on bare ground. Keep the same as `snow_mask` in lib.rs.
fn snow_mask(amount: f32, blotch: f32, soft: f32) -> f32 {
    return smoothstep(max(blotch - soft, 0.0), blotch + soft, amount);
}

// Darker when wet, white on up-facing ground when snowy, in patches.
fn apply_wet_and_snow(albedo: vec3<f32>, normal: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let col = albedo * (1.0 - 0.45 * weather.precip.z);
    let up = smoothstep(0.5, 0.85, normal.y);
    let blotch = value_noise(world.xz * 0.12);
    let amount = weather.precip.w * up * 1.15;
    let snow = snow_mask(amount, blotch, 0.06);
    return mix(col, vec3<f32>(0.90, 0.92, 0.95), snow);
}
