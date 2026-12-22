//! Physics settings saved and opened again, including files from older
//! versions with settings missing. docs/engine/physics.md.

use tf_physics::{Moves, Settings, Shape};

#[test]
fn settings_round_trip_through_json() {
    let s = Settings {
        solid: false,
        shape: Shape::Ball,
        moves: Moves::PushedByPhysics,
        weight_kg: 2.5,
        bounce: 0.8,
        grip: 0.2,
        trigger_zone: true,
        can_skip_on_water: true,
        layer: 8,
    };
    let text = serde_json::to_string(&s).unwrap();
    let back: Settings = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s);
}

#[test]
fn an_empty_or_older_file_opens_with_defaults() {
    let back: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(back, Settings::default());
    let partial: Settings = serde_json::from_str(r#"{"solid":false}"#).unwrap();
    assert!(!partial.solid);
    assert_eq!(partial.grip, Settings::default().grip);
}
