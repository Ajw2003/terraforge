// TerraForge's lakes and rivers for URP: a line-by-line port of
// crates/tf_render/src/shaders/water.wgsl (docs/WATER.md lists every step). The maths runs in
// TerraForge space, like the other TerraForge shaders: positions come in through tf_from_unity
// and go back out through tf_to_unity.
//
// Needs Depth Texture and Opaque Texture turned on in the URP asset, and the renderer's Depth
// Texture Mode set to After Opaques (TerraForge > Set up URP for TerraForge does both). The water
// draws after everything solid (Transparent-10) and reads that picture and its depth. It writes
// depth, the same way TerraForge draws it, so a wave's far side never shows over its near side.
//
// TerraForgeWaterBody sets the body values each frame (waves follow the weather's wind and
// clock); TerraForgeRipples sets tf_ripples and tf_water_clock; TerraForgeWeather sets the
// weather values.
Shader "TerraForge/Water"
{
    Properties
    {
        _Shallow ("Shallow colour (rgb), clearness in metres (a)", Vector) = (0.20, 0.42, 0.40, 3)
        _Deep ("Deep colour (rgb), foam (a)", Vector) = (0.02, 0.08, 0.10, 0.4)
        _Params ("Foam width, reflections, refraction, ripples", Vector) = (0.6, 1, 0.5, 1)
        _Ink ("Ink style (0/1), ink lines, tones, flow speed", Vector) = (0, 0.8, 4, 0)
        _InkColor ("Ink colour", Vector) = (0.035, 0.04, 0.05, 1)
        _Paper ("Paper colour", Vector) = (0.86, 0.82, 0.72, 1)
        _Wave0 ("Wave 1: dir x, dir z, height, length", Vector) = (0.6, 0.8, 0.02, 4)
        _Wave1 ("Wave 2", Vector) = (0, 1, 0.01, 2.4)
        _Wave2 ("Wave 3", Vector) = (1, 0, 0.007, 1.6)
        _Wave3 ("Wave 4", Vector) = (-0.5, 0.8, 0.004, 1)
        _WaveSpeed ("Wave speeds (m/s)", Vector) = (2.5, 1.9, 1.6, 1.2)
        _WaveShape ("Steepness (x), mesh spacing in metres (y)", Vector) = (0.4, 0, 0, 0)
        _WavePhase ("Wave angles (radians)", Vector) = (0, 0, 0, 0)
    }
    SubShader
    {
        Tags { "RenderType" = "Transparent" "Queue" = "Transparent-10" "RenderPipeline" = "UniversalPipeline" }

        Pass
        {
            Name "ForwardWater"
            Tags { "LightMode" = "UniversalForward" }
            ZWrite On
            ZTest LEqual
            Cull Back

            HLSLPROGRAM
            #pragma vertex vs_water
            #pragma fragment fs_water

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareDepthTexture.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareOpaqueTexture.hlsl"
            #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"

            CBUFFER_START(UnityPerMaterial)
                float4 _Shallow;
                float4 _Deep;
                float4 _Params;
                float4 _Ink;
                float4 _InkColor;
                float4 _Paper;
                float4 _Wave0;
                float4 _Wave1;
                float4 _Wave2;
                float4 _Wave3;
                float4 _WaveSpeed;
                float4 _WaveShape;
                float4 _WavePhase;
            CBUFFER_END

            // Impact rings in TerraForge space: x, z, age (s), strength (0 = empty).
            float4 tf_ripples[16];
            // x: the clock wrapped to CLOCK_WRAP seconds. y: 0..1, how much of the pattern from
            // just before the wrap to mix in.
            float4 tf_water_clock;

            #define TF_TAU 6.2831853
            #define RIPPLE_SPEED 0.9
            #define RIPPLE_LIFETIME 4.0
            #define RIPPLE_WAVELENGTH 0.35
            #define CLOCK_WRAP 3600.0

            float4 body_wave(int i)
            {
                return i == 0 ? _Wave0 : (i == 1 ? _Wave1 : (i == 2 ? _Wave2 : _Wave3));
            }

            // PCG hash of a cell (the water's own noise, as in water.wgsl).
            uint2 pcg2d(uint2 v)
            {
                v = v * 1664525u + 1013904223u;
                v.x += v.y * 1664525u;
                v.y += v.x * 1664525u;
                v = v ^ (v >> 16u);
                v.x += v.y * 1664525u;
                v.y += v.x * 1664525u;
                v = v ^ (v >> 16u);
                return v;
            }

            float2 cell_dir(int2 i)
            {
                float a = float(pcg2d(asuint(i)).x >> 8u) * (TF_TAU / 16777216.0);
                return float2(cos(a), sin(a));
            }

            // Gradient noise: x the value, yz its slope (d/dx, d/dy).
            float3 gnoise(float2 p)
            {
                int2 i = int2(floor(p));
                float2 f = frac(p);
                float2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
                float2 du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
                float2 ga = cell_dir(i);
                float2 gb = cell_dir(i + int2(1, 0));
                float2 gc = cell_dir(i + int2(0, 1));
                float2 gd = cell_dir(i + int2(1, 1));
                float va = dot(ga, f);
                float vb = dot(gb, f - float2(1.0, 0.0));
                float vc = dot(gc, f - float2(0.0, 1.0));
                float vd = dot(gd, f - float2(1.0, 1.0));
                float k = va - vb - vc + vd;
                float v = va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * k;
                float2 d = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
                    + du * (float2(vb - va, vc - va) + u.yx * k);
                return float3(v, d);
            }

            float2 turn(float2 v, float2 cs)
            {
                return float2(v.x * cs.x - v.y * cs.y, v.x * cs.y + v.y * cs.x);
            }

            // The sky seen in the water: the sky without stars.
            float3 water_sky(float3 dir, float3 cam)
            {
                float up = saturate(dir.y);
                float3 col = lerp(sky_horizon.rgb, sky_zenith.rgb, pow(up, 0.5));
                float cloud = 0.0;
                if (dir.y > 0.0)
                {
                    float2 xz = cam.xz + dir.xz / max(dir.y, 0.02) * TF_CLOUD_HEIGHT;
                    cloud = cloud_density(xz) * smoothstep(0.0, 0.18, dir.y);
                }
                float sun = max(dot(dir, normalize(sun_dir.xyz)), 0.0);
                float3 light = light_color.rgb;
                col += light * pow(sun, 8.0) * 0.15 * (1.0 - cloud);
                float3 lit = sky_horizon.rgb * 1.1 + light * 0.3;
                float3 cloud_col = lerp(lit, sky_horizon.rgb * 0.4, clouds.y);
                col = lerp(col, cloud_col, cloud * 0.92);
                float haze = fog_amount(cam, cam + dir * 400.0);
                return lerp(col, fog_color.rgb, haze);
            }

            struct Surface
            {
                float3 offset;
                float3 normal;
                float crest;
            };

            float2 wave_dir(float2 d, float2 flow)
            {
                if (dot(flow, flow) < 1e-8) return d;
                float2 f = normalize(flow);
                return float2(d.x * f.x - d.y * f.y, d.x * f.y + d.y * f.x);
            }

            // px: size of a pixel there (m, 0 in the vertex shader); spacing: the mesh's (m, 0 in
            // the fragment shader). See water.wgsl.
            Surface gerstner(float2 p, float2 flow, float depth, float px, float spacing)
            {
                float damp = smoothstep(0.0, 1.5, depth);
                float q = _WaveShape.x;
                float3 offset = 0.0;
                float3 n = float3(0.0, 1.0, 0.0);
                float total = 0.0;
                [unroll]
                for (int i = 0; i < 4; i++)
                {
                    float4 w = body_wave(i);
                    float2 d = wave_dir(w.xy, flow);
                    float wl = max(w.w, 0.05);
                    float fade = smoothstep(1.5, 3.0, wl / max(px, 1e-6)) * smoothstep(2.0, 4.0, wl / max(spacing, 1e-6));
                    float a = w.z * damp * fade;
                    float k = TF_TAU / wl;
                    float theta = TF_TAU * frac(dot(d, p) / wl) - _WavePhase[i];
                    float s = sin(theta);
                    float c = cos(theta);
                    offset.x += d.x * q * a * c;
                    offset.z += d.y * q * a * c;
                    offset.y += a * s;
                    float ka = k * a;
                    n.x -= d.x * ka * c;
                    n.z -= d.y * ka * c;
                    n.y -= q * ka * s;
                    total += w.z * damp;
                }
                Surface o;
                o.offset = offset;
                o.normal = normalize(n);
                o.crest = total > 1e-5 ? offset.y / total : 0.0;
                return o;
            }

            struct Detail
            {
                float2 slope;
                float breakup;
                float wobble;
            };

            static const float4 DetailSizes = float4(0.43, 0.97, 2.13, 4.71);
            static const float4 DetailWeights = float4(0.42, 0.30, 0.18, 0.10);
            static const float4 DetailSpeeds = float4(0.55, 0.85, 1.2, 1.65);
            static const float2 DetailTurns[4] =
            {
                float2(0.9524, 0.3051), float2(-0.5646, 0.8253), float2(-0.6347, -0.7728), float2(0.2108, -0.9775),
            };
            static const float2 DetailLeans[4] =
            {
                float2(1.0, 0.0), float2(0.9394, 0.3429), float2(0.8776, -0.4794), float2(0.6967, 0.7174),
            };

            // The small waves (water.wgsl surface_detail).
            Detail surface_detail(float2 p, float2 flow, float t, float px)
            {
                float wind_amt = saturate(wind.z / 10.0);
                float flow_speed = length(flow);
                float2 drift = wind.xy * t * (0.2 + 0.05 * wind.z);
                if (flow_speed > 1e-4) drift = flow * t;
                float2 slope = 0.0;
                float value = 0.0;
                [unroll]
                for (int i = 0; i < 4; i++)
                {
                    float fade = 1.0 - smoothstep(0.6, 1.2, px * DetailSizes[i]);
                    float2 moved = p - turn(drift, DetailLeans[i]) * DetailSpeeds[i];
                    float3 n = gnoise(turn(moved, DetailTurns[i]) * DetailSizes[i] + float2(i * 37.1, i * 11.3));
                    float2 g = n.yz;
                    float2 c = DetailTurns[i];
                    float2 world = float2(g.x * c.x + g.y * c.y, -g.x * c.y + g.y * c.x);
                    slope += world * DetailWeights[i] * fade;
                    value += n.x * DetailWeights[i];
                }
                float gust = gnoise(turn(p - drift * 0.3, float2(0.8660, 0.5)) * 0.021 + float2(5.2, 1.7)).x;
                float rough = 0.55 + 0.9 * smoothstep(-0.45, 0.45, gust);
                float strength = (0.03 + 0.25 * wind_amt + 0.08 * min(flow_speed, 3.0)) * 1.35;
                float3 b = gnoise(turn(p - drift * 0.3 - float2(t * 0.15, 0.0), float2(0.3584, 0.9336)) * 2.31);
                Detail o;
                o.slope = slope * strength * rough;
                o.breakup = saturate(0.5 + 0.8 * b.x + 0.35 * value);
                o.wobble = clamp(value, -0.5, 0.5);
                return o;
            }

            float ripple_height(float d, float age, float strength)
            {
                if (age < 0.0 || age >= RIPPLE_LIFETIME) return 0.0;
                float front = age * RIPPLE_SPEED;
                float x = (d - front) / (RIPPLE_WAVELENGTH * 1.5);
                float envelope = exp(-x * x);
                float fade = pow(1.0 - age / RIPPLE_LIFETIME, 2.0) / (1.0 + front * 2.0);
                return 0.04 * strength * envelope * fade * cos((d - front) * TF_TAU / RIPPLE_WAVELENGTH);
            }

            struct Rings
            {
                float2 slope;
                float ink;
            };

            Rings impact_rings(float2 p)
            {
                Rings o;
                o.slope = 0.0;
                o.ink = 0.0;
                for (int i = 0; i < 16; i++)
                {
                    float4 r = tf_ripples[i];
                    if (r.w <= 0.0) continue;
                    float2 to = p - r.xy;
                    float d = length(to);
                    float e = 0.02;
                    float dh = (ripple_height(d + e, r.z, r.w) - ripple_height(d - e, r.z, r.w)) / (2.0 * e);
                    o.slope += (d > 1e-4 ? to / d : 0.0) * dh;
                    float h = ripple_height(d, r.z, r.w) / (0.04 * r.w);
                    o.ink = max(o.ink, smoothstep(0.25, 0.6, h));
                }
                return o;
            }

            Rings rain_rings(float2 p, float t, float rain)
            {
                Rings o;
                o.slope = 0.0;
                o.ink = 0.0;
                if (rain <= 0.0) return o;
                [unroll]
                for (int layer = 0; layer < 2; layer++)
                {
                    float cell = 0.5;
                    float2 q = p / cell + float2(layer * 0.5, layer * 0.37);
                    uint2 h = pcg2d(asuint(int2(floor(q)) + int2(layer * 7919, 0)));
                    float4 r = float4(uint4(h, h.yx * 747796405u) >> 8u) / 16777216.0;
                    // Rings stay inside their cell, so none is cut off by its side.
                    float2 centre = r.xy * 0.3 - 0.15;
                    float2 f = frac(q) - 0.5 - centre;
                    float phase = frac(t * 0.9 + r.z);
                    float falls = step(r.w, rain);
                    float radius = phase * 0.25;
                    float d = length(f);
                    float wave = sin((d - radius) * 60.0) * (1.0 - smoothstep(0.0, 0.08, abs(d - radius))) * (1.0 - phase);
                    o.slope += (d > 1e-4 ? f / d : 0.0) * wave * falls * 0.6;
                    o.ink = max(o.ink, falls * (1.0 - phase) * (1.0 - smoothstep(0.0, 0.02, abs(d - radius))));
                }
                return o;
            }

            struct Attributes
            {
                float4 positionOS : POSITION;
                float2 flow : TEXCOORD0;  // TerraForge (x, z), m/s
                float2 depth : TEXCOORD1; // x: metres of water below
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 world : TEXCOORD0;  // TerraForge space
                float2 flow : TEXCOORD1;
                float2 rest : TEXCOORD2;
                float depth : TEXCOORD3;
                float level : TEXCOORD4;
            };

            // Only moves the surface; normals, crests and small waves are worked out per pixel.
            Varyings vs_water(Attributes v)
            {
                float3 rest = tf_from_unity(TransformObjectToWorld(v.positionOS.xyz));
                Surface s = gerstner(rest.xz, v.flow, v.depth.x, 0.0, _WaveShape.y);
                float3 world = rest + s.offset;
                Varyings o;
                o.positionCS = TransformWorldToHClip(tf_to_unity(world));
                o.world = world;
                o.flow = v.flow;
                o.rest = rest.xz;
                o.depth = v.depth.x;
                o.level = rest.y;
                return o;
            }

            // TerraForge-space position of what was drawn at screen uv with raw depth z (as read
            // from the depth texture). OpenGL keeps depth in 0..1 but its clip space runs -1..1,
            // so it is remapped first, as in URP's "Reconstruct the world space positions" guide.
            float3 world_at(float2 uv, float z)
            {
            #if !UNITY_REVERSED_Z
                z = lerp(UNITY_NEAR_CLIP_VALUE, 1.0, z);
            #endif
                return tf_from_unity(ComputeWorldSpacePosition(uv, z, UNITY_MATRIX_I_VP));
            }

            float4 fs_water(Varyings i) : SV_Target
            {
                float t = tf_water_clock.x;
                float3 cam = tf_camera_pos();
                float3 v = normalize(cam - i.world);
                float3 l = normalize(light_dir.xyz);
                float3 light = light_color.rgb * cloud_shadow(i.world);
                float2 fw2 = fwidth(i.rest);
                float pix = max(fw2.x, fw2.y);

                Surface wave = gerstner(i.rest, i.flow, i.depth, pix, 0.0);
                Detail detail = surface_detail(i.rest, i.flow, t, pix);
                if (tf_water_clock.y > 0.0)
                {
                    Detail after = surface_detail(i.rest, i.flow, t - CLOCK_WRAP, pix);
                    detail.slope = lerp(detail.slope, after.slope, tf_water_clock.y);
                    detail.breakup = lerp(detail.breakup, after.breakup, tf_water_clock.y);
                    detail.wobble = lerp(detail.wobble, after.wobble, tf_water_clock.y);
                }

                float ripple_amount = _Params.w;
                Rings hits = impact_rings(i.rest);
                Rings rain = rain_rings(i.rest, t, precip.x);
                float rain_fade = 1.0 - smoothstep(0.04, 0.1, pix);
                float2 slope = detail.slope + (hits.slope + rain.slope * rain_fade) * ripple_amount;
                float3 n = normalize(wave.normal + float3(-slope.x, 0.0, -slope.y));

                // What lies behind the water, and how much water is in between.
                float2 screen = _ScaledScreenParams.xy;
                float2 uv = i.positionCS.xy / screen;
                float here_z = SampleSceneDepth(uv);
                float3 behind = world_at(uv, here_z);
                float vertical = max(i.level - behind.y, 0.0);

                // Refraction: look through the water a little sideways. Keep the straight view
                // when the bent one would land on something in front of the water.
                float2 bend = n.xz * float2(-1.0, 1.0) * _Params.z * 40.0 * (screen.y / 1080.0) * saturate(vertical);
                float2 ruv = saturate(uv + bend / screen);
                float rz = SampleSceneDepth(ruv);
                if (LinearEyeDepth(rz, _ZBufferParams) < LinearEyeDepth(i.positionCS.z, _ZBufferParams))
                {
                    ruv = uv;
                    rz = here_z;
                }
                float3 seen = SampleSceneColor(ruv);
                float3 seen_at = world_at(ruv, rz);
                float through = distance(i.world, seen_at);

                float clear = _Shallow.a;
                float3 ambient = lerp(sky_horizon.rgb, sky_zenith.rgb, 0.6) * 0.6;
                float3 deep_lit = _Deep.rgb * (light * 0.5 * max(l.y, 0.0) + ambient);
                float3 tint = lerp(1.0, _Shallow.rgb, saturate(through / clear * 2.0));
                float transmit = exp(-through / clear);
                float3 under = lerp(deep_lit, seen * tint, transmit);

                float3 r = reflect(-v, n);
                r.y = abs(r.y);
                float edge = smoothstep(0.0, 0.15, vertical);
                float fresnel = (0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0)) * _Params.y * edge;
                float3 h = normalize(l + v);
                float glint = pow(max(dot(n, h), 0.0), 300.0) * 2.0 * _Params.y * edge * step(0.0, l.y);

                float foam_w = max(_Params.x, 0.01);
                float shore = 1.0 - smoothstep(0.0, foam_w, vertical);
                float breakup = detail.breakup;
                float bands = 0.5 + 0.5 * sin(vertical / foam_w * 12.0 - t * TF_TAU * 0.25);
                float caps = smoothstep(0.6, 1.0, wave.crest) * smoothstep(5.0, 12.0, wind.z) * breakup;
                float foam = saturate(_Deep.a * (shore * smoothstep(0.35, 0.75, breakup * 0.6 + bands * 0.4 + shore * 0.3) + caps));
                float3 foam_col = light * max(l.y, 0.0) * 0.8 + ambient * 1.2;

                float3 col;
                if (_Ink.x < 0.5)
                {
                    col = lerp(under, water_sky(r, cam), fresnel) + light * glint;
                    col = lerp(col, foam_col, foam);
                }
                else
                {
                    float tones = _Ink.z;
                    float3 wash = lerp(_Shallow.rgb, _Deep.rgb, 1.0 - transmit);
                    float shade = clamp(0.7 + 0.3 * dot(n, l) + 0.4 * fresnel, 0.0, 1.2);
                    float stepped = floor(shade * tones + 0.5) / tones;
                    col = lerp(_Paper.rgb, wash, 0.85) * stepped;
                    col = lerp(seen, col, smoothstep(0.0, foam_w * 0.5 + 0.05, vertical));
                    col = lerp(col, _Paper.rgb, step(0.5, foam));
                    float fw = fwidth(vertical) * 1.5 + 0.01;
                    float shore_line = 1.0 - smoothstep(0.0, fw, abs(vertical - foam_w * 0.3));
                    float far_line = (1.0 - smoothstep(0.0, fw, abs(vertical - foam_w * 2.0))) * 0.5;
                    float top = wave.crest + detail.wobble * 0.8;
                    float fc = fwidth(top) * 1.5 + 0.01;
                    float crest_line = (1.0 - smoothstep(0.0, fc, abs(top - 0.85))) * smoothstep(2.5, 6.0, wind.z);
                    float lines = max(max(shore_line, far_line), max(crest_line, max(hits.ink, rain.ink * 0.7) * ripple_amount));
                    col = lerp(col, _InkColor.rgb, saturate(lines * _Ink.y) * edge);
                }

                col = lerp(col, fog_color.rgb, fog_amount(cam, i.world));
                return float4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
