// TerraForge's lakes and rivers for URP: a line-by-line port of
// crates/tf_render/src/shaders/water.wgsl (docs/WATER.md lists every step). The maths runs in
// TerraForge space, like the other TerraForge shaders: positions come in through tf_from_unity
// and go back out through tf_to_unity.
//
// Needs Depth Texture and Opaque Texture turned on in the URP asset, and the renderer's Depth
// Texture Mode set to After Opaques (TerraForge > Set up URP for TerraForge does both). The water
// draws after everything solid (Transparent-10), reads that picture and its depth, and writes no
// depth, the same way TerraForge draws it.
//
// TerraForgeWaterBody sets the body values each frame (waves follow the weather's wind);
// TerraForgeRipples sets tf_ripples; TerraForgeWeather sets the weather values.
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
        _WaveShape ("Steepness (x)", Vector) = (0.4, 0, 0, 0)
    }
    SubShader
    {
        Tags { "RenderType" = "Transparent" "Queue" = "Transparent-10" "RenderPipeline" = "UniversalPipeline" }

        Pass
        {
            Name "ForwardWater"
            Tags { "LightMode" = "UniversalForward" }
            ZWrite Off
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
            CBUFFER_END

            // Impact rings in TerraForge space: x, z, age (s), strength (0 = empty).
            float4 tf_ripples[16];

            #define TF_TAU 6.2831853
            #define RIPPLE_SPEED 0.9
            #define RIPPLE_LIFETIME 4.0
            #define RIPPLE_WAVELENGTH 0.35

            float4 body_wave(int i)
            {
                return i == 0 ? _Wave0 : (i == 1 ? _Wave1 : (i == 2 ? _Wave2 : _Wave3));
            }

            float2 noise_slope(float2 p)
            {
                float e = 0.05;
                float c = value_noise(p);
                return float2(value_noise(p + float2(e, 0.0)) - c, value_noise(p + float2(0.0, e)) - c) / e;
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

            Surface gerstner(float2 p, float t, float2 flow, float depth)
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
                    float a = w.z * damp;
                    float k = TF_TAU / max(w.w, 0.05);
                    float speed = _WaveSpeed[i] + dot(d, flow);
                    float theta = k * dot(d, p) - k * speed * t;
                    float s = sin(theta);
                    float c = cos(theta);
                    offset.x += d.x * q * a * c;
                    offset.z += d.y * q * a * c;
                    offset.y += a * s;
                    float ka = k * a;
                    n.x -= d.x * ka * c;
                    n.z -= d.y * ka * c;
                    n.y -= q * ka * s;
                    total += a;
                }
                Surface o;
                o.offset = offset;
                o.normal = normalize(n);
                o.crest = total > 1e-5 ? offset.y / total : 0.0;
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
                    float2 id = floor(q) + float2(layer * 17.0, 0.0);
                    float2 centre = float2(hash12(id), hash12(id + 5.3)) * 0.4 - 0.2;
                    float2 f = frac(q) - 0.5 - centre;
                    float phase = frac(t * 0.9 + hash12(id + 11.7));
                    float falls = step(hash12(id + 3.1), rain);
                    float radius = phase * 0.3;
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
                float3 normal : TEXCOORD1; // TerraForge space
                float2 flow : TEXCOORD2;
                float2 rest : TEXCOORD3;
                float crest : TEXCOORD4;
                float level : TEXCOORD5;
            };

            Varyings vs_water(Attributes v)
            {
                float t = time.x;
                float3 rest = tf_from_unity(TransformObjectToWorld(v.positionOS.xyz));
                Surface s = gerstner(rest.xz, t, v.flow, v.depth.x);
                float3 world = rest + s.offset;
                Varyings o;
                o.positionCS = TransformWorldToHClip(tf_to_unity(world));
                o.world = world;
                o.normal = s.normal;
                o.flow = v.flow;
                o.rest = rest.xz;
                o.crest = s.crest;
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
                float t = time.x;
                float3 cam = tf_camera_pos();
                float3 v = normalize(cam - i.world);
                float3 l = normalize(light_dir.xyz);
                float3 light = light_color.rgb * cloud_shadow(i.world);
                float wind_amt = saturate(wind.z / 10.0);
                float flow_speed = length(i.flow);

                float2 drift = wind.xy * t * (0.2 + 0.05 * wind.z);
                if (flow_speed > 1e-4) drift = i.flow * t;
                float2 detail = noise_slope(i.rest * 0.7 - drift * 0.7) * 0.6
                    + noise_slope(i.rest * 1.9 + float2(drift.y, -drift.x) * 0.9 - drift * 1.6) * 0.4;
                float detail_strength = 0.03 + 0.25 * wind_amt + 0.08 * min(flow_speed, 3.0);

                float ripple_amount = _Params.w;
                Rings hits = impact_rings(i.rest);
                Rings rain = rain_rings(i.rest, t, precip.x);
                float2 slope = detail * detail_strength + (hits.slope + rain.slope) * ripple_amount;
                float3 n = normalize(i.normal + float3(-slope.x, 0.0, -slope.y));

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
                float breakup = value_noise(i.rest * 2.5 + drift * 0.3 + float2(t * 0.15, 0.0));
                float bands = 0.5 + 0.5 * sin(vertical / foam_w * 12.0 - t * 1.5);
                float caps = smoothstep(0.6, 1.0, i.crest) * smoothstep(5.0, 12.0, wind.z) * breakup;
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
                    float top = i.crest + (value_noise(i.rest * 1.3 + drift) - 0.5) * 0.5;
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
