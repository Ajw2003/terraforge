//! Ready-made biomes, and reading and writing biome preset files.

use crate::rules::{Biome, Conditions, ObjectSource, Range, Rule, What};

/// A ready-made biome.
pub struct Preset {
    pub name: &'static str,
    /// One sentence for the hover card.
    pub help: &'static str,
    pub make: fn() -> Biome,
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        name: "Lake shore",
        help: "Sand, reeds and pebbles within 12 m of lakes and rivers.",
        make: lake_shore,
    },
    Preset {
        name: "Dry rocks",
        help: "Bare rock with boulders on slopes steeper than 30 degrees.",
        make: dry_rocks,
    },
    Preset {
        name: "Pine mountain",
        help: "Pine trees, ferns and dirt on slopes from 12 to 35 degrees.",
        make: pine_mountain,
    },
    Preset {
        name: "Meadow valley",
        help: "Grass and wildflowers on gentle ground, with tall grass where it is wet.",
        make: meadow_valley,
    },
];

fn rule(what: What, only: Conditions) -> Rule {
    Rule {
        id: 0,
        on: true,
        what,
        only,
    }
}

fn anywhere(what: What) -> Rule {
    rule(what, Conditions::default())
}

fn slope(from: f32, to: f32) -> Conditions {
    Conditions {
        slope: Some(Range::new(from, to)),
        ..Default::default()
    }
}

fn wet(from: f32, to: f32) -> Conditions {
    Conditions {
        wetness: Some(Range::new(from, to)),
        ..Default::default()
    }
}

fn near_water(from: f32, to: f32) -> Conditions {
    Conditions {
        water: Some(Range::new(from, to)),
        ..Default::default()
    }
}

fn object(key: &str) -> ObjectSource {
    ObjectSource::Object(key.into())
}

fn biome(name: &str, color: [u8; 3], grows: Conditions, rules: Vec<Rule>) -> Biome {
    Biome {
        id: 0,
        name: name.into(),
        color,
        on: true,
        grows,
        rules,
    }
}

fn lake_shore() -> Biome {
    biome(
        "Lake shore",
        [70, 150, 190],
        near_water(0.0, 12.0),
        vec![
            anywhere(What::paint("Sand", 90.0)),
            rule(What::plants("tall_grass", 60.0), near_water(3.0, 12.0)),
            rule(
                What::objects(object("builtin:small_rock"), 1.0, 3.0),
                near_water(0.0, 5.0),
            ),
        ],
    )
}

fn dry_rocks() -> Biome {
    biome(
        "Dry rocks",
        [150, 140, 130],
        slope(30.0, 90.0),
        vec![
            anywhere(What::paint("Rock", 100.0)),
            anywhere(What::objects(object("builtin:boulder"), 0.6, 6.0)),
            anywhere(What::objects(object("builtin:small_rock"), 1.5, 3.0)),
        ],
    )
}

fn pine_mountain() -> Biome {
    let mut pines = What::objects(object("builtin:pine_tree"), 1.5, 5.0);
    if let What::Objects {
        size_min, size_max, ..
    } = &mut pines
    {
        *size_min = 0.75;
        *size_max = 1.3;
    }
    biome(
        "Pine mountain",
        [60, 110, 70],
        slope(12.0, 35.0),
        vec![
            anywhere(What::paint("Dirt", 60.0)),
            anywhere(pines),
            anywhere(What::plants("fern", 30.0)),
        ],
    )
}

fn meadow_valley() -> Biome {
    biome(
        "Meadow valley",
        [120, 170, 80],
        slope(0.0, 18.0),
        vec![
            anywhere(What::paint("Grass", 100.0)),
            anywhere(What::plants("short_grass", 70.0)),
            rule(What::plants("wildflowers", 25.0), wet(15.0, 60.0)),
            rule(What::plants("tall_grass", 50.0), wet(45.0, 100.0)),
            anywhere(What::objects(object("builtin:small_rock"), 0.3, 6.0)),
        ],
    )
}

/// A biome as a preset file (JSON).
pub fn to_preset_json(biome: &Biome) -> String {
    serde_json::to_string_pretty(biome).expect("a biome always turns into JSON")
}

/// Read a preset file. Ids are given fresh when it is added to a scene.
pub fn from_preset_json(text: &str) -> Result<Biome, String> {
    serde_json::from_str(text).map_err(|e| format!("This biome preset can't be read: {e}"))
}

/// A file name for a preset: letters, digits, spaces, dashes and
/// underscores kept, the rest left out. "Biome" when nothing is left.
pub fn preset_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let clean = clean.trim();
    format!("{}.json", if clean.is_empty() { "Biome" } else { clean })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_rules_and_comes_back_from_its_file() {
        for p in &PRESETS {
            let b = (p.make)();
            assert_eq!(b.name, p.name);
            assert!(!b.rules.is_empty());
            let back = from_preset_json(&to_preset_json(&b)).unwrap();
            assert_eq!(back, b);
        }
    }

    #[test]
    fn a_broken_preset_says_so() {
        assert!(from_preset_json("{").unwrap_err().contains("can't be read"));
    }

    #[test]
    fn preset_file_names_are_safe() {
        assert_eq!(preset_file_name("Lake shore"), "Lake shore.json");
        assert_eq!(preset_file_name("../x/y"), "xy.json");
        assert_eq!(preset_file_name("///"), "Biome.json");
    }
}
