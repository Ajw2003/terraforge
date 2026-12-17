// TerraForge's ground: the colour from the paint layers, made wet or snowy by the weather,
// lit by the sun or moon under the clouds, with TerraForge's fog (export-notes.md, section 7),
// and the scene look when a TerraForgeLook is on ("Painted and stylised looks").
// The importer sets it as the Unity Terrain's material (materialTemplate, drawInstanced off).
Shader "TerraForge/Ground"
{
    Properties
    {
        [NoScaleOffset] _GroundColor ("Ground colour (linear, not sRGB)", 2D) = "white" {}
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" "Queue" = "Geometry-100" "RenderPipeline" = "UniversalPipeline" "TerrainCompatible" = "True" }

        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
        #include "TerraForgeWeather.hlsl"
        #include "Packages/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeLook.hlsl"

        TEXTURE2D(_GroundColor);
        SAMPLER(sampler_GroundColor);
        CBUFFER_START(UnityPerMaterial)
        CBUFFER_END
        ENDHLSL

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }

            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                float2 uv : TEXCOORD2;
            };

            Varyings vert(Attributes v)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(v.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(v.normalOS);
                o.uv = v.uv;
                return o;
            }

            float4 frag(Varyings i) : SV_Target
            {
                float3 albedo = SAMPLE_TEXTURE2D(_GroundColor, sampler_GroundColor, i.uv).rgb;
                float3 world = tf_from_unity(i.positionWS);
                float3 n = normalize(tf_from_unity(i.normalWS));
                return float4(tf_shade_look(albedo, n, world, tf_camera_pos()), 1.0);
            }
            ENDHLSL
        }

        // So the ground shows with URP's depth priming and in the depth texture.
        Pass
        {
            Name "DepthOnly"
            Tags { "LightMode" = "DepthOnly" }
            ZWrite On
            ColorMask R

            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag

            struct Attributes { float4 positionOS : POSITION; };
            struct Varyings { float4 positionCS : SV_POSITION; };

            Varyings vert(Attributes v)
            {
                Varyings o;
                o.positionCS = TransformObjectToHClip(v.positionOS.xyz);
                return o;
            }

            half frag(Varyings i) : SV_Target { return 0; }
            ENDHLSL
        }
    }
    Fallback Off
}
