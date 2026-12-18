// TerraForge's scene look for URP shaders: a port of tf_look's scene_light.wgsl
// (export-notes.md, "Painted and stylised looks"). Include it after TerraForgeWeather.hlsl:
//   #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
//   #include "Packages/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeLook.hlsl"
// Light and colour only. Hatching, paper and ink outlines are drawn over the finished picture by
// the TerraForge Look renderer feature (TerraForgeLookPass.shader).
// The values are set every frame by the TerraForgeLook component; with none in the scene the look
// is off and nothing changes. Everything is in TerraForge space, like TerraForgeWeather.hlsl.

#ifndef TERRAFORGE_LOOK_INCLUDED
#define TERRAFORGE_LOOK_INCLUDED

#include "TerraForgeStylise.hlsl"

// The same eight values as tf_look::LookUniforms (look.wgsl), with tf_look_ in front.
// x: 1 when a look is on, y: light bands (0 = smooth), z: band softness, w: colour strength.
float4 tf_look_a;
// rgb: shadow colour, w: how strongly the shadow and light colours paint the scene.
float4 tf_look_shadow;
// rgb: light colour, w: sky turns to paper.
float4 tf_look_light;
// rgb: ink colour, w: hatching amount.
float4 tf_look_ink;
// x: hatch gap (reference pixels), y: line width (share of the gap), z: angle (degrees), w: hatching starts below.
float4 tf_look_hatch;
// rgb: paper colour, w: paper wash.
float4 tf_look_paper;
// x: grain amount, y: grain size (reference pixels), z: outline width (reference pixels), w: outline strength.
float4 tf_look_grain;
// x: unused in Unity (the pass works it out from the screen height), y: lines on folds.
float4 tf_look_frame;

bool tf_look_on() { return tf_look_a.x > 0.5; }

// Light and colour of a surface with the scene look. wrap softens the dark side (0 for ground,
// 0.2 for plants, 0.3 for objects and characters); through adds light shining through leaves.
float3 tf_look_light_surface(float3 albedo, float3 n, float3 world, float wrap, float through)
{
    float3 l = normalize(light_dir.xyz);
    float shadow = cloud_shadow(world);
    float amount = tfl_light_amount(n, l, wrap);
    if (tf_look_a.y >= 1.0)
    {
        amount = tfl_toon(amount, tf_look_a.y, tf_look_a.z);
    }
    float3 light = light_color.rgb * shadow;
    float3 ambient = lerp(sky_horizon.rgb, sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    float3 col = albedo * (light * (amount + through) + ambient);
    float lit = amount * shadow;
    col *= lerp(float3(1.0, 1.0, 1.0), tf_look_shadow.rgb, tf_look_shadow.w * (1.0 - lit));
    col *= lerp(float3(1.0, 1.0, 1.0), tf_look_light.rgb, tf_look_shadow.w * lit);
    float grey = dot(col, float3(0.2126, 0.7152, 0.0722));
    return max(lerp(float3(grey, grey, grey), col, tf_look_a.w), 0.0);
}

// tf_shade (TerraForgeWeather.hlsl) with the scene look: TerraForge's fs_terrain.
// One return: FXC warns of an uninitialised result (X4000) after an early return here.
float3 tf_shade_look(float3 albedo, float3 n, float3 world, float3 cam)
{
    float3 result;
    if (!tf_look_on())
    {
        result = tf_shade(albedo, n, world, cam);
    }
    else
    {
        albedo = apply_wet_and_snow(albedo, n, world);
        float3 l = normalize(light_dir.xyz);
        float3 light = light_color.rgb * cloud_shadow(world);
        float3 col = tf_look_light_surface(albedo, n, world, 0.0, 0.0);
        float3 view = normalize(cam - world);
        float shine = pow(max(dot(reflect(-l, n), view), 0.0), 40.0);
        col += light * shine * precip.z * 0.35;
        result = lerp(col, fog_color.rgb, fog_amount(cam, world));
    }
    return result;
}

#endif
