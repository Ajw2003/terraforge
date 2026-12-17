// Rain and snow: each drop or flake is one quad made in the vertex shader, in a box that
// follows the camera. Nothing is stored; when the clock stops they hang still.
// Drawn by TerraForgeWeather with Graphics.RenderPrimitives (6 vertices per drop).
// Port of vs_precip and fs_precip (export-notes.md, section 8).
Shader "Hidden/TerraForge/Precipitation"
{
    SubShader
    {
        Tags { "Queue" = "Transparent" "RenderType" = "Transparent" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }
        Blend SrcAlpha OneMinusSrcAlpha
        ZWrite Off
        ZTest LEqual
        // The (-x, y, z) flip mirrors each quad, so draw both sides.
        Cull Off

        Pass
        {
            Name "Precipitation"
            Tags { "LightMode" = "UniversalForward" }

            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.5
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "TerraForgeWeather.hlsl"

            #define PRECIP_BOX 36.0

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float alpha : TEXCOORD1;
                float is_snow : TEXCOORD2;
            };

            static const float2 corners[6] =
            {
                float2(-1.0, 0.0), float2(1.0, 0.0), float2(-1.0, 1.0),
                float2(-1.0, 1.0), float2(1.0, 0.0), float2(1.0, 1.0),
            };

            Varyings vert(uint v : SV_VertexID, uint i : SV_InstanceID)
            {
                uint rain_count = (uint)time.y;
                bool is_snow = i >= rain_count;
                float id = (float)i;
                float3 seed = float3(hash11(id + 0.1), hash11(id + 7.3), hash11(id + 13.7));
                float t = time.x;
                float3 cam = tf_camera_pos();

                float fall = 9.0;
                float carried = 0.6;
                if (is_snow)
                {
                    fall = 1.1 + seed.x * 0.5;
                    carried = 0.9;
                }
                float3 w = wind_at(cam) * carried;
                float3 vel = float3(w.x, -fall, w.z);
                float3 p = seed * PRECIP_BOX + vel * t;
                if (is_snow)
                {
                    p.x += sin(t * 1.3 + seed.y * 40.0) * 0.4;
                    p.z += cos(t * 1.1 + seed.z * 40.0) * 0.4;
                }
                float3 local = (frac((p - cam) / PRECIP_BOX) - 0.5) * PRECIP_BOX;
                float3 centre = cam + local;

                // Corner of the quad: x across (-1..1), y along (0..1).
                float2 c = corners[v % 6];
                float3 to_cam = normalize(cam - centre);
                float3 world;
                if (is_snow)
                {
                    float3 right = normalize(cross(to_cam, float3(0.0, 1.0, 0.0)));
                    float3 up = cross(right, to_cam);
                    world = centre + (right * c.x + up * (c.y * 2.0 - 1.0)) * 0.035;
                }
                else
                {
                    // A thin streak along the direction the drop falls.
                    float3 along = normalize(vel);
                    float3 side = normalize(cross(along, to_cam));
                    world = centre + side * c.x * 0.012 - along * c.y * 0.7;
                }

                Varyings o;
                o.positionCS = TransformWorldToHClip(tf_to_unity(world));
                o.uv = float2(c.x, c.y * 2.0 - 1.0);
                float edge_fade = 1.0 - smoothstep(PRECIP_BOX * 0.3, PRECIP_BOX * 0.5, length(local));
                o.alpha = (is_snow ? 0.85 : 0.22) * edge_fade;
                o.is_snow = is_snow ? 1.0 : 0.0;
                return o;
            }

            float4 frag(Varyings i) : SV_Target
            {
                float a = i.alpha;
                if (i.is_snow > 0.5)
                {
                    // Round flakes.
                    a *= 1.0 - smoothstep(0.6, 1.0, length(i.uv));
                }
                else
                {
                    a *= 1.0 - abs(i.uv.x);
                }
                float brightness = 0.25 + 0.75 * sun_dir.w;
                float3 col = lerp(sky_horizon.rgb, float3(0.95, 0.95, 0.95), 0.6) * brightness;
                return float4(col, a);
            }
            ENDHLSL
        }
    }
    Fallback Off
}
