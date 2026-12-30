//! Sound mode: the sound maker. Presets, plain-word sliders with a live
//! preview, Randomise and Vary (each one undo step), and saving to the
//! Library as a WAV file, with its settings beside it so it can be opened
//! and changed again. The sound itself is made by `tf_sound::maker`.

use std::sync::Arc;

use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, vec2};
use tf_sound::maker::{self, Preset, Slider, SliderGroup, Tone};
use tf_sound::{Channels, MakerSettings, Place, SoundData};

use super::{SoundState, settings_path, ui::name_box};
use crate::app::EditorApp;
use crate::help::Note;
use crate::settings::Detail;
use crate::ui_kit::{self, Kind, Sections};

/// What the sound maker keeps between frames. Not saved.
pub struct MakerState {
    /// The made sound and the settings it was made from.
    pub sound: Option<(MakerSettings, Arc<SoundData>)>,
    /// Play the sound again when a slider is let go.
    pub play_on_change: bool,
    /// Settings last heard, so a change plays once.
    heard: Option<MakerSettings>,
    /// The kind Randomise keeps to (the last preset picked).
    pub kind: Preset,
    /// Changes with every Randomise and Vary.
    seed: u64,
}

impl Default for MakerState {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Self {
            sound: None,
            play_on_change: true,
            heard: None,
            kind: Preset::Pickup,
            seed,
        }
    }
}

impl MakerState {
    fn next_seed(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed >> 11
    }
}

impl SoundState {
    /// The sound for the maker's current settings, made once per change.
    pub fn maker_sound(&mut self) -> Arc<SoundData> {
        if let Some((s, d)) = &self.maker.sound
            && *s == self.doc.maker
        {
            return d.clone();
        }
        let d = Arc::new(maker::make(&self.doc.maker));
        self.maker.sound = Some((self.doc.maker.clone(), d.clone()));
        d
    }

    /// Plays the made sound once.
    pub fn play_maker(&mut self) {
        let d = self.maker_sound();
        self.maker.heard = Some(self.doc.maker.clone());
        self.preview(d, Place::Everywhere, 1.0);
    }
}

/// A file-friendly name: letters, digits, spaces to underscores.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "sound".into() } else { s }
}

