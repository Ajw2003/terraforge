//! Sound in the Inspector: a picked placed sound (Model mode), the Sound
//! section of Sky and Weather, adding sounds in Model mode, and the Sound
//! rows of Settings.

use eframe::egui::{self, RichText};
use tf_sound::ambience::{self, Layer};
use tf_weather::WeatherState;

use crate::app::EditorApp;
use crate::help::Note;
use crate::things::Thing;
use crate::ui_kit::{self, Kind, Sections};

/// A name box that gives the new name once, when Enter is pressed or the
/// box is left.
pub(crate) fn name_box(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    current: &str,
) -> Option<String> {
    let id = ui.make_persistent_id(salt);
    let mut buf: String = ui
        .data_mut(|d| d.get_temp(id))
        .unwrap_or_else(|| current.to_string());
    let r = ui
        .horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut buf)
        })
        .inner
        .note("Press Enter to rename. You can undo it.");
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let name = buf.trim().to_string();
    (r.lost_focus() && !name.is_empty() && name != current).then_some(name)
}

/// A percent slider over a 0..1 value. Returns true when it changed.
pub(crate) fn percent(ui: &mut egui::Ui, label: &str, v: &mut f32, help: &str) -> bool {
    let mut p = *v * 100.0;
    ui.label(label);
    let r = ui
        .add(egui::Slider::new(&mut p, 0.0..=100.0).suffix(" %"))
        .note(help);
    if r.changed() {
        *v = (p / 100.0).clamp(0.0, 1.0);
    }
    r.changed()
}

