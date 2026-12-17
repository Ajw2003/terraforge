// TerraForge plants and objects: low-poly vertex colours lit the way TerraForge lights them
// (export-notes.md section 7), with fog, wet and snow from the weather, and wind sway.
// All weather maths runs in TerraForge space: Unity positions are flipped with tf = (-x, y, z).
Shader "TerraForge/Plants"
{
    Properties
    {
        _BaseColor ("Colour (multiplies the vertex colours)", Color) = (1, 1, 1, 1)
        _Sway ("Sway (0 = still, for rocks and buildings)", Range(0, 2)) = 1
        _Stiffness ("Stiffness (2 = bends half as much)", Float) = 1
        _PlantHeight ("Plant height in metres (the tip bends most)", Float) = 1
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" "RenderPipeline" = "UniversalPipeline" "Queue" = "Geometry" }
        HLSLINCLUDE
            #pragma multi_compile_instancing
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            // From the weather runtime: globals (light_dir, light_color, sky_zenith, sky_horizon, fog_color,
            // fog, wind, precip, time, ...) and wind_at, fog_amount, apply_wet_and_snow, cloud_shadow.
            #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"

            CBUFFER_START(UnityPerMaterial)
                float4 _BaseColor;
                float _Sway;
                float _Stiffness;
                float _PlantHeight;
            CBUFFER_END

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 worldTF : TEXCOORD0;
                float3 normalTF : TEXCOORD1;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            float3 ToTF(float3 p) { return float3(-p.x, p.y, p.z); }
            float3 FromTF(float3 p) { return float3(-p.x, p.y, p.z); }

            Varyings vert(Attributes v)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_TRANSFER_INSTANCE_ID(v, o);

                float3 worldU = TransformObjectToWorld(v.positionOS.xyz);
                float3 rootU = TransformObjectToWorld(float3(0, 0, 0));
                float3 worldTF = ToTF(worldU);
                float3 rootTF = ToTF(rootU);

                // Sway: bend along the gusting wind, nothing at the root, most at the tip (curve h^2),
                // plus a small flutter. Only moves with the weather clock, so Reduce motion holds it still.
                float h = saturate((worldU.y - rootU.y) / max(_PlantHeight, 0.05));
                float3 w = wind_at(rootTF);
                float t = time.x;
                float flutter = sin(t * 3.1 + rootTF.x * 0.7 + rootTF.z * 0.9) * 0.15;
                float3 bend = w * (0.02 * _Sway / max(_Stiffness, 0.05)) * (1.0 + flutter);
                worldTF += float3(bend.x, 0, bend.z) * h * h;
                worldTF.y -= length(bend.xz) * h * h * 0.3;   // a bent stem is a little shorter

                o.worldTF = worldTF;
                o.normalTF = ToTF(TransformObjectToWorldNormal(v.normalOS));
                o.positionCS = TransformWorldToHClip(FromTF(worldTF));
                o.color = v.color * _BaseColor;
                return o;
            }

        ENDHLSL

        Pass
        {
            Name "TerraForgePlants"
            Tags { "LightMode" = "UniversalForward" }
            Cull Off

            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            half4 frag(Varyings i, bool front : SV_IsFrontFace) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(i);
                float3 n = normalize(i.normalTF) * (front ? 1.0 : -1.0);
                float3 l = normalize(light_dir.xyz);
                float3 cam = ToTF(_WorldSpaceCameraPos);

                float3 albedo = apply_wet_and_snow(i.color.rgb, n, i.worldTF);
                float3 light = light_color.xyz * cloud_shadow(i.worldTF);
                float3 ambient = lerp(sky_horizon.xyz, sky_zenith.xyz, 0.5 + 0.5 * n.y) * 0.45;
                float3 col = albedo * (light * max(dot(n, l), 0.0) + ambient);
                float3 view = normalize(cam - i.worldTF);
                col += light * pow(max(dot(reflect(-l, n), view), 0.0), 40.0) * precip.z * 0.35;
                col = lerp(col, fog_color.xyz, fog_amount(cam, i.worldTF));
                return half4(col, 1);
            }
            ENDHLSL
        }

        // Lets the plants show when the URP Renderer draws depth first (Depth Priming).
        Pass
        {
            Name "DepthOnly"
            Tags { "LightMode" = "DepthOnly" }
            Cull Off
            ColorMask 0

            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment fragDepth
            half4 fragDepth(Varyings i) : SV_Target { return 0; }
            ENDHLSL
        }
    }
}
