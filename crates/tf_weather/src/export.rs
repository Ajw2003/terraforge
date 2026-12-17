//! `weather.json`: the weather settings as Unity's TerraForge package reads
//! and writes them (export-notes.md, sections 2 and 13).
//!
//! The file holds TerraForge's own axes. The Unity package turns positions and
//! directions into Unity's left-handed axes as (-x, y, z), the same flip
//! Unity's glTF importers use (export-notes.md, section 0.1a).

use crate::WeatherSettings;

/// The settings as `weather.json`. Field names match the Unity package's
/// `WeatherSettings`, so `JsonUtility` reads it directly.
pub fn to_json(settings: &WeatherSettings) -> String {
    serde_json::to_string_pretty(settings).expect("weather settings always serialise")
}

/// Read `weather.json`. Missing fields take their defaults; unknown fields
/// are ignored, so files from newer versions still load.
pub fn from_json(text: &str) -> Result<WeatherSettings, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WeatherPreset, WeatherState};
    use tf_core::glam::{Mat4, Vec2, Vec3, Vec4Swizzles};

    /// The Unity package's mapping (TerraForgeSpace.ToUnity).
    fn unity(v: Vec3) -> Vec3 {
        Vec3::new(-v.x, v.y, v.z)
    }

    /// Where a point lands on screen (x right, y up, -1..1).
    fn screen(view_proj: Mat4, p: Vec3) -> Vec2 {
        let c = view_proj * p.extend(1.0);
        c.xy() / c.w
    }

    /// The mirror test in numbers: a camera and four markers seen in
    /// TerraForge, then the same scene in Unity's left-handed axes with
    /// (-x, y, z). Every marker lands on the same spot on screen. Without the
    /// flip, left and right swap.
    #[test]
    fn unity_axes_show_the_same_picture() {
        let eye = Vec3::new(60.0, 45.0, -30.0);
        let target = Vec3::new(20.0, 0.0, 25.0);
        let fwd = (target - eye).normalize();
        let markers = [
            Vec3::new(40.0, 10.0, 0.0),  // along +X
            Vec3::new(0.0, 10.0, 40.0),  // along +Z
            Vec3::new(40.0, 10.0, 40.0), // the +X +Z corner
            Vec3::new(0.0, 30.0, 0.0),   // tall marker at the origin
        ];
        let tf = Mat4::perspective_rh(1.0, 1.6, 0.1, 1000.0) * Mat4::look_to_rh(eye, fwd, Vec3::Y);
        let unity_proj = Mat4::perspective_lh(1.0, 1.6, 0.1, 1000.0);
        let flipped = unity_proj * Mat4::look_to_lh(unity(eye), unity(fwd), Vec3::Y);
        let unflipped = unity_proj * Mat4::look_to_lh(eye, fwd, Vec3::Y);
        for m in markers {
            let a = screen(tf, m);
            let b = screen(flipped, unity(m));
            assert!((a - b).length() < 1e-4, "{m}: {a} vs {b}");
            let c = screen(unflipped, m);
            assert!((a.x + c.x).abs() < 1e-4, "without the flip it is mirrored");
        }
    }

    /// The sun, seen from the camera, sits on the same side of the picture.
    #[test]
    fn sun_stays_on_the_same_side() {
        let s = WeatherSettings {
            time_of_day: 8.0,
            ..Default::default()
        };
        let sun = WeatherState::compute(&s, 0.0).sun_dir;
        let eye = Vec3::new(0.0, 2.0, 0.0);
        let fwd = Vec3::new(0.3, 0.0, 1.0).normalize();
        let tf = Mat4::perspective_rh(1.0, 1.6, 0.1, 1000.0) * Mat4::look_to_rh(eye, fwd, Vec3::Y);
        let un = Mat4::perspective_lh(1.0, 1.6, 0.1, 1000.0)
            * Mat4::look_to_lh(unity(eye), unity(fwd), Vec3::Y);
        let a = screen(tf, eye + sun * 100.0);
        let b = screen(un, unity(eye + sun * 100.0));
        assert!((a - b).length() < 1e-4, "{a} vs {b}");
    }

    #[test]
    fn weather_json_round_trips_with_plain_field_names() {
        let mut s = WeatherSettings::default();
        WeatherPreset::Storm.apply(&mut s);
        s.time_of_day = 17.5;
        let text = to_json(&s);
        for name in [
            "\"time_of_day\"",
            "\"wind_from\"",
            "\"ground_follows_weather\"",
            "\"sunrise_direction\"",
        ] {
            assert!(text.contains(name), "{name} missing");
        }
        assert_eq!(from_json(&text).unwrap(), s);
    }

    #[test]
    fn weather_json_fills_gaps_and_skips_unknowns() {
        let s = from_json(r#"{ "fog": 0.5, "made_by": "Unity" }"#).unwrap();
        assert_eq!(s.fog, 0.5);
        assert_eq!(s.clouds, WeatherSettings::default().clouds);
        assert!(from_json("not json").is_err());
    }
}
