//! World tools: the ground's shape, the sky and weather, and the look.
//! Each call is one History step.

use super::{Tool, as_one_step, read_spot};
use crate::app::EditorApp;
use crate::history::Snapshot;
use serde_json::{Value as Json, json};
use tf_core::glam::Vec2;
use tf_look::LookPreset;
use tf_terrain::{Brush, BrushMode};
use tf_weather::WeatherPreset;

pub const TOOLS: [Tool; 2] = [
    Tool {
        name: "shape_terrain",
        note: "Change the ground around a spot, as the Sculpt brush does: raise or lower it by \
`amount` metres at the middle, flatten it to `height` (or to the ground at the middle), or \
smooth bumps. The change fades out to `radius` metres. Placed objects stay on the ground.",
        args: terrain_args,
        call: shape_terrain,
    },
    Tool {
        name: "set_sky_and_look",
        note: "Set the weather (a ready-made weather by name, such as Clear, Foggy or Storm), \
the time of day (hours, 0 to 24) and the scene look (Natural, Ink on paper, Soft toon, \
Watercolour, Flat and golden, Bold cartoon). Only what you give changes.",
        args: sky_args,
        call: set_sky_and_look,
    },
];

fn terrain_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "how": { "type": "string", "enum": ["raise", "lower", "flatten", "smooth"] },
            "at": { "type": "array", "items": { "type": "number" }, "description": "[x, z]" },
            "radius": { "type": "number", "description": "Metres, 1 to 200 (12 if not given)" },
            "amount": { "type": "number", "description": "Raise or lower: metres at the middle (3 if not given)" },
            "height": { "type": "number", "description": "Flatten: the height to flatten to" },
        },
        "required": ["how", "at"],
    })
}

fn sky_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "weather": { "type": "string", "enum": WeatherPreset::ALL.map(|w| w.label()) },
            "time_of_day": { "type": "number" },
            "look": { "type": "string", "enum": LookPreset::ALL.map(|l| l.label()) },
        },
    })
}

fn shape_terrain(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let how = args["how"].as_str().unwrap_or_default().to_lowercase();
    let mode = match how.as_str() {
        "raise" => BrushMode::Raise,
        "lower" => BrushMode::Lower,
        "flatten" => BrushMode::Flatten,
        "smooth" => BrushMode::Smooth,
        _ => return Err("how is raise, lower, flatten or smooth.".into()),
    };
    let at = read_spot(app, &args["at"])?;
    let radius = args["radius"].as_f64().unwrap_or(12.0) as f32;
    if !(1.0..=200.0).contains(&radius) {
        return Err("radius is 1 to 200 metres.".into());
    }
    let amount = args["amount"].as_f64().unwrap_or(3.0) as f32;
    if !(0.0..=100.0).contains(&amount) {
        return Err("amount is 0 to 100 metres.".into());
    }
    let height = args["height"].as_f64().map_or(at.y, |h| h as f32);
    let centre = Vec2::new(at.x, at.z);
    let label = match mode {
        BrushMode::Raise => "Raised the ground",
        BrushMode::Lower => "Lowered the ground",
        BrushMode::Flatten => "Flattened the ground",
        _ => "Smoothed the ground",
    };
    as_one_step(app, label, |app| {
        let mut before = Snapshot {
            heights: Some(app.terrain.clone()),
            ..Default::default()
        };
        let brush = Brush {
            mode,
            radius,
            strength: if matches!(mode, BrushMode::Raise | BrushMode::Lower) {
                amount
            } else {
                1.0
            },
            ..Default::default()
        };
        let mut changed = false;
        // One full step for raise, lower and flatten; smooth works a little at a time.
        let (times, dt) = if mode == BrushMode::Smooth {
            (10, 0.5)
        } else {
            (1, 1.0)
        };
        for _ in 0..times {
            changed |= brush.apply(&mut app.terrain, centre, dt, height);
        }
        if !changed {
            return Err(format!(
                "The ground didn't change: is [{}, {}] on the terrain?",
                at.x, at.z
            ));
        }
        app.terrain_changed_shape();
        app.biomes_follow(&mut before);
        app.history.push(label, before);
        Ok(json!({ "done": label, "ground_at_middle_now": app.terrain.sample(at.x, at.z) }))
    })
}

fn find<T: Copy>(all: &[T], label: fn(T) -> &'static str, asked: &str) -> Option<T> {
    let asked = asked.trim().to_lowercase();
    all.iter()
        .copied()
        .find(|x| label(*x).to_lowercase() == asked)
}

fn set_sky_and_look(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let weather = args["weather"]
        .as_str()
        .map(|w| {
            find(&WeatherPreset::ALL, WeatherPreset::label, w)
                .ok_or(format!("There is no weather called {w:?}."))
        })
        .transpose()?;
    let look = args["look"]
        .as_str()
        .map(|l| {
            find(&LookPreset::ALL, LookPreset::label, l)
                .ok_or(format!("There is no look called {l:?}."))
        })
        .transpose()?;
    let time = args["time_of_day"].as_f64().map(|t| t as f32);
    if time.is_some_and(|t| !(0.0..=24.0).contains(&t)) {
        return Err("time_of_day is hours, 0 to 24.".into());
    }
    if weather.is_none() && look.is_none() && time.is_none() {
        return Err("Give weather, time_of_day or look.".into());
    }
    as_one_step(app, "Changed the sky and look", |app| {
        if weather.is_some() || time.is_some() {
            let before = app.weather;
            if let Some(w) = weather {
                w.apply(&mut app.weather);
            }
            if let Some(t) = time {
                app.weather.time_of_day = t;
            }
            app.weather_committed = app.weather;
            app.history.push("Weather", Snapshot::weather(before));
        }
        if let Some(l) = look {
            let before = app.look.clone();
            app.look = l.settings();
            app.look_committed = app.look.clone();
            app.history.push("Look", Snapshot::look(before));
        }
        Ok(json!({
            "time_of_day": app.weather.time_of_day,
            "clouds": app.weather.clouds,
            "rain": app.weather.rain,
            "snow": app.weather.snow,
            "look": look.map(|l| l.label()),
        }))
    })
}
