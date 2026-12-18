//! Painted and stylised looks: toon light, pen hatching, paper grain, ink
//! outlines and painted colour ramps.
//!
//! Two uses:
//! - The **scene look** ([`LookSettings`]): one setting for the whole scene
//!   (ground, plants, placed objects, characters, sky), with ready-made
//!   [`LookPreset`]s. The renderer lights surfaces with [`SCENE_WGSL`] and
//!   draws hatching, paper and outlines over the picture with
//!   [`post_shader`]. Unity does the same with the companion package's
//!   Look folder (export-notes.md, "Painted and stylised looks").
//! - **Material nodes** (tf_material): Toon steps, Hatching, Paper grain, Ink
//!   edge and Colour ramp call the helpers in [`STYLISE_WGSL`] and
//!   [`STYLISE_HLSL`].
//!
//! No windows or GPU here.

mod settings;
pub mod stylise;

pub use settings::{
    LookPreset, LookSettings, LookUniforms, ROCK_SKIPPING_CARD, ROCK_SKIPPING_INK, srgb,
};

/// Painted and ink helper functions (`tfl_toon`, `tfl_hatch`, `tfl_paper`,
/// `tfl_ramp3`, `tfl_ink_edge`, `tfl_light_amount`). Reads no uniforms.
pub const STYLISE_WGSL: &str = include_str!("stylise.wgsl");

/// The same helpers in HLSL, for Unity. This is the file in the companion
/// package, so there is one copy.
pub const STYLISE_HLSL: &str = include_str!(
    "../../../unity/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeStylise.hlsl"
);

/// The `Look` uniform struct (no binding).
pub const LOOK_STRUCT_WGSL: &str = include_str!("look.wgsl");

/// `look_on()` and `look_light(...)` for lit surfaces. Put after
/// tf_weather's WGSL, [`STYLISE_WGSL`] and [`LOOK_STRUCT_WGSL`], with
/// `var<uniform> look: Look` bound by the renderer.
pub const SCENE_WGSL: &str = include_str!("scene_light.wgsl");

const POST_WGSL: &str = include_str!("post.wgsl");

/// The whole shader drawn over the finished picture (entry points `vs_post`
/// and `fs_post`). Group 0: scene uniforms (0), look (1), scene colour (2),
/// scene depth (3).
pub fn post_shader() -> String {
    format!("{STYLISE_WGSL}\n{LOOK_STRUCT_WGSL}\n{POST_WGSL}")
}

/// `look.json` for Unity: the settings plus the format name.
pub fn look_json(settings: &LookSettings) -> String {
    let mut value = serde_json::to_value(settings).expect("look settings serialise");
    if let serde_json::Value::Object(map) = &mut value {
        map.insert("format".into(), "terraforge.look".into());
        map.insert("version".into(), 1.into());
        map.insert("name".into(), settings.name().into());
    }
    serde_json::to_string_pretty(&value).expect("json")
}

/// Read `look.json` (extra fields such as `format` are ignored).
pub fn from_look_json(text: &str) -> Result<LookSettings, String> {
    serde_json::from_str(text).map_err(|e| format!("This is not a TerraForge look file: {e}"))
}