impl EditorApp {
    /// The Viewport region in Sound mode: the made sound's shape and Play.
    pub fn sound_mode_view(&mut self, ui: &mut egui::Ui) {
        let data = self.sound.maker_sound();
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals().clone();
        painter.rect_filled(rect, CornerRadius::ZERO, visuals.extreme_bg_color);
        let wave = Rect::from_min_max(rect.min + vec2(40.0, 90.0), rect.max - vec2(40.0, 60.0));
        painter.line_segment(
            [wave.left_center(), wave.right_center()],
            Stroke::new(1.0, visuals.weak_text_color()),
        );
        let columns = (wave.width() / 2.0).max(1.0) as usize;
        let colour = visuals.selection.bg_fill;
        for (i, h) in data.outline(columns).into_iter().enumerate() {
            let x = wave.left() + i as f32 * 2.0;
            let half = h * wave.height() * 0.48;
            painter.line_segment(
                [
                    Pos2::new(x, wave.center().y - half),
                    Pos2::new(x, wave.center().y + half),
                ],
                Stroke::new(1.5, colour),
            );
        }
        painter.text(
            wave.left_bottom() + vec2(0.0, 18.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} · {:.2} s · a still picture of how loud the sound is over time",
                self.sound.doc.maker_name,
                data.seconds()
            ),
            egui::FontId::proportional(13.0),
            visuals.weak_text_color(),
        );
        let play = Rect::from_min_size(rect.min + vec2(40.0, 30.0), vec2(150.0, 40.0));
        let playing = self.sound.previewing();
        let r = ui
            .put(
                play,
                egui::Button::new(
                    RichText::new(if playing {
                        "Stop the sound"
                    } else {
                        "Play the sound"
                    })
                    .size(18.0),
                ),
            )
            .note("Plays the sound once. Key: Space");
        if r.clicked() {
            self.toggle_maker_playing();
        }
        if !self.settings.sound_on {
            painter.text(
                play.right_center() + vec2(16.0, 0.0),
                egui::Align2::LEFT_CENTER,
                "Sound in the editor is off (Settings > Sound, or Ctrl+Shift+M).",
                egui::FontId::proportional(13.0),
                visuals.warn_fg_color,
            );
        }
    }

    pub fn toggle_maker_playing(&mut self) {
        if self.sound.previewing() {
            self.sound.stop_preview();
        } else {
            self.sound.play_maker();
        }
    }

    /// Plays the sound again after a slider is let go (Play on change).
    pub fn maker_live_preview(&mut self, ctx: &egui::Context) {
        if self.mode != crate::layout::Mode::Sound
            || !self.sound.maker.play_on_change
            || ctx.input(|i| i.pointer.any_down())
        {
            return;
        }
        let heard = self.sound.maker.heard.as_ref();
        if heard.is_some_and(|h| *h != self.sound.doc.maker) {
            self.sound.play_maker();
        } else if heard.is_none() {
            // Nothing heard yet: remember what is there without playing.
            self.sound.maker.heard = Some(self.sound.doc.maker.clone());
        }
    }

    /// The Inspector in Sound mode.
    pub fn maker_inspector(&mut self, ui: &mut egui::Ui) {
        // What you need now: a preset, Play, Randomise and Vary.
        ui_kit::heading(ui, Kind::Start, "Sound maker");
        ui.label("Start from");
        ui.horizontal_wrapped(|ui| {
            for p in Preset::ALL {
                if ui.button(p.label()).note(p.help()).clicked() {
                    self.sound.maker.kind = p;
                    self.sound_step(&format!("Started from the {} sound", p.label()), |doc| {
                        doc.maker = p.settings();
                        doc.maker_name = p.stem().to_string();
                    });
                    self.sound.play_maker();
                }
            }
        });
        ui.horizontal(|ui| {
            if ui
                .button("Play the sound")
                .note("Plays the sound once. Key: Space")
                .clicked()
            {
                self.sound.play_maker();
            }
            let kind = self.sound.maker.kind;
            if ui
                .button("Randomise")
                .note(format!(
                    "Makes a new {} sound at random. You can undo it.",
                    kind.label().to_lowercase()
                ))
                .clicked()
            {
                let seed = self.sound.maker.next_seed();
                self.sound_step(&format!("Made a random {} sound", kind.label().to_lowercase()), |doc| {
                    doc.maker = maker::randomise(kind, seed);
                });
                self.sound.play_maker();
            }
            if ui
                .button("Vary")
                .note("Changes every slider a little, for a sound that is nearly the same. You can undo it.")
                .clicked()
            {
                let seed = self.sound.maker.next_seed();
                self.sound_step("Varied the sound", |doc| {
                    doc.maker = maker::vary(&doc.maker, seed);
                });
                self.sound.play_maker();
            }
        });
        ui.checkbox(
            &mut self.sound.maker.play_on_change,
            "Play when a slider is let go",
        )
        .note("Hear each change straight away. It plays at the master volume.");
        ui.add_space(6.0);

        let full = self.settings.detail == Detail::Full;
        let sections = Sections::new("sound_maker").first_open("Sound");
        let mut m = self.sound.doc.maker.clone();
        let mut label = None;
        for group in SliderGroup::ALL {
            if !full && matches!(group, SliderGroup::Colour | SliderGroup::Repeat) {
                continue;
            }
            let summary = group
                .sliders()
                .iter()
                .take(3)
                .map(|s| format!("{} {}", s.label().to_lowercase(), show_value(*s, s.get(&m))))
                .collect::<Vec<_>>()
                .join(", ");
            let kind = match group {
                SliderGroup::Sound => Kind::Look,
                SliderGroup::Timing => Kind::Play,
                SliderGroup::Colour => Kind::Look,
                SliderGroup::Repeat => Kind::Motion,
            };
            sections.show(ui, group.label(), kind, group.label(), summary, |ui| {
                if group == SliderGroup::Sound {
                    ui.label("Tone");
                    ui.horizontal_wrapped(|ui| {
                        for t in Tone::ALL {
                            if ui
                                .add(egui::Button::selectable(m.tone == t, t.label()))
                                .note(t.help())
                                .clicked()
                            {
                                m.tone = t;
                                label = Some(format!("Changed the tone to {}", t.label()));
                            }
                        }
                    });
                }
                for &s in group.sliders() {
                    if slider_row(ui, s, &mut m) {
                        label = Some(format!("Changed {}", s.label().to_lowercase()));
                    }
                }
            });
        }
        if !full {
            ui.label(
                RichText::new(
                    "More sliders (Colour, Repeat and jump) are in Full detail: Settings > Detail.",
                )
                .weak(),
            );
        }
        if m != self.sound.doc.maker {
            self.sound.doc.maker = m;
            if self.sound.edit_label.is_none() {
                self.sound.edit_label = label;
            }
        }

        ui.add_space(8.0);
        ui_kit::heading(ui, Kind::Files, "Save");
        let name = self.sound.doc.maker_name.clone();
        if let Some(n) = name_box(ui, "maker_name", &name) {
            self.sound_step(&format!("Named the sound {n}"), |doc| {
                doc.maker_name = n.clone()
            });
        }
        let file = format!("{}.wav", file_stem(&self.sound.doc.maker_name));
        let exists = self.sound.library_dir.join(&file).exists();
        let note = if exists {
            format!(
                "Saves over {file} in the Library. The old one is moved to sounds/replaced first, so it is not lost."
            )
        } else {
            format!("Saves {file} in the Library, ready to use on a placed sound or the Timeline.")
        };
        if ui
            .button(if exists {
                "Save over the Library sound"
            } else {
                "Save to Library"
            })
            .note(note)
            .clicked()
        {
            self.save_maker_sound();
        }
    }

    /// Writes the made sound and its settings into the Library.
    pub fn save_maker_sound(&mut self) {
        let dir = self.sound.library_dir.clone();
        let file = format!("{}.wav", file_stem(&self.sound.doc.maker_name));
        let path = dir.join(&file);
        let data = self.sound.maker_sound();
        let result = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            if path.exists() {
                // Keep the old one, never lose a sound.
                let old = dir.join("replaced");
                std::fs::create_dir_all(&old)?;
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                std::fs::rename(&path, old.join(format!("{stamp}_{file}")))?;
            }
            tf_sound::save_wav(&path, &data, Channels::Mono)?;
            let json = serde_json::to_string_pretty(&self.sound.doc.maker)
                .map_err(std::io::Error::other)?;
            std::fs::write(settings_path(&path), json)
        })();
        self.message = match result {
            Ok(()) => {
                self.sound.refresh_library();
                format!("Saved {file} in the Library ({}).", dir.display())
            }
            Err(e) => {
                let t = format!("Could not save {file}: {e}.");
                self.notices.push(t.clone());
                t
            }
        };
    }

    /// The Library region in Sound mode: saved sounds.
    pub fn sound_library_panel(&mut self, ui: &mut egui::Ui) {
        let count = self.sound.library.len();
        ui_kit::list_header(ui, Kind::World, "Library sounds", Some(count), |_| {});
        ui.label(
            RichText::new(self.sound.library_dir.display().to_string())
                .small()
                .weak(),
        );
        if ui
            .small_button("Look again")
            .note("Reads the sounds folder again, for files added outside TerraForge.")
            .clicked()
        {
            self.sound.refresh_library();
        }
        let list = self.sound.library.clone();
        if list.is_empty() {
            ui.label(
                RichText::new("No sounds saved yet. Make one and press Save to Library.").weak(),
            );
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in list {
                ui.horizontal(|ui| {
                    if ui.small_button("Play").note("Plays this sound once.").clicked() {
                        let path = self.sound.library_dir.join(&item.file);
                        match std::fs::read(&path)
                            .map_err(|e| e.to_string())
                            .and_then(|b| tf_sound::decode(&b, path.extension().and_then(|x| x.to_str())))
                        {
                            Ok(d) => self.sound.preview(Arc::new(d), Place::Everywhere, 1.0),
                            Err(e) => self.message = format!("Can't play {}: {e}.", item.file),
                        }
                    }
                    if let Some(settings) = &item.settings
                        && ui
                            .small_button("Open")
                            .note("Opens this sound in the sound maker to change it. You can undo it.")
                            .clicked()
                    {
                        let stem = item.file.trim_end_matches(".wav").to_string();
                        let settings = settings.clone();
                        self.sound_step(&format!("Opened {}", item.file), |doc| {
                            doc.maker = settings;
                            doc.maker_name = stem;
                        });
                    }
                    ui.label(&item.file);
                });
            }
        });
    }
}

/// A value as shown, with its unit.
fn show_value(s: Slider, v: f32) -> String {
    if s.percent() {
        format!("{:.0} %", v * 100.0)
    } else if s.unit() == "Hz" {
        format!("{v:.0} Hz")
    } else {
        format!("{v:.2} {}", s.unit())
    }
}

/// One slider row. Returns true when it changed.
fn slider_row(ui: &mut egui::Ui, s: Slider, m: &mut MakerSettings) -> bool {
    let (a, b) = s.range();
    let mut v = s.get(m);
    let label = ui.label(s.label());
    let r = if s.percent() {
        let mut p = v * 100.0;
        let r = ui.add(egui::Slider::new(&mut p, a * 100.0..=b * 100.0).suffix(" %"));
        v = p / 100.0;
        r
    } else {
        ui.add(
            egui::Slider::new(&mut v, a..=b)
                .logarithmic(s.logarithmic())
                .suffix(format!(" {}", s.unit())),
        )
    }
    .labelled_by(label.id)
    .note(s.help());
    if r.changed() {
        s.set(m, v);
    }
    r.changed()
}
