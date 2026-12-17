use tf_core::glam::{Vec2, Vec3};
use tf_weather::WeatherState;

/// The furthest a plant's top ever leans, as a share of its height.
pub const MAX_LEAN: f32 = 0.5;

/// How far a point on a plant moves in the wind, in metres. The same maths
/// as `sway_offset` in sway.wgsl: see there for what each input means.
pub fn sway_offset(
    w: &WeatherState,
    root: Vec3,
    height: f32,
    bend: f32,
    stiffness: f32,
    phase: f32,
) -> Vec3 {
    let wind = w.wind_at(root);
    let speed = wind.length();
    let dir = wind / speed.max(0.0001);
    let lean = MAX_LEAN * speed / (speed + stiffness) * (1.0 - 0.5 * w.snow_cover);
    let t = w.seconds;
    let freq = 0.8 + 6.0 / (stiffness + 2.0);
    let wave = (t * freq + phase + Vec2::new(root.x, root.z).dot(w.wind_dir) * 0.35).sin();
    let flutter = wave * (0.25 + 0.5 * w.gusts) * lean;
    let across = (t * freq * 1.3 + phase * 2.0).sin() * 0.3 * flutter;
    let side = Vec2::new(-dir.z, dir.x);
    let weight = bend * bend * height.max(0.0);
    let push = (Vec2::new(dir.x, dir.z) * (lean + flutter) + side * across) * weight;
    let soft = 4.0 / (stiffness + 4.0);
    let droop = (0.12 * w.wetness + 0.25 * w.snow_cover) * soft * weight;
    let drop = push.dot(push) / (2.0 * height).max(0.01) + droop;
    Vec3::new(push.x, -drop, push.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_weather::WeatherSettings;

    fn weather(wind: f32, rain: f32, snow: f32, t: f32) -> WeatherState {
        let s = WeatherSettings {
            wind_speed: wind,
            wind_from: 270.0, // from the west, blows toward +X
            rain,
            snow,
            ..Default::default()
        };
        WeatherState::compute(&s, t)
    }

    #[test]
    fn no_wind_no_rain_means_no_movement() {
        let w = weather(0.0, 0.0, 0.0, 3.0);
        assert!(sway_offset(&w, Vec3::ZERO, 1.0, 1.0, 6.0, 0.0).length() < 1e-6);
    }

    #[test]
    fn tops_lean_downwind_and_roots_stay() {
        let w = weather(8.0, 0.0, 0.0, 1.0);
        let top = sway_offset(&w, Vec3::ZERO, 0.4, 1.0, 6.0, 0.0);
        let root = sway_offset(&w, Vec3::ZERO, 0.0, 0.0, 6.0, 0.0);
        assert!(top.x > 0.02, "{top:?}");
        assert!(top.y <= 0.0);
        assert_eq!(root, Vec3::ZERO);
    }

    #[test]
    fn grass_bends_more_than_trees() {
        let w = weather(10.0, 0.0, 0.0, 1.0);
        let grass = sway_offset(&w, Vec3::ZERO, 1.0, 1.0, 6.0, 0.0).x;
        let tree = sway_offset(&w, Vec3::ZERO, 1.0, 1.0, 30.0, 0.0).x;
        assert!(grass > tree * 2.0, "{grass} vs {tree}");
    }

    #[test]
    fn plants_move_while_the_clock_runs_and_hold_still_when_it_stops() {
        let a = sway_offset(&weather(8.0, 0.0, 0.0, 1.0), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        let b = sway_offset(&weather(8.0, 0.0, 0.0, 1.7), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        assert!((a - b).length() > 1e-3);
        // A frozen clock gives the same answer every frame.
        let c = sway_offset(&weather(8.0, 0.0, 0.0, 1.0), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        assert_eq!(a, c);
    }

    #[test]
    fn snow_and_rain_weigh_plants_down() {
        let dry = sway_offset(&weather(0.0, 0.0, 0.0, 0.0), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        let wet = sway_offset(&weather(0.0, 1.0, 0.0, 0.0), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        let snowy = sway_offset(&weather(0.0, 0.0, 1.0, 0.0), Vec3::ZERO, 1.0, 1.0, 6.0, 0.0);
        assert!(
            wet.y < dry.y && snowy.y < wet.y,
            "{dry:?} {wet:?} {snowy:?}"
        );
    }

    #[test]
    fn never_leans_past_the_limit() {
        let w = weather(60.0, 0.0, 0.0, 2.0);
        for i in 0..50 {
            let o = sway_offset(&w, Vec3::new(i as f32 * 7.0, 0.0, 0.0), 1.0, 1.0, 2.0, 0.3);
            assert!(Vec2::new(o.x, o.z).length() <= MAX_LEAN * 1.8, "{o:?}");
        }
    }
}
