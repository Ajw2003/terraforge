// Painted and ink helpers, the same maths as TerraForge's stylise.wgsl
// (crates/tf_look/src/stylise.wgsl). Reads no globals, so any shader can
// include it, and TerraForge material shaders paste it in.
#ifndef TFL_STYLISE_INCLUDED
#define TFL_STYLISE_INCLUDED

float tfl_hash12(float2 p)
{
    float2 q = frac(p * float2(0.1031, 0.1030));
    float2 r = q + dot(q, q.yx + 33.33);
    return frac((r.x + r.y) * r.x);
}

float tfl_vnoise(float2 p)
{
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(tfl_hash12(i), tfl_hash12(i + float2(1.0, 0.0)), u.x),
        lerp(tfl_hash12(i + float2(0.0, 1.0)), tfl_hash12(i + float2(1.0, 1.0)), u.x),
        u.y);
}

// How much light falls on a surface facing n, 0..1. wrap > 0 lets light reach round.
float tfl_light_amount(float3 n, float3 l, float wrap)
{
    return saturate((dot(n, l) + wrap) / (1.0 + wrap));
}

// Light in flat bands (toon / cel shading).
float tfl_toon(float x, float steps, float softness)
{
    float n = max(floor(steps + 0.5), 1.0);
    float t = saturate(x) * n;
    float w = clamp(softness, 0.0001, 1.0);
    return (floor(t) + smoothstep(1.0 - w, 1.0, frac(t))) / n;
}

float tfl_line(float q, float w)
{
    float d = abs(frac(q) - 0.5) * 2.0;
    return 1.0 - smoothstep(w, w + 0.12, d);
}

// Pen hatching by light level: 1 where ink is drawn. p is in line units.
float tfl_hatch(float light, float2 p, float width, float angle_deg)
{
    float a = radians(angle_deg);
    float2 d1 = float2(cos(a), sin(a));
    float2 d2 = float2(-d1.y, d1.x);
    float2 d3 = normalize(d1 + d2);
    float wob = (tfl_vnoise(p * 0.21) - 0.5) * 0.5;
    float w1 = saturate((0.8 - light) / 0.25);
    float w2 = saturate((0.5 - light) / 0.25);
    float w3 = saturate((0.25 - light) / 0.2);
    float l1 = tfl_line(dot(p, d1) + wob, width * w1) * w1;
    float l2 = tfl_line(dot(p, d2) - wob, width * w2) * w2;
    float l3 = tfl_line(dot(p, d3) * 0.83 + wob, width * w3) * w3;
    return max(l1, max(l2, l3));
}

// Paper texture, about 1. Multiply a colour by it. p is in grain units.
float tfl_paper(float2 p, float strength)
{
    float g = tfl_vnoise(p) * 0.5
        + tfl_vnoise(p * 3.1 + float2(7.0, 3.0)) * 0.3
        + tfl_vnoise(float2(p.x * 0.35, p.y * 6.0)) * 0.2;
    return 1.0 + (g - 0.5) * 2.0 * strength;
}

// Painted three-colour ramp: shadow a, middle b, light c.
float3 tfl_ramp3(float x, float3 a, float3 b, float3 c, float hardness)
{
    float h = clamp(1.0 - hardness, 0.02, 1.0) * 0.33;
    float t = saturate(x);
    float lower = smoothstep(0.33 - h, 0.33 + h, t);
    float upper = smoothstep(0.66 - h, 0.66 + h, t);
    return lerp(lerp(a, b, lower), c, upper);
}

// Ink line round the outside of a shape, drawn on the surface.
float tfl_ink_edge(float3 n, float3 v, float thickness, float softness)
{
    float facing = saturate(dot(n, v));
    return 1.0 - smoothstep(thickness, thickness + max(softness, 0.0001), facing);
}

#endif
