//! The Sky and weather panel. Weather presets and the time sit at the top;
//! the rest is in sections (docs/UI-RULES.md, "Inspector sections").
//! Changes are recorded in the one undo list by
//! `EditorApp::commit_weather_change` once the mouse is let go.

use crate::help::Note;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_weather::{
    TimePreset, WeatherPreset, WeatherSettings, WeatherState, clock, compass_word, wind_word,
};

pub fn sky_and_weather_panel(ui: &mut egui::Ui, w: &mut WeatherSettings) {
    // What you need right now: the weather and the time.
    ui_kit::heading(ui, Kind::Start, "Weather");
    let current = WeatherPreset::matching(w);
    preset_grid(ui, "weather_presets", WeatherPreset::ALL.len(), |ui, i| {
        let p = WeatherPreset::ALL[i];
        if preset_button(ui, current == Some(p), p.label(), p.help()) {
            p.apply(w);
        }
    });
    if current.is_none() {
        ui.label(RichText::new("Now: your own mix.").weak());
    }
    clock_slider(
        ui,
        "Time of day",
        &mut w.time_of_day,
        "Moves the sun and moon. 12:00 is midday, 00:00 is midnight.",
    );
    ui.add_space(8.0);

    let sections = Sections::new("sky_and_weather").first_open("amounts");
    let state = WeatherState::compute(w, 0.0);
    let sun_line = if state.sun_height > 0.5 {
        format!("Sun {:.0}° up", state.sun_height)
    } else if state.sun_height > -8.0 {
        "Twilight".to_string()
    } else {
        "Night, moonlight".to_string()
    };
    sections.show(
        ui,
        "time",
        Kind::Play,
        "Time presets",
        format!("{}, {}", clock(w.time_of_day), sun_line),
        |ui| {
            preset_grid(ui, "time_presets", TimePreset::ALL.len(), |ui, i| {
                let p = TimePreset::ALL[i];
                let hour = p.hour(w);
                let selected = (w.time_of_day - hour).abs() < 0.01;
                let hint = format!("Sets the time to {}.", clock(hour));
                if preset_button(ui, selected, p.label(), &hint) {
                    w.time_of_day = hour;
                }
            });
        },
    );

    let pct = |v: f32| format!("{:.0} %", v * 100.0);
    let mut amounts = Vec::new();
    for (name, v) in [
        ("clouds", w.clouds),
        ("fog", w.fog),
        ("rain", w.rain),
        ("snow", w.snow),
    ] {
        if v >= 0.005 {
            amounts.push(format!("{name} {}", pct(v)));
        }
    }
    let amounts = if amounts.is_empty() {
        "Clear sky, no fog".to_string()
    } else {
        let mut line = amounts.join(", ");
        line[..1].make_ascii_uppercase();
        line
    };
    sections.show(
        ui,
        "amounts",
        Kind::Amount,
        "Clouds, fog, rain and snow",
        amounts,
        |ui| {
            percent_slider(
                ui,
                "Clouds",
                &mut w.clouds,
                "How much of the sky is covered by cloud.",
            );
            percent_slider(
                ui,
                "Fog",
                &mut w.fog,
                "How thick the fog is near the ground.",
            );
            percent_slider(
                ui,
                "Rain",
                &mut w.rain,
                "How hard it is raining. Rain also wets the ground.",
            );
            percent_slider(
                ui,
                "Snowfall",
                &mut w.snow,
                "How hard it is snowing. Snow also settles on flat ground.",
            );
        },
    );

    sections.show(
        ui,
        "wind",
        Kind::Motion,
        "Wind",
        format!(
            "{:.1} m/s from the {}",
            w.wind_speed,
            compass_word(w.wind_from)
        ),
        |ui| {
            slider(
                ui,
                "Wind strength",
                egui::Slider::new(&mut w.wind_speed, 0.0..=30.0).suffix(" m/s"),
                "Speed of the wind in metres per second. Moves clouds, rain, snow and plants.",
            );
            ui.label(RichText::new(format!("That is a {}.", wind_word(w.wind_speed))).weak());
            slider(
                ui,
                "Wind comes from",
                egui::Slider::new(&mut w.wind_from, 0.0..=360.0).suffix("°"),
                "Compass direction the wind blows from. 0° is north, 90° is east.",
            );
            percent_slider(
                ui,
                "Gusts",
                &mut w.gusts,
                "How much the wind rises and falls.",
            );
        },
    );

    sections.show(
        ui,
        "fog",
        Kind::Shape,
        "Where the fog sits",
        format!(
            "Thickest at {:.0} m, {:.0} m deep",
            w.fog_floor, w.fog_height
        ),
        |ui| {
            slider(
                ui,
                "Fog floor",
                egui::Slider::new(&mut w.fog_floor, -50.0..=200.0).suffix(" m"),
                "The height where fog is thickest. Raise it to fill valleys less.",
            );
            slider(
                ui,
                "Fog height",
                egui::Slider::new(&mut w.fog_height, 2.0..=300.0)
                    .suffix(" m")
                    .logarithmic(true),
                "How far the fog reaches above the fog floor before it thins out.",
            );
        },
    );

    let ground = if w.ground_follows_weather {
        "Follows the weather".to_string()
    } else {
        format!("Wet {}, snow {}", pct(w.wetness), pct(w.snow_cover))
    };
    sections.show(ui, "ground", Kind::Look, "Ground", ground, |ui| {
        ui.checkbox(&mut w.ground_follows_weather, "Ground follows the weather")
            .note(card(
                "Ground follows the weather",
                "When on, rain makes the ground wet and snowfall makes it white. Turn off to set them yourself.",
            ));
        if !w.ground_follows_weather {
            percent_slider(
                ui,
                "Ground wetness",
                &mut w.wetness,
                "How wet the ground looks: darker and shiny.",
            );
            percent_slider(
                ui,
                "Snow on ground",
                &mut w.snow_cover,
                "How much snow lies on flat ground.",
            );
        }
    });

    sections.show(
        ui,
        "sun",
        Kind::World,
        "Sun path",
        format!(
            "Up {}, down {}, rises in the {}",
            clock(w.sunrise),
            clock(w.sunset),
            compass_word(w.sunrise_direction)
        ),
        |ui| {
            clock_slider(ui, "Sunrise time", &mut w.sunrise, "When the sun comes up.");
            clock_slider(ui, "Sunset time", &mut w.sunset, "When the sun goes down.");
            slider(
                ui,
                "Highest sun",
                egui::Slider::new(&mut w.highest_sun, 5.0..=90.0).suffix("°"),
                "How high the sun climbs at midday. 90° is straight overhead.",
            );
            slider(
                ui,
                "Sunrise direction",
                egui::Slider::new(&mut w.sunrise_direction, 0.0..=360.0).suffix("°"),
                "Compass direction where the sun comes up. 90° is east.",
            );
        },
    );
    if w.sunset < w.sunrise + 1.0 {
        w.sunset = (w.sunrise + 1.0).min(24.0);
    }
}

