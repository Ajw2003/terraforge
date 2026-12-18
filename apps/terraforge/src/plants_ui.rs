//! The "Paint plants" tool: its settings and its panel. Mixes first, then
//! brush size and thickness; the rest waits under Advanced.

use crate::help::Note;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_core::glam::Vec2;
use tf_foliage::{Dab, Mix, MixPreset, PlantKind};
use tf_weather::{WeatherState, compass_word, wind_word};

/// What the plant brush paints and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantBrush {
    /// Metres from the centre to the edge.
    pub radius: f32,
    /// How thick each kind grows, 0 to 1, before `thickness`.
    pub mix: Mix,
    /// Multiplies the whole mix, 0.1 to 1.
    pub thickness: f32,
    /// Ground steeper than this (degrees) is left bare.
    pub max_slope: f32,
}

impl Default for PlantBrush {
    fn default() -> Self {
        Self {
            radius: 10.0,
            mix: MixPreset::Meadow.mix(),
            thickness: 1.0,
            max_slope: 40.0,
        }
    }
}

impl PlantBrush {
    /// One frame of the brush at `center`.
    pub fn dab(&self, center: Vec2, remove: bool) -> Dab {
        let mut mix = self.mix;
        for c in &mut mix.coverage {
            *c *= self.thickness;
        }
        Dab {
            center,
            radius: self.radius,
            mix,
            remove,
            max_slope: self.max_slope,
            // Full in about half a second at the centre.
            speed: 2.0,
        }
    }

    /// "Meadow", or "your own mix".
    pub fn mix_name(&self) -> &'static str {
        MixPreset::matching(&self.mix).map_or("your own mix", MixPreset::label)
    }
}

/// 1240 -> "1,240".
pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What a plant change does, in words, for the history and the status bar.
pub fn change_words(change: i64) -> String {
    match change {
        0 => "no change".to_string(),
        1 => "adds 1 plant".to_string(),
        -1 => "removes 1 plant".to_string(),
        n if n > 0 => format!("adds about {} plants", count(n as u64)),
        n => format!("removes about {} plants", count(n.unsigned_abs())),
    }
}

/// How the weather shows on plants right now, one line each.
/// `held_still` names why plants do not move, if they do not.
pub fn weather_on_plants(w: &WeatherState, held_still: Option<&str>) -> Vec<String> {
    let mut lines = Vec::new();
    if w.wind_speed < 0.5 {
        lines.push("No wind: plants stand straight.".to_string());
    } else {
        let from = -w.wind_dir;
        let deg = from.x.atan2(from.y).to_degrees();
        let how = match w.wind_speed {
            s if s < 3.4 => "grass sways gently",
            s if s < 8.0 => "grass sways, trees move a little at the top",
            s if s < 13.9 => "grass bends over, trees sway",
            _ => "everything bends hard, trees sway a lot",
        };
        lines.push(format!(
            "Wind: {} ({:.0} m/s) from the {}: {how}.",
            wind_word(w.wind_speed),
            w.wind_speed,
            compass_word(deg)
        ));
        if let Some(why) = held_still {
            lines.push(format!("Plants lean with the wind but hold still: {why}."));
        }
    }
    if w.wetness > 0.05 {
        lines.push(format!(
            "Wet leaves ({:.0} %): darker, with a shine, soft plants droop a little.",
            w.wetness * 100.0
        ));
    }
    if w.snow_cover > 0.05 {
        lines.push(format!(
            "Snow on plants ({:.0} %): white on tops, soft plants bend under it.",
            w.snow_cover * 100.0
        ));
    }
    lines
}

fn card(name: &str, sentence: &str) -> String {
    format!("{name}\n{sentence}")
}

/// Facts the panel shows but does not change.
pub struct PanelFacts<'a> {
    pub plants_on_terrain: usize,
    /// What the brush would do where the mouse is, if it is over the ground.
    pub preview_change: Option<i64>,
    pub weather: &'a WeatherState,
    pub held_still: Option<&'a str>,
}