impl EditorApp {
    /// A speaker mark at every placed sound in Model mode, and for picked
    /// sounds two rings on the ground: full volume within, and silent
    /// beyond. Nothing moves, so Reduce motion needs nothing extra.
    pub fn draw_sound_markers(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        screen: &crate::gizmo::Screen,
    ) {
        let visuals = ui.visuals();
        let (accent, normal) = (visuals.selection.bg_fill, visuals.strong_text_color());
        let outline = visuals.extreme_bg_color;
        let groups = &self.models.doc.groups;
        let shown =
            |s: &&tf_sound::SoundSource| groups.shows(crate::scene_groups::Member::Sound(s.id));
        for s in self.sound.doc.sources.iter().filter(shown) {
            let picked = self.models.doc.picked_sounds.contains(&s.id);
            let colour = if picked { accent } else { normal };
            if picked {
                for (r, w) in [(s.falloff.near, 2.0), (s.falloff.far, 1.0)] {
                    let pts: Vec<egui::Pos2> = (0..=48)
                        .filter_map(|i| {
                            let a = i as f32 / 48.0 * std::f32::consts::TAU;
                            screen.project(
                                s.position
                                    + tf_core::glam::Vec3::new(a.cos() * r, 0.0, a.sin() * r),
                            )
                        })
                        .collect();
                    if pts.len() > 1 {
                        painter.add(egui::Shape::line(pts, egui::Stroke::new(w, colour)));
                    }
                }
            }
            let Some(p) = screen.project(s.position) else {
                continue;
            };
            // A small speaker: a box, a cone and two sound lines.
            let stroke = egui::Stroke::new(1.5, outline);
            painter.rect_filled(
                egui::Rect::from_center_size(p + egui::vec2(-5.0, 0.0), egui::vec2(5.0, 7.0)),
                1.0,
                colour,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p + egui::vec2(-3.0, -3.5),
                    p + egui::vec2(3.0, -8.0),
                    p + egui::vec2(3.0, 8.0),
                    p + egui::vec2(-3.0, 3.5),
                ],
                colour,
                stroke,
            ));
            for k in [7.0, 11.0] {
                painter.line_segment(
                    [p + egui::vec2(k, -k * 0.5), p + egui::vec2(k, k * 0.5)],
                    egui::Stroke::new(1.5, colour),
                );
            }
            painter.text(
                p + egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_TOP,
                &s.name,
                egui::FontId::proportional(12.0),
                colour,
            );
        }
    }

    /// Model mode's Inspector for a picked placed sound.
    pub fn sound_rows(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(s) = self.sound.doc.source(id).cloned() else {
            ui.label(RichText::new("This sound is not in the scene any more.").weak());
            return;
        };
        ui_kit::heading(ui, Kind::Start, &format!("Sound: {}", s.name));
        // What you need now: hear it, and how loud and how far.
        ui.horizontal(|ui| {
            let playing = self.sound.previewing();
            if ui
                .button(if playing { "Stop" } else { "Play" })
                .note("Plays the sound once, as heard from the camera. Looping sounds also play all the time while Sound in the editor is on.")
                .clicked()
            {
                if playing {
                    self.sound.stop_preview();
                } else {
                    self.preview_placed_sound(id);
                }
            }
            ui.label(RichText::new(&s.sound).weak());
        });
        let mut e = s.clone();
        let mut label = None;
        if percent(
            ui,
            "Volume",
            &mut e.volume,
            "How loud the sound is at full volume.",
        ) {
            label = Some(format!("Changed the volume of {}", s.name));
        }
        ui.label("Full volume within");
        let r = ui
            .add(egui::Slider::new(&mut e.falloff.near, 0.0..=100.0).suffix(" m"))
            .note("Closer than this, the sound plays at full volume.");
        if r.changed() {
            label = Some(format!("Changed how far {} reaches", s.name));
        }
        ui.label("Silent beyond");
        let r = ui
            .add(
                egui::Slider::new(&mut e.falloff.far, 0.5..=500.0)
                    .logarithmic(true)
                    .suffix(" m"),
            )
            .note(
                "Further than this, the sound can't be heard. Between the two it fades smoothly.",
            );
        if r.changed() {
            label = Some(format!("Changed how far {} reaches", s.name));
        }
        if e.falloff.far <= e.falloff.near {
            e.falloff.far = e.falloff.near + 0.5;
        }
        let r = ui
            .checkbox(&mut e.looping, "Loop: play all the time")
            .note("On: plays over and over, like a campfire or a waterfall. Off: plays once when the Timeline starts it.");
        if r.changed() {
            label = Some(format!(
                "{} {} loop",
                if e.looping { "Made" } else { "Stopped" },
                s.name
            ));
        }

        let sections = Sections::new("placed_sound").first_open("place");
        sections.show(
            ui,
            "place",
            Kind::Shape,
            "Where it is",
            format!(
                "{:.1}, {:.1}, {:.1} m",
                e.position.x, e.position.y, e.position.z
            ),
            |ui| {
                ui.horizontal(|ui| {
                    for (c, v) in ["x", "y", "z"].iter().zip(e.position.as_mut()) {
                        ui.label(*c);
                        if ui
                            .add(
                                egui::DragValue::new(v)
                                    .speed(0.05)
                                    .max_decimals(2)
                                    .suffix(" m"),
                            )
                            .changed()
                        {
                            label = Some(format!("Moved {}", s.name));
                        }
                    }
                });
                ui.label(RichText::new("Or drag it with the Move tool (W) in the 3D view.").weak());
            },
        );
        sections.show(
            ui,
            "file",
            Kind::Files,
            "Name and sound file",
            s.sound.clone(),
            |ui| {
                if let Some(n) = name_box(ui, ("sound_name", id), &s.name) {
                    e.name = n.clone();
                    label = Some(format!("Renamed {} to {n}", s.name));
                }
                if ui
                    .button("Use another file...")
                    .note("Pick a WAV, OGG, MP3 or FLAC file for this sound. It is kept inside the scene file.")
                    .clicked()
                    && let Some(path) = self.pick_sound_file()
                {
                    match self.bring_in_sound_file(&path) {
                        Ok(name) => {
                            e.sound = name;
                            label = Some(format!("Changed the file of {}", s.name));
                        }
                        Err(err) => self.message = format!("Could not use the file. {err}"),
                    }
                }
                let library: Vec<String> =
                    self.sound.library.iter().map(|l| l.file.clone()).collect();
                if !library.is_empty() {
                    ui.label(RichText::new("Or a sound from the Library:").weak());
                    ui.horizontal_wrapped(|ui| {
                        for file in library {
                            if ui.button(&file).note("Use this sound here.").clicked() {
                                match self.library_sound_to_scene(&file) {
                                    Ok(name) => {
                                        e.sound = name;
                                        label = Some(format!("Changed the file of {}", s.name));
                                    }
                                    Err(err) => {
                                        self.message = format!("Could not use {file}. {err}")
                                    }
                                }
                            }
                        }
                    });
                }
            },
        );
        if e != s
            && let Some(slot) = self.sound.doc.source_mut(id)
        {
            *slot = e;
            if self.sound.edit_label.is_none() {
                self.sound.edit_label = label;
            }
        }
        ui.add_space(6.0);
        if ui
            .button("Remove this sound")
            .note("Takes the sound out of the scene. You can undo it.")
            .clicked()
        {
            self.remove_placed_sound(id);
        }
    }

    /// Model mode: add a sound to the scene, from a file or the Library.
    pub fn add_sound_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Add a sound...")
                .note("Pick a WAV, OGG, MP3 or FLAC file and place it in front of the camera. It plays all the time; turn off Loop to play it only on the Timeline.")
                .clicked()
            {
                self.bring_in_and_place_sound();
            }
            let library: Vec<String> =
                self.sound.library.iter().map(|l| l.file.clone()).collect();
            if !library.is_empty() {
                ui.menu_button("Add a Library sound", |ui| {
                    for file in library {
                        if ui.button(&file).clicked() {
                            match self.library_sound_to_scene(&file) {
                                Ok(name) => {
                                    self.add_placed_sound(&name);
                                }
                                Err(e) => self.message = format!("Could not use {file}. {e}"),
                            }
                            ui.close();
                        }
                    }
                })
                .response
                .note("Places a sound you made in Sound mode in front of the camera.");
            }
        });
    }

    /// The Sounds rows of the In the scene list.
    pub fn sound_list_rows(
        &mut self,
        ui: &mut egui::Ui,
        how: crate::scene_groups::Click,
        spots: &mut Vec<crate::scene_groups::RowSpot>,
    ) {
        use crate::scene_groups::Member;
        ui.add_space(4.0);
        ui.label(RichText::new("Sounds").small().strong());
        let groups = &self.models.doc.groups;
        let rows: Vec<u64> = self
            .sound
            .doc
            .sources
            .iter()
            .map(|s| s.id)
            .filter(|id| !groups.is_grouped(Member::Sound(*id)))
            .collect();
        if rows.is_empty() {
            let empty = if self.sound.doc.sources.is_empty() {
                "No sounds yet. Add a sound in the Inspector."
            } else {
                "Every sound is in a group."
            };
            ui.label(RichText::new(empty).weak());
        }
        for id in rows {
            let r = ui.horizontal(|ui| self.thing_row(ui, Thing::Sound(id), how));
            spots.push(crate::scene_groups::RowSpot {
                rect: r.response.rect,
                member: Member::Sound(id),
                parent: None,
            });
        }
    }

    /// Sky and Weather: the weather sound section.
    pub fn weather_sound_section(&mut self, ui: &mut egui::Ui) {
        let weather = WeatherState::compute(&self.weather, self.weather_clock);
        let near = self.water_nearness(self.camera.position);
        let levels = ambience::levels(&weather, near);
        let summary = self.sound.doc.ambience.summary(&levels);
        let sections = Sections::new("sky_and_weather");
        let mut a = self.sound.doc.ambience.clone();
        let mut label = None;
        let mut pick: Option<(Layer, bool)> = None;
        sections.show(ui, "sound", Kind::World, "Sound", summary, |ui| {
            if ui
                .checkbox(&mut a.on, "Weather sound")
                .note("Rain, wind, water, birds and insects that follow the weather, the time of day and how near the camera is to water.")
                .changed()
            {
                label = Some(
                    if a.on {
                        "Turned weather sound on"
                    } else {
                        "Turned weather sound off"
                    }
                    .to_string(),
                );
            }
            for layer in Layer::ALL {
                let now = levels.get(layer);
                ui.add_space(4.0);
                ui.label(RichText::new(layer.label()).strong());
                let l = a.layer_mut(layer);
                if percent(ui, "Volume", &mut l.volume, layer.help()) {
                    label = Some(format!(
                        "Changed the {} sound",
                        layer.label().to_lowercase()
                    ));
                }
                let own = l.own_sound.clone();
                ui.label(
                    RichText::new(format!(
                        "{}. The weather makes it {:.0} % loud now.",
                        match &own {
                            Some(n) => format!("Your file {n}"),
                            None => "Made by TerraForge".into(),
                        },
                        now * 100.0
                    ))
                    .weak(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .small_button("Use your own file...")
                        .note("Plays your own recording for this layer instead of the made one. It still follows the weather.")
                        .clicked()
                    {
                        pick = Some((layer, true));
                    }
                    if own.is_some()
                        && ui
                            .small_button("Made by TerraForge")
                            .note("Goes back to the sound TerraForge makes for this layer.")
                            .clicked()
                    {
                        pick = Some((layer, false));
                    }
                });
            }
        });
        if let Some((layer, own)) = pick {
            if own {
                if let Some(path) = self.pick_sound_file() {
                    match self.bring_in_sound_file(&path) {
                        Ok(name) => {
                            a.layer_mut(layer).own_sound = Some(name);
                            label = Some(format!(
                                "Used your own {} sound",
                                layer.label().to_lowercase()
                            ));
                        }
                        Err(e) => self.message = format!("Could not use the file. {e}"),
                    }
                }
            } else {
                a.layer_mut(layer).own_sound = None;
                label = Some(format!(
                    "Went back to the made {} sound",
                    layer.label().to_lowercase()
                ));
            }
        }
        if a != self.sound.doc.ambience {
            self.sound.doc.ambience = a;
            if self.sound.edit_label.is_none() {
                self.sound.edit_label = label;
            }
        }
    }

    /// Settings: the Sound rows.
    pub fn sound_settings(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.settings.sound_on, "Sound in the editor")
            .note("Plays placed sounds, weather sound, previews and the Timeline while you work. Movies get their sound either way. Key: Ctrl+Shift+M");
        percent(
            ui,
            "Master volume",
            &mut self.settings.master_volume,
            "How loud everything the editor plays is. Sound always fades in, never starts suddenly.",
        );
    }
}
