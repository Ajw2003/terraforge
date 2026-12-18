// TerraForge weather for URP shaders: a line-by-line port of tf_weather's weather.wgsl
// (export-notes.md, sections 3.5 to 9). Include it right after URP's Core.hlsl:
//   #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
//
// Everything here works in TerraForge space (right-handed). Turn Unity positions and
// directions into TerraForge space with tf_from_unity first, and turn a computed position
// back with tf_to_unity. Then every formula, cross products included, stays as TerraForge has it.
// The values are set every frame by the TerraForgeWeather component.

#ifndef TERRAFORGE_WEATHER_INCLUDED
#define TERRAFORGE_WEATHER_INCLUDED

// xyz: toward the sun (below the horizon at night). w: daylight 0..1.
float4 sun_dir;
// xyz: toward the main light (sun by day, moon at night).
float4 light_dir;
// rgb: main light colour and strength (linear).
float4 light_color;
// rgb: sky straight up. w: how visible stars are.
float4 sky_zenith;
// rgb: sky at the horizon.
float4 sky_horizon;
// x: cloud cover. y: cloud darkness. zw: cloud drift in metres (x, z).
float4 clouds;
// rgb: fog colour. w: haze density per metre everywhere.
float4 fog_color;
// x: fog density per metre at the fog floor. y: fog floor height. z: thinning per metre.
float4 fog;
// xy: direction the wind blows toward (x, z). z: speed m/s. w: gusts 0..1.
float4 wind;
// x: rain. y: snowfall. z: wetness. w: snow on the ground.
float4 precip;
// x: animation seconds. y: number of rain drops drawn.
float4 time;

#define TF_CLOUD_HEIGHT 1500.0

// Unity = (-x, y, z). The same flip both ways (TerraForgeSpace.cs).
float3 tf_from_unity(float3 p) { return float3(-p.x, p.y, p.z); }
float3 tf_to_unity(float3 p) { return float3(-p.x, p.y, p.z); }

// The camera position in TerraForge space.
float3 tf_camera_pos() { return tf_from_unity(_WorldSpaceCameraPos.xyz); }

// Wind at a point in m/s, with gusts that roll downwind. y is always 0.
float3 wind_at(float3 pos)
{
    float2 d = wind.xy;
    float p = pos.x * d.x + pos.z * d.y;
    float q = -pos.x * d.y + pos.z * d.x;
    float travel = p - time.x * (wind.z * 0.8 + 1.0);
    float w = 0.6 * sin(travel * 0.07 + q * 0.013) + 0.4 * sin(travel * 0.19 - q * 0.05 + 1.7);
    float2 v = d * wind.z * (1.0 + wind.w * w);
    return float3(v.x, 0.0, v.y);
}

// How much fog sits between two points: 0 = clear air, 1 = only fog.
float fog_amount(float3 a, float3 b)
{
    float dist = distance(a, b);
    float falloff = fog.z;
    float start = fog.x * exp(-falloff * max(a.y - fog.y, 0.0));
    float k = falloff * (b.y - a.y);
    float height_fog = start * dist;
    if (abs(k) > 0.001)
    {
        height_fog = start * dist * (1.0 - exp(-k)) / k;
    }
    float total = height_fog + fog_color.w * dist;
    return saturate(1.0 - exp(-total));
}

float hash12(float2 p)
{
    float2 q = frac(p * float2(0.1031, 0.1030));
    float2 r = q + dot(q, q.yx + 33.33);
    return frac((r.x + r.y) * r.x);
}

float hash13(float3 p)
{
    float3 q = frac(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return frac((q.x + q.y) * q.z);
}

float hash11(float n)
{
    return frac(sin(n * 12.9898) * 43758.5453);
}

float value_noise(float2 p)
{
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + float2(1.0, 0.0));
    float c = hash12(i + float2(0.0, 1.0));
    float d = hash12(i + float2(1.0, 1.0));
    return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}