pub fn plants_panel(ui: &mut egui::Ui, brush: &mut PlantBrush, facts: PanelFacts<'_>) {
    // What you need right now: the mix and the brush.
    ui_kit::heading(ui, Kind::Start, "Plant mix");
    egui::Grid::new("plant_mixes")
        .num_columns(2)
        .show(ui, |ui| {
            for (i, p) in MixPreset::ALL.into_iter().enumerate() {
                let selected = MixPreset::matching(&brush.mix) == Some(p);
                let button =
                    egui::Button::selectable(selected, p.label()).min_size(egui::vec2(120.0, 28.0));
                if ui.add(button).note(card(p.label(), p.help())).clicked() {
                    brush.mix = p.mix();
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    ui.label(RichText::new(format!("Now: {}.", capitalise(brush.mix_name()))).italics());
    ui.label(
        RichText::new("Left mouse: paint. Hold Shift to remove the plants in this mix.").small(),
    );
    ui.add_space(4.0);

    ui.label("Brush size (m)");
    ui.add(
        egui::Slider::new(&mut brush.radius, 1.0..=64.0)
            .logarithmic(true)
            .suffix(" m"),
    )
    .note(card(
        "Brush size",
        "Distance from the centre of the circle to its edge. Keys [ and ] change it too.",
    ));
    ui.label("Thickness (%)");
    let mut pct = brush.thickness * 100.0;
    if ui
        .add(
            egui::Slider::new(&mut pct, 10.0..=100.0)
                .suffix(" %")
                .fixed_decimals(0),
        )
        .note(card(
            "Thickness",
            "How close together the plants grow. 100 % is the mix at full strength.",
        ))
        .changed()
    {
        brush.thickness = pct / 100.0;
    }

    // What the next stroke would do, so nothing is a surprise.
    let line = match facts.preview_change {
        Some(0) => "Here the brush changes nothing.".to_string(),
        Some(n) => format!("Here the brush {}. You can undo this.", change_words(n)),
        None => "Move the mouse over the ground to see a preview.".to_string(),
    };
    ui.label(RichText::new(line).italics());

    ui.add_space(6.0);

    let sections = Sections::new("plants");
    let summary = format!(
        "{}, bare ground above {:.0}°",
        capitalise(brush.mix_name()),
        brush.max_slope
    );
    sections.show(ui, "mix", Kind::Amount, "Plants in the mix", summary, |ui| {
            for kind in PlantKind::ALL {
                ui.label(kind.label());
                let mut pct = brush.mix.get(kind) * 100.0;
                if ui
                    .add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %").fixed_decimals(0))
                    .note(card(
                        kind.label(),
                        &format!("{} 0 % leaves this kind out of the mix.", kind.help()),
                    ))
                    .changed()
                {
                    brush.mix = brush.mix.with(kind, pct / 100.0);
                }
            }
            ui.label("Leave bare ground steeper than (°)");
            ui.add(egui::Slider::new(&mut brush.max_slope, 5.0..=80.0).suffix("°").fixed_decimals(0))
                .note(card(
                    "Leave bare ground steeper than",
                    "Slope is how steep the ground is: 0° is flat, 90° is a wall. Plants are not painted on steeper ground.",
                ));
        });

    let summary = format!(
        "{} plants on the terrain",
        count(facts.plants_on_terrain as u64)
    );
    sections.show(
        ui,
        "weather",
        Kind::World,
        "Plants and weather",
        summary,
        |ui| {
            for line in weather_on_plants(facts.weather, facts.held_still) {
                ui.label(line);
            }
            ui.label(RichText::new("Change the weather on the Sky and weather tab.").weak());
        },
    );
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl crate::app::EditorApp {
    /// The Inspector for the Paint plants tool.
    pub fn plants_section(&mut self, ui: &mut egui::Ui) {
        let weather = tf_weather::WeatherState::compute(&self.weather, self.weather_clock);
        let held_still =
            (!self.settings.weather_moves()).then_some(if self.settings.reduce_motion {
                "Reduce motion is on"
            } else {
                "weather in the view is set to Still or Hidden"
            });
        let facts = PanelFacts {
            plants_on_terrain: self.foliage_cache.total(),
            preview_change: self.plant_preview.as_ref().map(|p| p.change),
            weather: &weather,
            held_still,
        };
        plants_panel(ui, &mut self.plant_brush, facts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_weather::WeatherSettings;

    #[test]
    fn counts_have_thousands_commas() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1240), "1,240");
        assert_eq!(count(1_234_567), "1,234,567");
    }

    #[test]
    fn change_words_are_plain() {
        assert_eq!(change_words(1240), "adds about 1,240 plants");
        assert_eq!(change_words(-3), "removes about 3 plants");
        assert_eq!(change_words(0), "no change");
    }

    #[test]
    fn weather_lines_name_wind_rain_and_snow() {
        let calm = WeatherState::compute(
            &WeatherSettings {
                wind_speed: 0.0,
                ..Default::default()
            },
            0.0,
        );
        assert_eq!(
            weather_on_plants(&calm, None),
            ["No wind: plants stand straight."]
        );

        let storm = WeatherState::compute(
            &WeatherSettings {
                wind_speed: 16.0,
                wind_from: 225.0,
                rain: 1.0,
                ..Default::default()
            },
            0.0,
        );
        let lines = weather_on_plants(&storm, Some("Reduce motion is on"));
        assert!(lines[0].contains("from the south-west"), "{lines:?}");
        assert!(lines[1].contains("hold still: Reduce motion is on"));
        assert!(lines[2].starts_with("Wet leaves (100 %)"));
    }

    #[test]
    fn thickness_scales_the_mix() {
        let b = PlantBrush {
            thickness: 0.5,
            ..Default::default()
        };
        let d = b.dab(Vec2::ZERO, false);
        assert_eq!(d.mix.get(PlantKind::ShortGrass), 0.5);
        assert_eq!(b.mix_name(), "Meadow");
    }
}
