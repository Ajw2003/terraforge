// TerraForge plants and objects: low-poly vertex colours lit the way TerraForge lights plants
// (export-notes.md, "Plants (foliage) in Unity", sections 4 and 5: tf_foliage's sway.wgsl and
// tf_render's foliage.wgsl), with fog, wet and snow from the weather, and wind sway.
// All weather maths runs in TerraForge space: Unity positions are flipped with tf = (-x, y, z).
//
// Per plant (instanced, set by TerraForgePlants): _PlantData = (phase, shade, 0, 0).
// Per kind: _Stiffness (wind speed in m/s at which the top leans half of its furthest),
// _FadeDistance (m, 0 = never), _PlantHeight (the mesh's height: bend runs 0 at the root to 1 there).
// Objects use the same look with _Sway = 0.
Shader "TerraForge/Plants"
{
    Properties
    {
        _BaseColor ("Colour (multiplies the vertex colours)", Color) = (1, 1, 1, 1)
        _Sway ("Sway (0 = still, for rocks and buildings)", Range(0, 2)) = 1
        _Stiffness ("Wind it bends at (m/s)", Float) = 6
        _FadeDistance ("Fade distance in metres (0 = never)", Float) = 0
        _PlantHeight ("Plant height in metres (the top bends most)", Float) = 1
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" "RenderPipeline" = "UniversalPipeline" "Queue" = "Geometry" }
        HLSLINCLUDE
            #pragma multi_compile_instancing
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            // From the weather runtime: globals (light_dir, light_color, sky_zenith, sky_horizon, fog_color,
            // fog, wind, precip, time, ...) and wind_at, fog_amount, value_noise, cloud_shadow.
            #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
            #include "Packages/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeLook.hlsl"

            CBUFFER_START(UnityPerMaterial)
                float4 _BaseColor;
                float _Sway;
                float _Stiffness;
                float _FadeDistance;
                float _PlantHeight;
            CBUFFER_END

            UNITY_INSTANCING_BUFFER_START(TerraForgePlantProps)
                UNITY_DEFINE_INSTANCED_PROP(float4, _PlantData)
            UNITY_INSTANCING_BUFFER_END(TerraForgePlantProps)

            // (phase, shade). Objects are not instanced: no phase, shade 1.
            float2 PlantData()
            {
            #if defined(UNITY_INSTANCING_ENABLED)
                return UNITY_ACCESS_INSTANCED_PROP(TerraForgePlantProps, _PlantData).xy;
            #else
                return float2(0.0, 1.0);
            #endif
            }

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
                float bend : TEXCOORD2;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            // TerraForge's sway_offset (sway.wgsl), in TerraForge space. MAX_LEAN = 0.5.
            float3 sway_offset(float3 root, float height, float bend, float stiffness, float phase)
            {
                float3 w = wind_at(root);
                float speed = length(w);
                float3 dir = w / max(speed, 0.0001);
                float wet = precip.z;
                float snow = precip.w;
                float lean = 0.5 * speed / (speed + stiffness) * (1.0 - 0.5 * snow);
                float t = time.x;
                float freq = 0.8 + 6.0 / (stiffness + 2.0);
                float wave = sin(t * freq + phase + dot(root.xz, wind.xy) * 0.35);
                float flutter = wave * (0.25 + 0.5 * wind.w) * lean;
                float across = sin(t * freq * 1.3 + phase * 2.0) * 0.3 * flutter;
                float2 side = float2(-dir.z, dir.x);
                float k = bend * bend * max(height, 0.0);
                float2 push = (dir.xz * (lean + flutter) + side * across) * k;
                float soft = 4.0 / (stiffness + 4.0);
                float droop = (0.12 * wet + 0.25 * snow) * soft * k;
                float drop = dot(push, push) / max(2.0 * height, 0.01) + droop;
                return float3(push.x, -drop, push.y);
            }

            Varyings vert(Attributes v)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_TRANSFER_INSTANCE_ID(v, o);
                float2 pd = PlantData();

                float3 rootU = TransformObjectToWorld(float3(0, 0, 0));
                // Small plants shrink away in the distance (TerraForge's fade).
                float size = 1.0;
                if (_FadeDistance > 0.0)
                {
                    float d = distance(_WorldSpaceCameraPos.xz, rootU.xz);
                    size = 1.0 - smoothstep(_FadeDistance * 0.75, _FadeDistance, d);
                }
                float3 worldU = TransformObjectToWorld(v.positionOS.xyz * size);
                float3 rootTF = tf_from_unity(rootU);
                float3 worldTF = tf_from_unity(worldU);
                float bend = saturate(v.positionOS.y / max(_PlantHeight, 0.01));
                float3 local = worldTF - rootTF;
                worldTF += sway_offset(rootTF, local.y, bend, max(_Stiffness, 0.1), pd.x) * _Sway;

                o.worldTF = worldTF;
                o.normalTF = tf_from_unity(TransformObjectToWorldNormal(v.normalOS));
                o.positionCS = TransformWorldToHClip(tf_to_unity(worldTF));
                o.bend = bend;
                o.color = v.color * _BaseColor * pd.y;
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
            // TerraForge's plant_color (foliage.wgsl).
            half4 frag(Varyings i, bool front : SV_IsFrontFace) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(i);
                float3 n = normalize(i.normalTF) * (front ? 1.0 : -1.0);
                float3 cam = tf_camera_pos();
                float wet = precip.z;
                float snowCover = precip.w;

                float3 albedo = i.color.rgb * (1.0 - 0.35 * wet);
                float top = smoothstep(0.35, 0.85, n.y);
                float blotch = value_noise(i.worldTF.xz * 0.9 + i.worldTF.y * 0.7);
                float amount = snowCover * (top * 1.1 + i.bend * 0.35);
                float snowy = smoothstep(blotch - 0.08, blotch + 0.08, amount);
                albedo = lerp(albedo, float3(0.90, 0.92, 0.95), snowy);

                float3 l = normalize(light_dir.xyz);
                float3 light = light_color.rgb * cloud_shadow(i.worldTF);
                float diffuse = max(dot(n, l), 0.0);
                float through = max(dot(-n, l), 0.0) * 0.35 * (1.0 - snowy);
                float3 ambient = lerp(sky_horizon.rgb, sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
                float3 col = albedo * (light * (diffuse + through) + ambient);
                if (tf_look_on()) col = tf_look_light_surface(albedo, n, i.worldTF, 0.2, through);

                float3 view = normalize(cam - i.worldTF);
                float shine = pow(max(dot(reflect(-l, n), view), 0.0), 24.0);
                col += light * shine * wet * 0.3 * (1.0 - snowy);

                col = lerp(col, fog_color.rgb, fog_amount(cam, i.worldTF));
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