float fbm(float2 p)
{
    float sum = 0.0;
    float amp = 0.5;
    float2 q = p;
    [unroll]
    for (int i = 0; i < 4; i++)
    {
        sum += value_noise(q) * amp;
        q = q * 2.03 + float2(17.0, 9.0);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

// Cloud thickness 0..1 above a ground point (x, z).
float cloud_density(float2 xz)
{
    float cover = clouds.x;
    float n = fbm((xz - clouds.zw) / 900.0);
    float edge = 1.0 - cover * 1.15;
    return smoothstep(edge, edge + 0.18, n);
}

// How much light reaches a point through the clouds: 1 = full, lower = shadow.
float cloud_shadow(float3 world)
{
    float3 l = normalize(light_dir.xyz);
    float up = max(l.y, 0.1);
    float2 xz = world.xz + l.xz / up * (TF_CLOUD_HEIGHT - world.y);
    return 1.0 - 0.65 * cloud_density(xz);
}

// How much snow shows (0..1) where `amount` of snow meets a patch of noise
// `blotch` (0..1), with a soft edge `soft` wide. None at all when `amount`
// is 0, so the low spots of the noise do not turn white on bare ground.
// Same as snow_mask in TerraForge's weather.wgsl.
float snow_mask(float amount, float blotch, float soft)
{
    return smoothstep(max(blotch - soft, 0.0), blotch + soft, amount);
}

// Darker when wet, white on up-facing ground when snowy, in patches.
float3 apply_wet_and_snow(float3 albedo, float3 n, float3 world)
{
    float3 col = albedo * (1.0 - 0.45 * precip.z);
    float up = smoothstep(0.5, 0.85, n.y);
    float blotch = value_noise(world.xz * 0.12);
    float amount = precip.w * up * 1.15;
    float snow = snow_mask(amount, blotch, 0.06);
    return lerp(col, float3(0.90, 0.92, 0.95), snow);
}

// TerraForge's ground and plant lighting (section 7), fog included. All in TerraForge space.
// albedo: linear colour before weather. n: unit normal. world: the point. cam: the camera.
float3 tf_shade(float3 albedo, float3 n, float3 world, float3 cam)
{
    albedo = apply_wet_and_snow(albedo, n, world);
    float3 l = normalize(light_dir.xyz);
    float3 light = light_color.rgb * cloud_shadow(world);
    float diffuse = max(dot(n, l), 0.0);
    float3 ambient = lerp(sky_horizon.rgb, sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    float3 col = albedo * (light * diffuse + ambient);

    // Wet ground shines where it reflects the light.
    float3 view = normalize(cam - world);
    float shine = pow(max(dot(reflect(-l, n), view), 0.0), 40.0);
    col += light * shine * precip.z * 0.35;

    return lerp(col, fog_color.rgb, fog_amount(cam, world));
}

// The sky seen along a unit direction from the camera (section 5).
float3 sky_color(float3 dir, float3 cam)
{
    float up = saturate(dir.y);
    float3 col = lerp(sky_horizon.rgb, sky_zenith.rgb, pow(up, 0.5));

    // Clouds on a flat layer high above, fading out toward the horizon.
    float cloud = 0.0;
    if (dir.y > 0.0)
    {
        float2 xz = cam.xz + dir.xz / max(dir.y, 0.02) * TF_CLOUD_HEIGHT;
        cloud = cloud_density(xz) * smoothstep(0.0, 0.18, dir.y);
    }

    // Stars at night, hidden by clouds.
    float3 cell = floor(dir * 300.0);
    float star = step(0.9975, hash13(cell)) * sky_zenith.w * (1.0 - cloud) * step(0.0, dir.y);
    col += star * 0.8;

    // Sun glow and disc, and a small moon at night.
    float sun = max(dot(dir, normalize(sun_dir.xyz)), 0.0);
    float3 light = light_color.rgb;
    col += light * (pow(sun, 8.0) * 0.15 + pow(sun, 600.0) * 3.0) * (1.0 - cloud);
    float moon = max(dot(dir, normalize(light_dir.xyz)), 0.0);
    col += float3(0.6, 0.65, 0.75) * step(0.9995, moon) * (1.0 - sun_dir.w) * (1.0 - cloud);

    // Cloud colour: lit from the sky and light, darker underneath in bad weather.
    float3 lit = sky_horizon.rgb * 1.1 + light * 0.3;
    float3 cloud_col = lerp(lit, sky_horizon.rgb * 0.4, clouds.y);
    col = lerp(col, cloud_col, cloud * 0.92);

    // Below the horizon and through thick fog, fade to the fog colour.
    float haze = dir.y < 0.0 ? 1.0 : fog_amount(cam, cam + dir * 400.0);
    return lerp(col, fog_color.rgb, haze);
}

#endif
