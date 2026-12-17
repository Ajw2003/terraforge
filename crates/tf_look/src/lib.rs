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
}