/// The Unity companion's `LookPresets.cs`, made from [`LookPreset`] so the
/// two never drift apart. A test checks the file in the package matches.
pub fn unity_presets_cs() -> String {
    let verbatim = |t: &str| format!("@\"{}\"", t.replace('"', "\"\""));
    let mut names = String::new();
    let mut labels = String::new();
    let mut helps = String::new();
    let mut jsons = String::new();
    for p in LookPreset::ALL {
        let id = format!("{p:?}");
        names += &format!("        {id},\n");
        labels += &format!(
            "                case LookPreset.{id}: return {};\n",
            verbatim(p.label())
        );
        helps += &format!(
            "                case LookPreset.{id}: return {};\n",
            verbatim(p.help())
        );
        let json = serde_json::to_string(&p.settings()).expect("json");
        jsons += &format!(
            "                case LookPreset.{id}: return {};\n",
            verbatim(&json)
        );
    }
    format!(
        "// Made by TerraForge from tf_look's LookPreset (crates/tf_look/src/settings.rs).\n\
         // A test in tf_look checks that this file still matches. After changing a preset, run\n\
         //   TF_UPDATE_UNITY=1 cargo test -p tf_look\n\
         // to write it again.\n\
         namespace TerraForge.Look\n\
         {{\n    \
         /// <summary>TerraForge's ready-made looks, the same as its Look panel.</summary>\n    \
         public enum LookPreset\n    {{\n{names}    }}\n\n    \
         public static class LookPresets\n    {{\n        \
         public static string Label(LookPreset preset)\n        {{\n            switch (preset)\n            {{\n{labels}                default: return preset.ToString();\n            }}\n        }}\n\n        \
         public static string Help(LookPreset preset)\n        {{\n            switch (preset)\n            {{\n{helps}                default: return \"\";\n            }}\n        }}\n\n        \
         /// <summary>A fresh copy of the preset's settings.</summary>\n        \
         public static LookSettings Settings(LookPreset preset) => LookSettings.FromJson(Json(preset));\n\n        \
         static string Json(LookPreset preset)\n        {{\n            switch (preset)\n            {{\n{jsons}                default: return \"{{}}\";\n            }}\n        }}\n    }}\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate(src: &str) {
        let module = naga::front::wgsl::parse_str(src).expect("WGSL parse error");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation error");
    }

    #[test]
    fn helpers_validate() {
        validate(STYLISE_WGSL);
    }

    #[test]
    fn post_shader_validates() {
        validate(&post_shader());
    }

    #[test]
    fn hlsl_has_every_helper() {
        for name in [
            "tfl_hash12",
            "tfl_vnoise",
            "tfl_light_amount",
            "tfl_toon",
            "tfl_line",
            "tfl_hatch",
            "tfl_paper",
            "tfl_ramp3",
            "tfl_ink_edge",
        ] {
            assert!(STYLISE_WGSL.contains(&format!("fn {name}(")), "{name}");
            assert!(STYLISE_HLSL.contains(&format!(" {name}(")), "{name}");
        }
        assert!(STYLISE_HLSL.contains("#ifndef TFL_STYLISE_INCLUDED"));
    }

    #[test]
    fn look_json_round_trip() {
        let s = LookPreset::Watercolour.settings();
        let text = look_json(&s);
        assert!(text.contains("\"format\": \"terraforge.look\""));
        assert!(text.contains("\"name\": \"Watercolour\""));
        assert!(from_look_json(&text).unwrap().same_as(&s));
        assert!(from_look_json("[1, 2]").is_err());
    }

    #[test]
    fn unity_presets_match() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../unity/com.terraforge.companion/Runtime/Look/LookPresets.cs"
        );
        let want = unity_presets_cs();
        if std::env::var_os("TF_UPDATE_UNITY").is_some() {
            std::fs::write(path, &want).expect("write LookPresets.cs");
        }
        let have = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            have == want,
            "LookPresets.cs is out of date: run TF_UPDATE_UNITY=1 cargo test -p tf_look"
        );
    }

    /// The Unity test project (unity/TestProject) has one look.json per
    /// preset, as TerraForge exports them. After changing a preset or the
    /// file, run `TF_UPDATE_UNITY=1 cargo test -p tf_look` to write them again.
    #[test]
    fn unity_test_project_looks_match() {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../unity/TestProject/Assets/TerraForgeSamples/Looks"
        );
        for p in LookPreset::ALL {
            let path = format!("{dir}/{p:?}.json");
            let want = look_json(&p.settings());
            if std::env::var_os("TF_UPDATE_UNITY").is_some() {
                std::fs::create_dir_all(dir).expect("make the Looks folder");
                std::fs::write(&path, &want).expect("write the look");
            }
            let have = std::fs::read_to_string(&path).unwrap_or_default();
            let ok = from_look_json(&have).is_ok_and(|s| s.same_as(&p.settings()));
            assert!(
                ok,
                "{path} is out of date: run TF_UPDATE_UNITY=1 cargo test -p tf_look"
            );
        }
    }

    /// The Unity look shaders (TerraForgeLook.hlsl, TerraForgeLookPass.hlsl)
    /// compile with glslang's HLSL reader when it is installed
    /// (`apt install glslang-tools`). Unity's own names are stubbed.
    #[test]
    fn unity_look_hlsl_compiles_with_glslang() {
        let Ok(probe) = std::process::Command::new("glslangValidator")
            .arg("--version")
            .output()
        else {
            eprintln!("glslangValidator not installed; skipped");
            return;
        };
        assert!(probe.status.success());
        let unity = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../unity/com.terraforge.companion"
        );
        let look_dir = format!("{unity}/Runtime/Look/Shaders");
        let weather = std::fs::read_to_string(format!(
            "{unity}/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
        ))
        .unwrap();
        let src = format!(
            "float4 _WorldSpaceCameraPos;\n\
             Texture2D<float4> _Color;\n\
             Texture2D<float> _Depth;\n\
             {weather}\n\
             #include \"TerraForgeLook.hlsl\"\n\
             float3 tf_look_load_color(int2 px) {{ return _Color.Load(int3(px, 0)).rgb; }}\n\
             float tf_look_load_depth(int2 px) {{ return _Depth.Load(int3(px, 0)); }}\n\
             float tf_look_eye_depth(float raw) {{ return 1.0 / max(raw, 0.0001); }}\n\
             bool tf_look_is_sky(float raw) {{ return raw <= 0.0; }}\n\
             #include \"TerraForgeLookPass.hlsl\"\n\
             float4 main(float4 p : SV_Position) : SV_Target\n\
             {{\n\
                 float3 n = float3(0.0, 1.0, 0.0);\n\
                 float3 a = tf_shade_look(float3(0.5, 0.5, 0.5), n, p.xyz, tf_camera_pos());\n\
                 float3 b = tf_look_light_surface(a, n, p.xyz, 0.2, 0.1);\n\
                 return float4(tf_look_pass(int2(p.xy), 1080.0) + b, 1.0);\n\
             }}\n"
        );
        let dir = std::env::temp_dir().join(format!("tf_look_hlsl_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("look.hlsl");
        std::fs::write(&path, &src).unwrap();
        let run = std::process::Command::new("glslangValidator")
            .args(["-D", "-S", "frag", "-e", "main", "-V"])
            .arg(format!("-I{look_dir}"))
            .arg("-o")
            .arg(dir.join("look.spv"))
            .arg(&path)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            run.status.success(),
            "Unity look HLSL does not compile:\n{}",
            String::from_utf8_lossy(&run.stdout)
        );
    }
}
