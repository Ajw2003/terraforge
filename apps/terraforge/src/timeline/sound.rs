//! Sound tracks on the Timeline: adding a track, adding sounds at the play
//! head, and the picked sound strip's settings.

use super::{Picked, secs};
use crate::app::EditorApp;
use crate::help::Note;
use crate::ui_kit::{self, Kind};
use eframe::egui::{self, RichText};
use tf_timeline::{SoundStrip, TrackKind};

impl EditorApp {
    pub fn add_sound_track(&mut self) {
        let n = self
            .tl
            .seq
            .tracks
            .iter()
            .filter(|t| matches!(t.kind, TrackKind::Sound { .. }))
            .count();
        let name = if n == 0 {
            "Sound".to_string()
        } else {
            format!("Sound {}", n + 1)
        };
        let mut new_id = 0;
        self.timeline_change(format!("Added {name} track"), |seq| {
            new_id = seq.add_track(name.clone(), TrackKind::Sound { strips: Vec::new() });
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    /// Puts the scene sound `sound` on track `id` at `t`, as one undo step.
    pub fn add_sound_strip(&mut self, id: u32, sound: &str, t: f32) {
        let seconds = self
            .sound
            .store
            .sound(sound)
            .map(|d| d.seconds())
            .unwrap_or(1.0);
        let length = seconds.max(0.05).min((self.tl.seq.length - t).max(0.05));
        let strip = SoundStrip::new(sound, t, length);
        let mut index = 0;
        self.timeline_change(format!("Added the sound {sound} at {}", secs(t)), |seq| {
            if let Some(TrackKind::Sound { strips }) = seq.track_mut(id).map(|t| &mut t.kind) {
                index = strips.partition_point(|s| s.start <= t);
                strips.insert(index, strip);
            }
        });
        self.tl.picked = Some(Picked::Item { track: id, index });
    }

    pub(super) fn sound_track_section(
        &mut self,
        ui: &mut egui::Ui,
        id: u32,
        strips: &[SoundStrip],
        t: f32,
    ) {
        ui.label(format!(
            "{} sounds on this track. Add one at the play head, {}:",
            strips.len(),
            secs(t)
        ));
        if ui
            .button("Add a sound file...")
            .note("Pick a WAV, OGG, MP3 or FLAC file. It is kept inside the scene file.")
            .clicked()
            && let Some(path) = self.pick_sound_file()
        {
            match self.bring_in_sound_file(&path) {
                Ok(name) => self.add_sound_strip(id, &name, t),
                Err(e) => {
                    self.message = format!("Could not bring in the sound. {e}");
                    self.notices.push(self.message.clone());
                }
            }
        }
        let library: Vec<String> = self.sound.library.iter().map(|l| l.file.clone()).collect();
        if !library.is_empty() {
            ui.label(RichText::new("From the Library (made in Sound mode):").weak());
            ui.horizontal_wrapped(|ui| {
                for file in library {
                    if ui
                        .button(&file)
                        .note(format!("Puts {file} on the Timeline at {}.", secs(t)))
                        .clicked()
                    {
                        match self.library_sound_to_scene(&file) {
                            Ok(name) => self.add_sound_strip(id, &name, t),
                            Err(e) => self.message = format!("Could not use {file}. {e}"),
                        }
                    }
                }
            });
        }
        let used: Vec<String> = self.sound.store.names().map(String::from).collect();
        if !used.is_empty() {
            ui.label(RichText::new("Already in this scene:").weak());
            ui.horizontal_wrapped(|ui| {
                for name in used {
                    if ui
                        .button(&name)
                        .note(format!("Puts {name} on the Timeline at {}.", secs(t)))
                        .clicked()
                    {
                        self.add_sound_strip(id, &name, t);
                    }
                }
            });
        }
    }

    pub(super) fn sound_strip_section(
        &mut self,
        ui: &mut egui::Ui,
        track: u32,
        index: usize,
        s: SoundStrip,
    ) {
        ui_kit::heading(ui, Kind::Start, &format!("Picked: the sound {}", s.sound));
        let file_len = self.sound.store.sound(&s.sound).ok().map(|d| d.seconds());
        if file_len.is_none() {
            ui.label(
                RichText::new("Missing: this sound is not in the scene, so nothing plays.")
                    .color(ui.visuals().warn_fg_color),
            );
        }
        let len = self.tl.seq.length;
        let mut e = s.clone();
        let label = format!("Changed the sound {}", s.sound);
        let row = |ui: &mut egui::Ui,
                   app: &mut Self,
                   name: &str,
                   value: &mut f32,
                   range: std::ops::RangeInclusive<f32>,
                   suffix: &str,
                   help: &str| {
            ui.horizontal(|ui| {
                ui.label(name);
                let r = ui
                    .add(
                        egui::DragValue::new(value)
                            .range(range)
                            .speed(0.02)
                            .suffix(suffix),
                    )
                    .note(help);
                app.timeline_drag(&r, &label);
            });
        };
        row(
            ui,
            self,
            "Starts at",
            &mut e.start,
            0.0..=len,
            " s",
            "Where the sound begins on the Timeline.",
        );
        row(
            ui,
            self,
            "Lasts",
            &mut e.length,
            0.05..=len.max(0.05),
            " s",
            "How long it plays on the Timeline. A sound that doesn't loop stops at its own end.",
        );
        let mut pct = e.volume * 100.0;
        row(
            ui,
            self,
            "Volume",
            &mut pct,
            0.0..=100.0,
            " %",
            "How loud this sound plays.",
        );
        e.volume = pct / 100.0;
        row(
            ui,
            self,
            "Fade in",
            &mut e.fade_in,
            0.0..=e.length,
            " s",
            "Rises from silence at the start.",
        );
        row(
            ui,
            self,
            "Fade out",
            &mut e.fade_out,
            0.0..=e.length,
            " s",
            "Falls to silence at the end.",
        );
        let lr = ui.checkbox(&mut e.looping, "Loop the sound").note(
            "On: starts the sound again at its end until the strip ends. Off: plays it once.",
        );
        self.timeline_drag(&lr, &label);

        // Plays from: everywhere, or a placed sound's spot.
        let current = e
            .from
            .and_then(|id| self.sound.doc.source(id))
            .map_or_else(|| "Everywhere".to_string(), |s| s.name.clone());
        let sources: Vec<(u64, String)> = self
            .sound
            .doc
            .sources
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect();
        ui.horizontal(|ui| {
            ui.label("Plays from");
            egui::ComboBox::from_id_salt(("sound_from", track, index))
                .selected_text(current)
                .show_ui(ui, |ui| {
                    let r = ui
                        .selectable_value(&mut e.from, None, "Everywhere")
                        .note("The same in both ears wherever the camera is, like music.");
                    self.timeline_drag(&r, &label);
                    for (id, name) in sources {
                        let r = ui.selectable_value(&mut e.from, Some(id), name).note(
                            "From this placed sound's spot, quieter as the camera moves away.",
                        );
                        self.timeline_drag(&r, &label);
                    }
                });
        });
        egui::CollapsingHeader::new("Advanced")
            .id_salt("sound_strip_adv")
            .show(ui, |ui| {
                let max = file_len.unwrap_or(10.0);
                row(
                    ui,
                    self,
                    "Sound starts at",
                    &mut e.trim,
                    0.0..=max,
                    " s",
                    "Skips the start of the sound.",
                );
            });
        if e != s {
            let start_moved = (e.start - s.start).abs() > 1e-6;
            if let Some(TrackKind::Sound { strips }) =
                self.tl.seq.track_mut(track).map(|t| &mut t.kind)
                && let Some(slot) = strips.get_mut(index)
            {
                *slot = e.clone();
            }
            if start_moved
                && let Some(i) = self
                    .tl
                    .seq
                    .track_mut(track)
                    .and_then(|t| t.move_item(index, e.start))
            {
                self.tl.picked = Some(Picked::Item { track, index: i });
            }
        }
        ui.horizontal(|ui| {
            if ui
                .button("Play this sound")
                .note("Plays the sound once, as it is set here, without the Timeline.")
                .clicked()
                && let Ok(data) = self.sound.store.sound(&s.sound)
            {
                self.sound
                    .preview(data, tf_sound::Place::Everywhere, s.volume);
            }
            if ui
                .button("Remove sound")
                .note("Key: Delete. You can undo it.")
                .clicked()
            {
                self.remove_picked();
            }
        });
    }
}
