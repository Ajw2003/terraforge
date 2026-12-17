//! Effect files: `name.tfx.json`, plain JSON so they can be read by eye,
//! kept in version control and opened by the Unity companion if needed.

use crate::effect::Effect;
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "terraforge.effect";
pub const VERSION: u32 = 1;
/// What effect file names end with.
pub const EXTENSION: &str = "tfx.json";

#[derive(Serialize, Deserialize)]
struct EffectFile {
    format: String,
    version: u32,
    effect: Effect,
}

/// The effect as file text.
pub fn to_json(effect: &Effect) -> String {
    let file = EffectFile {
        format: FORMAT.into(),
        version: VERSION,
        effect: effect.clone(),
    };
    serde_json::to_string_pretty(&file).expect("effects always turn into JSON")
}

/// Read an effect file. Also returns a plain note for anything that had to
/// be fixed on the way in.
pub fn from_json(text: &str) -> Result<(Effect, Vec<String>), String> {
    let file: EffectFile = serde_json::from_str(text)
        .map_err(|e| format!("This is not a TerraForge effect file ({e})."))?;
    if file.format != FORMAT {
        return Err(format!(
            "This file is a \"{}\", not a TerraForge effect.",
            file.format
        ));
    }
    if file.version > VERSION {
        return Err(format!(
            "This effect was saved by a newer TerraForge (file version {}). Please update TerraForge to open it.",
            file.version
        ));
    }
    let mut effect = file.effect;
    let notes = effect.repair();
    Ok((effect, notes))
}

/// A file name made from the effect's name: letters, digits and dashes.
pub fn file_stem(name: &str) -> String {
    let stem: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if stem.is_empty() {
        "effect".into()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::Preset;

    #[test]
    fn every_preset_round_trips() {
        for p in Preset::ALL {
            let fx = p.effect();
            let (back, notes) = from_json(&to_json(&fx)).unwrap();
            assert_eq!(back, fx, "{}", p.label());
            assert!(notes.is_empty());
        }
    }

    #[test]
    fn missing_fields_take_defaults() {
        let text = r#"{"format":"terraforge.effect","version":1,"effect":{"name":"Tiny","emitters":[{"name":"A"}]}}"#;
        let (fx, _) = from_json(text).unwrap();
        assert_eq!(fx.name, "Tiny");
        assert_eq!(fx.emitters[0].name, "A");
        assert_eq!(fx.emitters[0].spawn.rate, 20.0);
    }

    #[test]
    fn wrong_files_say_why() {
        assert!(
            from_json("hello")
                .unwrap_err()
                .contains("not a TerraForge effect")
        );
        let other = r#"{"format":"terraforge.objects","version":1,"effect":{}}"#;
        assert!(from_json(other).unwrap_err().contains("terraforge.objects"));
        let newer = r#"{"format":"terraforge.effect","version":99,"effect":{}}"#;
        assert!(from_json(newer).unwrap_err().contains("newer"));
    }

    #[test]
    fn broken_values_are_fixed_and_reported() {
        let text =
            r#"{"format":"terraforge.effect","version":1,"effect":{"duration":0,"emitters":[]}}"#;
        let (fx, notes) = from_json(text).unwrap();
        assert_eq!(fx.duration, 1.0);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn stems_are_safe() {
        assert_eq!(file_stem("Portal swirl!"), "Portal_swirl_");
        assert_eq!(file_stem("  "), "effect");
    }
}
