// TerraForge's sky as a Unity skybox: gradient, drifting clouds, stars, sun, moon and haze.
// TerraForgeWeather sets it as RenderSettings.skybox. Port of sky_color (export-notes.md, section 5).
Shader "TerraForge/Sky"
{
    Properties { }
    SubShader
    {
        Tags { "Queue" = "Background" "RenderType" = "Background" "PreviewType" = "Skybox" "RenderPipeline" = "UniversalPipeline" }
        Cull Off
        ZWrite Off

        Pass
        {
            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "TerraForgeWeather.hlsl"

            struct Attributes { float4 positionOS : POSITION; };
            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 dir : TEXCOORD0;
            };

            Varyings vert(Attributes v)
            {
                Varyings o;
                o.positionCS = TransformObjectToHClip(v.positionOS.xyz);
                // A skybox mesh sits around the camera, so its vertex is the view direction.
                o.dir = v.positionOS.xyz;
                return o;
            }

            float4 frag(Varyings i) : SV_Target
            {
                float3 dir = tf_from_unity(normalize(i.dir));
                return float4(sky_color(dir, tf_camera_pos()), 1.0);
            }
            ENDHLSL
        }
    }
    Fallback Off
}
