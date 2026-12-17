//! Unity URP output: a `.shader` file with the same surface function as the
//! TerraForge preview, lit by URP's own Lit lighting (`UniversalFragmentPBR`),
//! plus the shadow and depth passes URP needs.

use crate::codegen::{self, CodegenError, HLSL_HELPERS, ImageSlot, Lang, UnitySetting};
use crate::image::linear_to_srgb;
use crate::material::{Lighting, Material, SurfaceMode};
use crate::nodes::ImageUse;
use std::fmt::Write;

/// The Unity shader name, as shown in the material's Shader menu.
pub fn shader_name(material: &Material) -> String {
    let clean: String = material
        .name
        .chars()
        .filter(|c| !matches!(c, '"' | '\\' | '\n' | '\r'))
        .collect();
    // Own folder, so a material called "Ground" or "Sky" never clashes with
    // the companion package's TerraForge/Ground and TerraForge/Sky shaders.
    format!("TerraForge/Materials/{}", clean.trim())
}

fn quote(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '"' | '\\' | '\n' | '\r'))
        .collect()
}

/// The whole `.shader` file.
pub fn urp_shader(material: &Material) -> Result<String, CodegenError> {
    let g = codegen::generate(material, Lang::Hlsl)?;
    let mut props = String::new();
    let mut cbuffer = String::new();
    let mut textures = String::new();
    for ImageSlot {
        property,
        label,
        usage,
        ..
    } in &g.images
    {
        // Tiling lives in the graph (Texture position node), so Unity's own
        // tiling fields are hidden.
        let (attr, default) = match usage {
            ImageUse::NormalMap => ("[Normal][NoScaleOffset] ", "bump"),
            ImageUse::Colour | ImageUse::Data => ("[NoScaleOffset] ", "white"),
        };
        writeln!(
            props,
            "        {attr}{property} (\"{}\", 2D) = \"{default}\" {{}}",
            quote(label)
        )
        .unwrap();
        writeln!(
            textures,
            "        TEXTURE2D({property}); SAMPLER(sampler{property});"
        )
        .unwrap();
    }
    for s in &g.settings {
        match s {
            UnitySetting::Number {
                property,
                label,
                value,
            } => {
                writeln!(
                    props,
                    "        {property} (\"{}\", Float) = {}",
                    quote(label),
                    num(*value)
                )
                .unwrap();
                writeln!(cbuffer, "            float {property};").unwrap();
            }
            UnitySetting::Colour {
                property,
                label,
                rgb,
            } => {
                // Unity reads colour defaults as sRGB and turns them into
                // linear itself in a Linear colour space project.
                let c = rgb.map(linear_to_srgb);
                writeln!(
                    props,
                    "        {property} (\"{}\", Color) = ({}, {}, {}, 1)",
                    quote(label),
                    num(c[0]),
                    num(c[1]),
                    num(c[2])
                )
                .unwrap();
                writeln!(cbuffer, "            float4 {property};").unwrap();
            }
        }
    }
    let cutout = material.surface == SurfaceMode::CutOut;
    if cutout {
        writeln!(
            props,
            "        _Cutoff (\"Cut-out level\", Range(0, 1)) = {}",
            num(material.cutout_level.clamp(0.0, 1.0))
        )
        .unwrap();
    }
    // Always present so every pass shares one UnityPerMaterial (SRP batcher).
    writeln!(cbuffer, "            float _Cutoff;").unwrap();
    // Objects exported from TerraForge have no texture coordinates; ticking
    // this gives them the same box projection as TerraForge's 3D view.
    props.push_str(
        "        [Toggle(_TF_BOX_UV)] _TFBoxUV (\"Box-projected texture coordinates (TerraForge objects)\", Float) = 0\n",
    );
    writeln!(cbuffer, "            float _TFBoxUV;").unwrap();

    let (render_type, queue) = match material.surface {
        SurfaceMode::Solid => ("Opaque", "Geometry"),
        SurfaceMode::SeeThrough => ("Transparent", "Transparent"),
        SurfaceMode::CutOut => ("TransparentCutout", "AlphaTest"),
    };
    let see_through = material.surface == SurfaceMode::SeeThrough;
    let (blend, zwrite) = if see_through {
        ("Blend SrcAlpha OneMinusSrcAlpha", "ZWrite Off")
    } else {
        ("Blend One Zero", "ZWrite On")
    };
    let cull = if material.two_sided {
        "Cull Off"
    } else {
        "Cull Back"
    };
    let clip = if cutout {
        "                clip(m.opacity - _Cutoff);\n"
    } else {
        ""
    };
    let alpha = if see_through {
        "saturate(m.opacity)"
    } else {
        "1.0"
    };
    let flip_back = if material.two_sided {
        "                normalWS = IS_FRONT_VFACE(face, true, false) ? normalWS : -normalWS;\n"
    } else {
        ""
    };
    let clip_pass_frag = if cutout {
        "                float3 normalWS = normalize(i.normalWS);\n                TFSurface m = tf_material_surface(tf_surface_in(TF_UV(i), i.positionWS, normalWS, i.color.rgb));\n                clip(m.opacity - _Cutoff);\n"
    } else {
        ""
    };

    let shade = match material.lighting {
        Lighting::Lit => "                half4 color = UniversalFragmentPBR(inputData, surface);",
        // The graph did its own light: show its colour as it is.
        Lighting::Painted => {
            "                half4 color = half4(surface.albedo + surface.emission, 1.0);"
        }
    };
    let mut helpers = HLSL_HELPERS.to_string();
    if codegen::uses_painted_nodes(material) {
        helpers.push_str(tf_look::STYLISE_HLSL);
    }

    let mut out = String::new();
    write!(
        out,
        r#"// Made by TerraForge from the material "{name}".
// Change it in TerraForge and export again: edits made here are replaced on the next export.
// Needs Unity's Universal Render Pipeline (URP) and a Linear colour space project.
Shader "{shader}"
{{
    Properties
    {{
{props}    }}

    SubShader
    {{
        Tags {{ "RenderType" = "{render_type}" "Queue" = "{queue}" "RenderPipeline" = "UniversalPipeline" "UniversalMaterialType" = "Lit" "IgnoreProjector" = "True" }}
        LOD 300

        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

        CBUFFER_START(UnityPerMaterial)
{cbuffer}        CBUFFER_END

{textures}{helpers}
        TFSurfaceIn tf_surface_in(float2 uvUnity, float3 positionWS, float3 normalWS, float3 color)
        {{
            TFSurfaceIn s;
            s.uv = float2(uvUnity.x, 1.0 - uvUnity.y);
            s.world_pos = tf_space(positionWS);
            s.world_normal = tf_space(normalWS);
            s.view_dir = tf_space(GetWorldSpaceNormalizeViewDir(positionWS));
            s.vertex_color = color;
            s.time = _Time.y;
            // The main light (URP's Input.hlsl). The lit pass adds its shadow.
            s.light_dir = tf_space(_MainLightPosition.xyz);
            s.light_color = _MainLightColor.rgb;
            return s;
        }}

        // Box-projected texture coordinates, for meshes without their own
        // (objects exported from TerraForge). Each point uses the side of a box
        // its surface faces most, in the object's own space; pictures repeat once
        // per metre. Keep in step with tf_box_uv in tf_render's object_material.wgsl.
        struct TFBoxUV
        {{
            float2 uv;
            float3 tangentOS;
            float3 bitangentOS;
        }};

        TFBoxUV tf_box_uv(float3 positionOS, float3 normalOS)
        {{
            float3 p = float3(-positionOS.x, positionOS.y, positionOS.z);
            float3 n = float3(-normalOS.x, normalOS.y, normalOS.z);
            float3 a = abs(n);
            float2 uv;
            float3 t;
            float3 b;
            if (a.y >= a.x && a.y >= a.z)
            {{
                float s = n.y >= 0.0 ? 1.0 : -1.0;
                uv = float2(p.x, p.z * s);
                t = float3(1.0, 0.0, 0.0);
                b = float3(0.0, 0.0, -s);
            }}
            else if (a.x >= a.z)
            {{
                float s = n.x >= 0.0 ? 1.0 : -1.0;
                uv = float2(-p.z * s, -p.y);
                t = float3(0.0, 0.0, -s);
                b = float3(0.0, 1.0, 0.0);
            }}
            else
            {{
                float s = n.z >= 0.0 ? 1.0 : -1.0;
                uv = float2(p.x * s, -p.y);
                t = float3(s, 0.0, 0.0);
                b = float3(0.0, 1.0, 0.0);
            }}
            TFBoxUV o;
            o.uv = float2(uv.x, 1.0 - uv.y); // as a mesh's own Unity coordinates would be
            o.tangentOS = float3(-t.x, t.y, t.z);
            o.bitangentOS = float3(-b.x, b.y, b.z);
            return o;
        }}

        #if defined(_TF_BOX_UV)
            #define TF_UV(i) tf_box_uv(i.positionOS, i.normalOS).uv
        #else
            #define TF_UV(i) i.uv
        #endif

{function}        ENDHLSL

        Pass
        {{
            Name "ForwardLit"
            Tags {{ "LightMode" = "UniversalForward" }}
            {blend}
            {zwrite}
            {cull}

            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex vert
            #pragma fragment frag
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile _ _ADDITIONAL_LIGHTS_VERTEX _ADDITIONAL_LIGHTS
            #pragma multi_compile_fragment _ _ADDITIONAL_LIGHT_SHADOWS
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile_fragment _ _SCREEN_SPACE_OCCLUSION
            #pragma multi_compile _ _FORWARD_PLUS _CLUSTER_LIGHT_LOOP
            #pragma multi_compile_fog
            #pragma multi_compile_instancing
            #pragma shader_feature_local _TF_BOX_UV
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"

            struct Attributes
            {{
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 tangentOS : TANGENT;
                float2 uv : TEXCOORD0;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            }};

            struct Varyings
            {{
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
                float3 normalWS : TEXCOORD2;
                float4 tangentWS : TEXCOORD3;
                float4 color : TEXCOORD4;
                float fogFactor : TEXCOORD5;
                float3 positionOS : TEXCOORD6;
                float3 normalOS : TEXCOORD7;
                UNITY_VERTEX_INPUT_INSTANCE_ID
                UNITY_VERTEX_OUTPUT_STEREO
            }};

            Varyings vert(Attributes v)
            {{
                Varyings o = (Varyings)0;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_TRANSFER_INSTANCE_ID(v, o);
                UNITY_INITIALIZE_VERTEX_OUTPUT_STEREO(o);
                VertexPositionInputs p = GetVertexPositionInputs(v.positionOS.xyz);
                VertexNormalInputs n = GetVertexNormalInputs(v.normalOS, v.tangentOS);
                o.positionCS = p.positionCS;
                o.positionWS = p.positionWS;
                o.normalWS = n.normalWS;
                o.tangentWS = float4(n.tangentWS, v.tangentOS.w * GetOddNegativeScale());
                o.uv = v.uv;
                o.positionOS = v.positionOS.xyz;
                o.normalOS = v.normalOS;
                o.color = v.color;
                o.fogFactor = ComputeFogFactor(p.positionCS.z);
                return o;
            }}

            half4 frag(Varyings i, FRONT_FACE_TYPE face : FRONT_FACE_SEMANTIC) : SV_Target
            {{
                UNITY_SETUP_INSTANCE_ID(i);
                UNITY_SETUP_STEREO_EYE_INDEX_POST_VERTEX(i);
                float3 normalWS = normalize(i.normalWS);
{flip_back}                TFSurfaceIn s = tf_surface_in(TF_UV(i), i.positionWS, normalWS, i.color.rgb);
                s.light_color *= MainLightRealtimeShadow(TransformWorldToShadowCoord(i.positionWS));
                TFSurface m = tf_material_surface(s);
{clip}
            #if defined(_TF_BOX_UV)
                TFBoxUV box = tf_box_uv(i.positionOS, i.normalOS);
                float3 tangentWS = TransformObjectToWorldDir(box.tangentOS);
                float3 bitangentWS = TransformObjectToWorldDir(box.bitangentOS);
                tangentWS = normalize(tangentWS - normalWS * dot(tangentWS, normalWS));
                bitangentWS = normalize(bitangentWS - normalWS * dot(bitangentWS, normalWS));
                float3x3 tangentToWorld = float3x3(tangentWS, bitangentWS, normalWS);
            #else
                float3 bitangentWS = i.tangentWS.w * cross(normalWS, i.tangentWS.xyz);
                float3x3 tangentToWorld = float3x3(i.tangentWS.xyz, bitangentWS, normalWS);
            #endif
                float3 n = NormalizeNormalPerPixel(TransformTangentToWorld(m.normal, tangentToWorld));

                InputData inputData = (InputData)0;
                inputData.positionWS = i.positionWS;
                inputData.positionCS = i.positionCS;
                inputData.normalWS = n;
                inputData.viewDirectionWS = GetWorldSpaceNormalizeViewDir(i.positionWS);
                inputData.shadowCoord = TransformWorldToShadowCoord(i.positionWS);
                inputData.fogCoord = i.fogFactor;
                inputData.bakedGI = SampleSH(n);
                inputData.normalizedScreenSpaceUV = GetNormalizedScreenSpaceUV(i.positionCS);
                inputData.shadowMask = half4(1, 1, 1, 1);

                SurfaceData surface = (SurfaceData)0;
                surface.albedo = m.base_color;
                surface.metallic = saturate(m.metallic);
                surface.specular = half3(0, 0, 0);
                surface.smoothness = 1.0 - saturate(m.roughness);
                surface.normalTS = m.normal;
                surface.emission = m.emissive;
                surface.occlusion = 1.0;
                surface.alpha = {alpha};

{shade}
                color.rgb = MixFog(color.rgb, inputData.fogCoord);
                color.a = {alpha};
                return color;
            }}
            ENDHLSL
        }}

        Pass
        {{
            Name "ShadowCaster"
            Tags {{ "LightMode" = "ShadowCaster" }}
            ZWrite On
            ZTest LEqual
            ColorMask 0
            {cull}

            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex shadowVert
            #pragma fragment shadowFrag
            #pragma multi_compile_vertex _ _CASTING_PUNCTUAL_LIGHT_SHADOW
            #pragma multi_compile_instancing
            #pragma shader_feature_local _TF_BOX_UV
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Shadows.hlsl"

            float3 _LightDirection;
            float3 _LightPosition;

            struct Attributes
            {{
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            }};

            struct Varyings
            {{
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
                float3 normalWS : TEXCOORD2;
                float4 color : TEXCOORD3;
                float3 positionOS : TEXCOORD4;
                float3 normalOS : TEXCOORD5;
            }};

            Varyings shadowVert(Attributes v)
            {{
                Varyings o = (Varyings)0;
                UNITY_SETUP_INSTANCE_ID(v);
                float3 positionWS = TransformObjectToWorld(v.positionOS.xyz);
                float3 normalWS = TransformObjectToWorldNormal(v.normalOS);
            #if _CASTING_PUNCTUAL_LIGHT_SHADOW
                float3 lightDirectionWS = normalize(_LightPosition - positionWS);
            #else
                float3 lightDirectionWS = _LightDirection;
            #endif
                float4 positionCS = TransformWorldToHClip(ApplyShadowBias(positionWS, normalWS, lightDirectionWS));
            #if UNITY_REVERSED_Z
                positionCS.z = min(positionCS.z, UNITY_NEAR_CLIP_VALUE);
            #else
                positionCS.z = max(positionCS.z, UNITY_NEAR_CLIP_VALUE);
            #endif
                o.positionCS = positionCS;
                o.uv = v.uv;
                o.positionOS = v.positionOS.xyz;
                o.normalOS = v.normalOS;
                o.positionWS = positionWS;
                o.normalWS = normalWS;
                o.color = v.color;
                return o;
            }}

            half4 shadowFrag(Varyings i) : SV_Target
            {{
{clip_pass_frag}                return 0;
            }}
            ENDHLSL
        }}

        Pass
        {{
            Name "DepthOnly"
            Tags {{ "LightMode" = "DepthOnly" }}
            ZWrite On
            ColorMask R
            {cull}

            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex depthVert
            #pragma fragment depthFrag
            #pragma multi_compile_instancing
            #pragma shader_feature_local _TF_BOX_UV

            struct Attributes
            {{
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            }};

            struct Varyings
            {{
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
                float3 normalWS : TEXCOORD2;
                float4 color : TEXCOORD3;
                float3 positionOS : TEXCOORD4;
                float3 normalOS : TEXCOORD5;
            }};

            Varyings depthVert(Attributes v)
            {{
                Varyings o = (Varyings)0;
                UNITY_SETUP_INSTANCE_ID(v);
                o.positionWS = TransformObjectToWorld(v.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(v.normalOS);
                o.uv = v.uv;
                o.positionOS = v.positionOS.xyz;
                o.normalOS = v.normalOS;
                o.color = v.color;
                return o;
            }}

            half4 depthFrag(Varyings i) : SV_Target
            {{
{clip_pass_frag}                return half4(i.positionCS.z, 0, 0, 0);
            }}
            ENDHLSL
        }}

        Pass
        {{
            Name "DepthNormals"
            Tags {{ "LightMode" = "DepthNormals" }}
            ZWrite On
            {cull}

            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex depthVert
            #pragma fragment normalsFrag
            #pragma multi_compile_fragment _ _GBUFFER_NORMALS_OCT
            #pragma multi_compile_instancing
            #pragma shader_feature_local _TF_BOX_UV

            struct Attributes
            {{
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                float4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            }};

            struct Varyings
            {{
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
                float3 normalWS : TEXCOORD2;
                float4 color : TEXCOORD3;
                float3 positionOS : TEXCOORD4;
                float3 normalOS : TEXCOORD5;
            }};

            Varyings depthVert(Attributes v)
            {{
                Varyings o = (Varyings)0;
                UNITY_SETUP_INSTANCE_ID(v);
                o.positionWS = TransformObjectToWorld(v.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(v.normalOS);
                o.uv = v.uv;
                o.positionOS = v.positionOS.xyz;
                o.normalOS = v.normalOS;
                o.color = v.color;
                return o;
            }}

            half4 normalsFrag(Varyings i) : SV_Target
            {{
{clip_pass_frag}                float3 nWS = NormalizeNormalPerPixel(i.normalWS);
            #if defined(_GBUFFER_NORMALS_OCT)
                float2 octNormalWS = PackNormalOctQuadEncode(nWS);
                float2 remappedOctNormalWS = saturate(octNormalWS * 0.5 + 0.5);
                return half4(PackFloat2To888(remappedOctNormalWS), 0.0);
            #else
                return half4(nWS, 0.0);
            #endif
            }}
            ENDHLSL
        }}
    }}
    FallBack "Hidden/Universal Render Pipeline/FallbackError"
}}
"#,
        name = quote(&material.name),
        shader = shader_name(material),
        helpers = indent(&helpers, 8),
        function = indent(&g.function, 8),
    )
    .unwrap();
    Ok(out)
}

fn num(x: f32) -> String {
    let x = if x.is_finite() { x } else { 0.0 };
    let s = format!("{x:?}");
    if s.contains('.') || s.contains('e') {
        s
    } else {
        format!("{s}.0")
    }
}

fn indent(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    text.lines()
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}