/// Hover card text: the name, then one sentence.
fn card(name: &str, sentence: &str) -> String {
    format!("{name}\n{sentence}")
}

/// Name on its own line, then the slider, so long names never get cut off.
fn slider(ui: &mut egui::Ui, name: &str, s: egui::Slider<'_>, sentence: &str) -> egui::Response {
    let label = ui.label(name);
    // Screen readers name the slider by the label above it.
    ui.add(s).labelled_by(label.id).note(card(name, sentence))
}

/// A 0 to 1 amount shown as 0 to 100 %.
fn percent_slider(ui: &mut egui::Ui, name: &str, value: &mut f32, sentence: &str) {
    let mut pct = *value * 100.0;
    if slider(
        ui,
        name,
        egui::Slider::new(&mut pct, 0.0..=100.0)
            .suffix(" %")
            .fixed_decimals(0),
        sentence,
    )
    .changed()
    {
        *value = pct / 100.0;
    }
}

/// Hours shown as a clock, for example 14:30.
fn clock_slider(ui: &mut egui::Ui, name: &str, hours: &mut f32, sentence: &str) {
    slider(
        ui,
        name,
        egui::Slider::new(hours, 0.0..=24.0)
            .custom_formatter(|h, _| clock(h as f32))
            .custom_parser(|s| {
                let (h, m) = s.trim().split_once(':').unwrap_or((s.trim(), "0"));
                Some(h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0)
            }),
        sentence,
    );
}

fn preset_button(ui: &mut egui::Ui, selected: bool, label: &str, sentence: &str) -> bool {
    let button = egui::Button::selectable(selected, label).min_size(egui::vec2(120.0, 28.0));
    ui.add(button).note(card(label, sentence)).clicked()
}

fn preset_grid(
    ui: &mut egui::Ui,
    id: &str,
    count: usize,
    mut cell: impl FnMut(&mut egui::Ui, usize),
) {
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        for i in 0..count {
            cell(ui, i);
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
}
