// The look pass, drawn over the finished picture: a port of tf_look's post.wgsl.
// Sky turned to paper, pen hatching by brightness, paper wash and grain, and ink outlines found
// from the depth picture. TerraForgeLookPass.shader wraps it; it is a separate file so the maths
// can be checked without Unity.
// Needs, in front: tf_look_load_color(int2), tf_look_load_depth(int2) returning Unity's raw depth,
// tf_look_eye_depth(float raw) and tf_look_is_sky(float raw), and TerraForgeLook.hlsl.

#ifndef TERRAFORGE_LOOK_PASS_INCLUDED
#define TERRAFORGE_LOOK_PASS_INCLUDED

#define TF_LOOK_SKY_DISTANCE 100000.0

// How far away what pixel px shows. Unity gives depth along the view, where TerraForge uses
// distance from the camera; the two differ smoothly across the screen, so edges come out the same.
float tf_look_distance(int2 px)
{
    float raw = tf_look_load_depth(px);
    if (tf_look_is_sky(raw)) return TF_LOOK_SKY_DISTANCE;
    return tf_look_eye_depth(raw);
}

// 0..1: how strongly an ink outline is drawn at px. scale = reference pixels per screen pixel.
float tf_look_outline(int2 px, float d0, float scale)
{
    if (tf_look_grain.z <= 0.0 || tf_look_grain.w <= 0.0) return 0.0;
    int r = (int)max(round(tf_look_grain.z / max(scale, 0.0001)), 1.0);
    float dl = tf_look_distance(px + int2(-r, 0));
    float dr = tf_look_distance(px + int2(r, 0));
    float du = tf_look_distance(px + int2(0, -r));
    float dd = tf_look_distance(px + int2(0, r));
    // Outside edges: a neighbour much nearer or farther than this pixel.
    float nearest = min(min(dl, dr), min(min(du, dd), d0));
    float farthest = max(max(dl, dr), max(max(du, dd), d0));
    float jump = (farthest - nearest) / max(nearest, 0.001);
    float outside = smoothstep(0.06, 0.14, jump);
    // Folds and creases: the surface bends (second difference of 1 / distance).
    float i0 = 1.0 / d0;
    float bend = (abs(1.0 / dl + 1.0 / dr - 2.0 * i0) + abs(1.0 / du + 1.0 / dd - 2.0 * i0)) / i0;
    float crease = smoothstep(0.015, 0.04, bend) * tf_look_frame.y;
    // Lines fade out far away so distant hills do not fill with ink.
    float fade = 1.0 - smoothstep(300.0, 900.0, nearest);
    return max(outside, crease) * fade * tf_look_grain.w;
}

// The finished colour at pixel px (top-left or bottom-left origin both work) of a picture
// height pixels tall. The picture is linear light, as in a Linear colour space project.
float3 tf_look_pass(int2 px, float height)
{
    float3 col = tf_look_load_color(px);
    float scale = 1080.0 / max(height, 1.0);
    float d0 = tf_look_distance(px);
    bool sky = d0 >= TF_LOOK_SKY_DISTANCE * 0.5;
    float3 luma = float3(0.2126, 0.7152, 0.0722);
    float2 frag = float2(px) + 0.5;

    // Sky turned toward plain paper.
    if (sky)
    {
        float lum = dot(col, luma);
        col = lerp(col, tf_look_paper.rgb * lerp(0.86, 1.0, saturate(lum * 2.0)), tf_look_light.w);
    }

    // Brightness as the eye sees it.
    float seen = sqrt(max(dot(col, luma), 0.0));

    // Pen hatching where the picture is dark.
    float tone = saturate(seen / max(tf_look_hatch.w, 0.001));
    float2 p = frag * scale / max(tf_look_hatch.x, 1.0);
    float ink = tfl_hatch(tone, p, tf_look_hatch.y, tf_look_hatch.z) * tf_look_ink.w;
    ink = sky ? 0.0 : ink;

    // Colour gives way to paper, keeping light and dark, then ink.
    float3 washed = tf_look_paper.rgb * saturate(seen * 1.3);
    col = lerp(col, washed, sky ? 0.0 : tf_look_paper.w);
    ink = max(ink, tf_look_outline(px, d0, scale));
    col = lerp(col, tf_look_ink.rgb, saturate(ink));

    // Paper grain over everything.
    float2 g = frag * scale / max(tf_look_grain.y, 0.5);
    col *= tfl_paper(g, tf_look_grain.x);
    return max(col, 0.0);
}

#endif
