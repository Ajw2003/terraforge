//! The Sky and weather panel. Presets first, then up to six sliders; the
//! rest waits under Advanced. Changes are recorded in the one undo list by
//! `EditorApp::commit_weather_change` once the mouse is let go.

use crate::settings::Detail;
use eframe::egui::{self, RichText};
use tf_weather::{
    TimePreset, WeatherPreset, WeatherSettings, WeatherState, clock, compass_word, wind_word,
};

pub fn sky_and_weather_panel(ui: &mut egui::Ui, w: &mut WeatherSettings, detail: Detail) {
    ui.label(
        RichText::new(
            "Pick a time and a weather, then fine-tune with the sliders. Ctrl+Z undoes any change.",
        )
        .weak(),
    );
    ui.add_space(6.0);

    // ---- Time of day ----
    ui.label(RichText::new("Time of day").strong());
    preset_grid(ui, "time_presets", TimePreset::ALL.len(), |ui, i| {
        let p = TimePreset::ALL[i];
        let hour = p.hour(w);
        let selected = (w.time_of_day - hour).abs() < 0.01;
        let hint = format!("Sets the time to {}.", clock(hour));
        if preset_button(ui, selected, p.label(), &hint) {
            w.time_of_day = hour;
        }
    });
    clock_slider(
        ui,
        "Exact time",
        &mut w.time_of_day,
        "Moves the sun and moon. 12:00 is midday, 00:00 is midnight.",
    );
    let state = WeatherState::compute(w, 0.0);
    let sun_line = if state.sun_height > 0.5 {
        format!("The sun is {:.0}° above the horizon.", state.sun_height)
    } else if state.sun_height > -8.0 {
        "The sun is just below the horizon: twilight.".to_string()
    } else {
        "Night. The moon lights the scene.".to_string()
    };
    ui.label(RichText::new(sun_line).italics());
    ui.add_space(8.0);

    // ---- Weather ----
    ui.label(RichText::new("Weather").strong());
    let current = WeatherPreset::matching(w);
    preset_grid(ui, "weather_presets", WeatherPreset::ALL.len(), |ui, i| {
        let p = WeatherPreset::ALL[i];
        if preset_button(ui, current == Some(p), p.label(), p.help()) {
            p.apply(w);
        }
    });
    ui.label(
        RichText::new(match current {
            Some(p) => format!("Now: {}.", p.label()),
            None => "Now: your own mix.".to_string(),
        })
        .weak(),
    );
    ui.add_space(4.0);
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
    slider(
        ui,
        "Wind strength",
        egui::Slider::new(&mut w.wind_speed, 0.0..=30.0).suffix(" m/s"),
        "Speed of the wind in metres per second. Moves clouds, rain, snow and later plants.",
    );
    ui.label(RichText::new(format!("That is a {}.", wind_word(w.wind_speed))).weak());

    ui.add_space(6.0);
    egui::CollapsingHeader::new("Advanced")
        .default_open(detail == Detail::Full)
        .show(ui, |ui| advanced(ui, w));
}

fn advanced(ui: &mut egui::Ui, w: &mut WeatherSettings) {
    ui.label(RichText::new("Wind").strong());
    slider(
        ui,
        "Wind comes from",
        egui::Slider::new(&mut w.wind_from, 0.0..=360.0).suffix("°"),
        "Compass direction the wind blows from. 0° is north, 90° is east.",
    );
    ui.label(RichText::new(format!("From the {}.", compass_word(w.wind_from))).weak());
    percent_slider(
        ui,
        "Gusts",
        &mut w.gusts,
        "How much the wind rises and falls.",
    );

    ui.add_space(4.0);
    ui.label(RichText::new("Fog").strong());
    slider(
        ui,
        "Fog height",
        egui::Slider::new(&mut w.fog_height, 2.0..=300.0)
            .suffix(" m")
            .logarithmic(true),
        "How far the fog reaches above the fog floor before it thins out.",
    );
    slider(
        ui,
        "Fog floor",
        egui::Slider::new(&mut w.fog_floor, -50.0..=200.0).suffix(" m"),
        "The height where fog is thickest. Raise it to fill valleys less.",
    );

    ui.add_space(4.0);
    ui.label(RichText::new("Ground").strong());
    ui.checkbox(&mut w.ground_follows_weather, "Ground follows the weather")
        .on_hover_text(card(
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

    ui.add_space(4.0);
    ui.label(RichText::new("Sun path").strong());
    clock_slider(ui, "Sunrise time", &mut w.sunrise, "When the sun comes up.");
    clock_slider(ui, "Sunset time", &mut w.sunset, "When the sun goes down.");
    if w.sunset < w.sunrise + 1.0 {
        w.sunset = (w.sunrise + 1.0).min(24.0);
    }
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
    ui.label(
        RichText::new(format!(
            "The sun rises in the {}.",
            compass_word(w.sunrise_direction)
        ))
        .weak(),
    );
}

/// Hover card text: the name, then one sentence.
fn card(name: &str, sentence: &str) -> String {
    format!("{name}\n{sentence}")
}

/// Name on its own line, then the slider, so long names never get cut off.
fn slider(ui: &mut egui::Ui, name: &str, s: egui::Slider<'_>, sentence: &str) -> egui::Response {
    ui.label(name);
    ui.add(s).on_hover_text(card(name, sentence))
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
    ui.add(button)
        .on_hover_text(card(label, sentence))
        .clicked()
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
