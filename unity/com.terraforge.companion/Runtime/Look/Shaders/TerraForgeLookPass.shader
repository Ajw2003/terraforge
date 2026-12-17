// Drawn over the camera's picture by the TerraForge Look renderer feature (TerraForgeLookFeature.cs)
// when a TerraForgeLook in the scene has outlines, hatching, paper or grain switched on.
// Reads the camera's depth texture (the feature asks URP for it).
Shader "Hidden/TerraForge/Look"
{
    SubShader
    {
        Tags { "RenderType" = "Opaque" "RenderPipeline" = "UniversalPipeline" }
        ZTest Always ZWrite Off Cull Off

        Pass
        {
            Name "TerraForgeLook"

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.core/Runtime/Utilities/Blit.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareDepthTexture.hlsl"
            #include "Packages/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
            #include "Packages/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeLook.hlsl"

            // The picture size in pixels, with URP's render scale.
            float2 tf_look_size() { return _ScaledScreenParams.xy; }

            float3 tf_look_load_color(int2 px)
            {
                int2 p = clamp(px, int2(0, 0), int2(tf_look_size()) - 1);
                return LOAD_TEXTURE2D_X(_BlitTexture, p).rgb;
            }

            float tf_look_load_depth(int2 px)
            {
                int2 p = clamp(px, int2(0, 0), int2(tf_look_size()) - 1);
                return LoadSceneDepth(uint2(p));
            }

            float tf_look_eye_depth(float raw) { return LinearEyeDepth(raw, _ZBufferParams); }

            bool tf_look_is_sky(float raw)
            {
            #if UNITY_REVERSED_Z
                return raw <= 0.0;
            #else
                return raw >= 1.0;
            #endif
            }

            #include "Packages/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeLookPass.hlsl"

            half4 frag(Varyings input) : SV_Target
            {
                UNITY_SETUP_STEREO_EYE_INDEX_POST_VERTEX(input);
                int2 px = int2(input.positionCS.xy);
                return half4(tf_look_pass(px, tf_look_size().y), 1.0);
            }
            ENDHLSL
        }
    }
    Fallback Off
}
