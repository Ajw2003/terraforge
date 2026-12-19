//! The Inspector in Animate mode: presets, the picked track, key, strip or
//! cut, adding tracks, the shot's settings, render out and Unity export.

use super::{
    CHARACTER, LookThrough, Picked, camera_from_pose, secs, settings_from_weather,
    weather_from_settings,
};
use crate::app::EditorApp;
use crate::help::Note;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Shape, Stroke, Vec2};
use tf_core::glam::Vec3;
use tf_timeline::{CameraPose, Channel, Ease, Place, Settings, Strip, TrackKind};

impl EditorApp {
    pub fn timeline_inspector(&mut self, ui: &mut egui::Ui) {
        // What you need right now: a preset on an empty timeline, then
        // whatever is picked on the Timeline.
        if self.tl.seq.tracks.is_empty() {
            self.presets_section(ui);
            ui.add_space(8.0);
        }
        match self.tl.picked {
            Some(Picked::Item { track, index }) => {
                self.item_section(ui, track, index);
                ui.add_space(8.0);
                self.track_section(ui, track);
            }
            Some(Picked::Track(track)) => self.track_section(ui, track),
            Some(Picked::Cut(i)) => self.cut_section(ui, i),
            None => {
                ui_kit::heading(ui, Kind::Start, "Nothing picked");
                ui.label(
                    RichText::new("Pick a track name, a key or a clip strip on the Timeline to change it here.")
                        .weak(),
                );
            }
        }
        // A render under way stays in view so it can be stopped.
        if self.tl.job.is_some() {
            ui.add_space(8.0);
            ui_kit::heading(ui, Kind::Files, "Render out");
            self.render_section(ui);
        }
        ui.add_space(8.0);

        let sections = Sections::new("animate");
        let summary = match self.tl.seq.tracks.len() {
            0 => "No tracks yet".to_string(),
            1 => "1 track so far".to_string(),
            n => format!("{n} tracks so far"),
        };
        sections.show(ui, "add", Kind::Parts, "Add a track", summary, |ui| {
            self.add_tracks_section(ui)
        });
        let summary = format!("{}, {}", self.tl.seq.name, secs(self.tl.seq.length));
        sections.show(ui, "shot", Kind::Play, "Shot", summary, |ui| {
            self.shot_section(ui)
        });
        if self.tl.job.is_none() {
            sections.show(
                ui,
                "render",
                Kind::Files,
                "Render out",
                "Video or pictures",
                |ui| self.render_section(ui),
            );
        }
        sections.show(ui, "unity", Kind::Files, "Unity", "Export the timeline", |ui| {
            if ui
                .button("Export timeline for Unity")
                .note("Saves timeline.json and the character into the exports folder. The TerraForge Unity tools build a Timeline from it.")
                .clicked()
            {
                self.export_timeline();
            }
        });
    }

    // ---- Presets --------------------------------------------------------

    fn presets_section(&mut self, ui: &mut egui::Ui) {
        ui_kit::heading(ui, Kind::Start, "Start with a preset");
        ui.label(RichText::new("Each one adds tracks you can change. You can undo it.").weak());
        if ui
            .button("Slow push in")
            .note("Adds Camera 1: from this view at 0 s, gliding 15 m forward by the end.")
            .clicked()
        {
            self.preset_push_in();
        }
        if ui
            .button("Turn around the middle")
            .note("Adds Camera 1 circling the character once, or the whole terrain when there is no character.")
            .clicked()
        {
            self.preset_orbit();
        }
        let walk = self.walk_clip();
        let r = ui.add_enabled(walk.is_some(), egui::Button::new("Character walks across"));
        let r = if walk.is_some() {
            r.note("Adds the character walking 12 m across the middle, a camera watching from the side, and the walking clip.")
        } else {
            r.disabled_note("Needs a character with a skeleton and a walking clip. Make one in Characters and Rigging mode.")
        };
        if r.clicked()
            && let Some(clip) = walk
        {
            self.preset_walk(&clip);
        }
    }

    fn walk_clip(&self) -> Option<String> {
        let ch = self.chars.doc.character.as_ref()?;
        ch.skeleton.as_ref()?;
        ch.clips
            .iter()
            .find(|c| c.name.to_lowercase().contains("walk"))
            .map(|c| c.name.clone())
    }

    fn middle(&self) -> Vec3 {
        if self.chars.doc.character.is_some() {
            return self.default_place().position + Vec3::Y * 1.0;
        }
        let size = self.terrain.size();
        let (x, z) = (size.x * 0.5, size.y * 0.5);
        Vec3::new(x, self.terrain.sample(x, z), z)
    }

    fn preset_push_in(&mut self) {
        let start = super::pose_from_camera(&self.camera, None);
        let mut end = start;
        end.position += start.forward() * 15.0;
        let length = self.tl.seq.length;
        self.timeline_change("Added the Slow push in preset", |seq| {
            let mut keys = Channel::default();
            keys.set(0.0, start, Ease::Smooth);
            keys.set(length, end, Ease::Smooth);
            let id = seq.add_track("Camera 1", TrackKind::Camera { keys });
            seq.set_cut(0.0, id);
        });
        self.after_preset();
    }

    fn preset_orbit(&mut self) {
        let centre = self.middle();
        // Close round a character; well back from the whole terrain.
        let (dist, tilt) = if self.chars.doc.character.is_some() {
            (12.0f32, -12.0f32)
        } else {
            (
                self.terrain.size().x.max(self.terrain.size().y) * 0.6,
                -28.0,
            )
        };
        let fov = self.camera.fov_y.to_degrees();
        let length = self.tl.seq.length;
        self.timeline_change("Added the Turn around the middle preset", |seq| {
            let mut keys = Channel::default();
            for k in 0..=4 {
                let turn = k as f32 * 90.0;
                let mut pose = CameraPose {
                    position: Vec3::ZERO,
                    turn,
                    tilt,
                    fov,
                };
                pose.position = centre - pose.forward() * dist;
                keys.set(length * k as f32 / 4.0, pose, Ease::Steady);
            }
            let id = seq.add_track("Camera 1", TrackKind::Camera { keys });
            seq.set_cut(0.0, id);
        });
        self.after_preset();
    }

    fn preset_walk(&mut self, clip: &str) {
        let name = self.character_name();
        let home = self.default_place();
        let length = self.tl.seq.length;
        // Side on, far enough back to see the whole walk.
        let cam = CameraPose {
            position: home.position + Vec3::new(0.0, 1.8, 11.0),
            turn: 0.0,
            tilt: -4.0,
            fov: 55.0,
        };
        let ground = |x: f32, z: f32| self.terrain.sample(x, z);
        let mut cam = cam;
        cam.position.y = cam
            .position
            .y
            .max(ground(cam.position.x, cam.position.z) + 1.7);
        let from = home.position - Vec3::X * 6.0;
        let to = home.position + Vec3::X * 6.0;
        let lift = home.position.y - ground(home.position.x, home.position.z);
        // One key every 2 m, so the walk follows the ground over hills.
        const STEPS: usize = 6;
        let path: Vec<Vec3> = (0..=STEPS)
            .map(|i| {
                let p = from.lerp(to, i as f32 / STEPS as f32);
                Vec3::new(p.x, ground(p.x, p.z) + lift, p.z)
            })
            .collect();
        let clip = clip.to_string();
        self.timeline_change(format!("Added the {name} walks across preset"), |seq| {
            let mut keys = Channel::default();
            keys.set(0.0, cam, Ease::Smooth);
            let id = seq.add_track("Camera 1", TrackKind::Camera { keys });
            seq.set_cut(0.0, id);
            let mut places = Channel::default();
            for (i, &position) in path.iter().enumerate() {
                let place = Place {
                    position,
                    turn: 90.0,
                    size: 1.0,
                };
                places.set(length * i as f32 / STEPS as f32, place, Ease::Steady);
            }
            seq.add_track(
                format!("{name}: position"),
                TrackKind::Place {
                    target: CHARACTER,
                    keys: places,
                },
            );
            let strip = Strip::new(&clip, 0.0, length, true);
            seq.add_track(
                format!("{name}: clips"),
                TrackKind::Clips {
                    target: CHARACTER,
                    strips: vec![strip],
                },
            );
        });
        self.after_preset();
    }

    fn after_preset(&mut self) {
        self.tl.picked = self.tl.seq.cameras().next().map(|t| Picked::Track(t.id));
        self.seek(0.0);
        self.set_look_through(LookThrough::ShotCamera);
        self.message = format!("{} Press Play (Space) to watch it.", self.message);
    }

    // ---- Picked item ----------------------------------------------------

    fn item_section(&mut self, ui: &mut egui::Ui, track: u32, index: usize) {
        let Some(t) = self.tl.seq.track(track) else {
            return;
        };
        if let TrackKind::Clips { strips, .. } = &t.kind {
            if let Some(s) = strips.get(index).cloned() {
                self.strip_section(ui, track, index, s);
            }
            return;
        }
        if let TrackKind::Sound { strips } = &t.kind {
            if let Some(s) = strips.get(index).cloned() {
                self.sound_strip_section(ui, track, index, s);
            }
            return;
        }
        let time = t.key_times().get(index).copied().unwrap_or(0.0);
        let ease = t.ease_of(index).unwrap_or_default();
        ui_kit::heading(ui, Kind::Start, &format!("Picked: key at {}", secs(time)));
        ui.label(format!("On {}", t.name));

        let mut new_time = time;
        ui.horizontal(|ui| {
            ui.label("Time");
            let r = ui.add(
                egui::DragValue::new(&mut new_time)
                    .range(0.0..=self.tl.seq.length)
                    .speed(1.0 / self.tl.seq.fps as f64)
                    .suffix(" s"),
            );
            self.timeline_drag(&r, "Moved a key");
        });
        if (new_time - time).abs() > 1e-5 {
            let t2 = self.tl.seq.snap(new_time);
            if let Some(i) = self
                .tl
                .seq
                .track_mut(track)
                .and_then(|tr| tr.move_item(index, t2))
            {
                self.tl.picked = Some(Picked::Item { track, index: i });
                self.seek(t2);
            }
        }

        ui.label("How it moves to the next key");
        for e in Ease::ALL {
            ui.horizontal(|ui| {
                ease_picture(ui, e, e == ease);
                let r = ui
                    .selectable_label(
                        e == ease,
                        if e == ease {
                            format!("{} (in use)", e.label())
                        } else {
                            e.label().into()
                        },
                    )
                    .note(e.help());
                if r.clicked() && e != ease {
                    self.set_key_ease(track, index, e);
                }
            });
        }
        if ui
            .button("Remove key")
            .note("Takes this key away. Key: Delete. You can undo it.")
            .clicked()
        {
            self.remove_picked();
        }
    }

    fn strip_section(&mut self, ui: &mut egui::Ui, track: u32, index: usize, s: Strip) {
        ui_kit::heading(ui, Kind::Start, &format!("Picked: {} strip", s.clip));
        let clip_len = self
            .chars
            .doc
            .character
            .as_ref()
            .and_then(|c| tf_timeline::pose::clip_length(c, &s.clip));
        if clip_len.is_none() {
            ui.label(
                RichText::new(
                    "Missing: the character has no clip with this name, so nothing plays.",
                )
                .color(ui.visuals().warn_fg_color),
            );
        }
        let len = self.tl.seq.length;
        let mut e = s.clone();
        let row = |ui: &mut egui::Ui,
                   app: &mut Self,
                   label: &str,
                   value: &mut f32,
                   range: std::ops::RangeInclusive<f32>,
                   suffix: &str,
                   help: &str| {
            ui.horizontal(|ui| {
                ui.label(label);
                let r = ui
                    .add(
                        egui::DragValue::new(value)
                            .range(range)
                            .speed(0.02)
                            .suffix(suffix),
                    )
                    .note(help);
                app.timeline_drag(&r, &format!("Changed the {} strip", s.clip));
            });
        };
        row(
            ui,
            self,
            "Starts at",
            &mut e.start,
            0.0..=len,
            " s",
            "Where the strip begins on the Timeline.",
        );
        row(
            ui,
            self,
            "Lasts",
            &mut e.length,
            0.05..=len.max(0.05),
            " s",
            "How long it plays on the Timeline.",
        );
        row(
            ui,
            self,
            "Speed",
            &mut e.speed,
            0.1..=4.0,
            " x",
            "1 x is the clip's own speed.",
        );
        row(
            ui,
            self,
            "Fade in",
            &mut e.blend_in,
            0.0..=e.length,
            " s",
            "Blends in from the pose before. Strips that overlap fade into each other by themselves.",
        );
        row(
            ui,
            self,
            "Fade out",
            &mut e.blend_out,
            0.0..=e.length,
            " s",
            "Blends back to the pose at the end, when no strip follows.",
        );
        let lr = ui
            .checkbox(&mut e.looping, "Loop the clip")
            .note("On: starts the clip again at its end. Off: holds its last frame.");
        self.timeline_drag(&lr, &format!("Changed the {} strip", s.clip));
        egui::CollapsingHeader::new("Advanced")
            .id_salt("strip_adv")
            .show(ui, |ui| {
                let max = clip_len.unwrap_or(10.0);
                row(
                    ui,
                    self,
                    "Clip starts at",
                    &mut e.clip_in,
                    0.0..=max,
                    " s",
                    "Skips the start of the clip.",
                );
            });
        if e != s {
            let start_moved = (e.start - s.start).abs() > 1e-6;
            if let Some(TrackKind::Clips { strips, .. }) =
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
        if ui
            .button("Remove strip")
            .note("Key: Delete. You can undo it.")
            .clicked()
        {
            self.remove_picked();
        }
    }

    fn cut_section(&mut self, ui: &mut egui::Ui, i: usize) {
        let Some(cut) = self.tl.seq.cuts.get(i).copied() else {
            return;
        };
        let name = self
            .tl
            .seq
            .track(cut.camera)
            .map(|t| t.name.clone())
            .unwrap_or_default();
        ui_kit::heading(
            ui,
            Kind::Start,
            &format!("Picked: cut to {name} at {}", secs(cut.time)),
        );
        let cams: Vec<(u32, String)> = self
            .tl
            .seq
            .cameras()
            .map(|t| (t.id, t.name.clone()))
            .collect();
        ui.label("Camera after the cut");
        for (id, cname) in cams {
            if ui.selectable_label(id == cut.camera, &cname).clicked() && id != cut.camera {
                self.timeline_change(format!("Cut to {cname} at {}", secs(cut.time)), |seq| {
                    seq.cuts[i].camera = id;
                });
            }
        }
        if ui
            .button("Remove cut")
            .note("Key: Delete. You can undo it.")
            .clicked()
        {
            self.remove_picked();
        }
    }

    // ---- Picked track ---------------------------------------------------

    fn track_section(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(track) = self.tl.seq.track(id) else {
            return;
        };
        let name = track.name.clone();
        if !matches!(self.tl.picked, Some(Picked::Item { .. })) {
            ui_kit::heading(ui, Kind::Start, &format!("Picked: {name}"));
        } else {
            ui_kit::heading(ui, Kind::Parts, &name);
        }
        let t = self.tl.seq.snap(self.tl.play.time);
        ui.label(
            RichText::new(format!(
                "Changes below set a key at the play head, {}.",
                secs(t)
            ))
            .weak(),
        );
        match track.kind.clone() {
            TrackKind::Camera { keys } => self.camera_track_section(ui, id, &name, &keys, t),
            TrackKind::Place { keys, target } => {
                let home = self
                    .home_place(&target)
                    .unwrap_or_else(|| self.default_place());
                let place = keys.sample(t).unwrap_or(home);
                let mut p = place;
                let drag = |ui: &mut egui::Ui,
                            app: &mut Self,
                            label: &str,
                            v: &mut f32,
                            speed: f64,
                            suffix: &str| {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        let r = ui.add(
                            egui::DragValue::new(v)
                                .speed(speed)
                                .max_decimals(2)
                                .suffix(suffix),
                        );
                        app.timeline_drag(&r, &format!("Moved {name} at {}", secs(t)));
                    });
                };
                drag(ui, self, "Across (x)", &mut p.position.x, 0.1, " m");
                drag(ui, self, "Up (y)", &mut p.position.y, 0.05, " m");
                drag(ui, self, "Along (z)", &mut p.position.z, 0.1, " m");
                drag(ui, self, "Turn", &mut p.turn, 1.0, "°");
                drag(ui, self, "Size", &mut p.size, 0.01, " x");
                p.size = p.size.clamp(0.05, 20.0);
                if p != place {
                    self.set_key_now(id, t, KeyValue::Place(p));
                }
                if ui
                    .button("Stand on the ground here")
                    .note("Sets Up (y) so it stands on the terrain at this spot, as a key at the play head.")
                    .clicked()
                {
                    let mut g = place;
                    let lift = home.position.y
                        - self.terrain.sample(home.position.x, home.position.z);
                    g.position.y = self.terrain.sample(g.position.x, g.position.z) + lift;
                    self.timeline_change(format!("Put {name} on the ground at {}", secs(t)), |seq| {
                        if let Some(TrackKind::Place { keys, .. }) = seq.track_mut(id).map(|t| &mut t.kind) {
                            keys.set(t, g, Ease::default());
                        }
                    });
                }
            }
            TrackKind::Clips { strips, .. } => self.clips_track_section(ui, id, &strips, t),
            TrackKind::Scene { keys } => self.weather_track_section(ui, id, &keys, t),
            TrackKind::Pose { keys, .. } => {
                let text = match keys.sample(t) {
                    Some(key) => format!("{} bones keyed at the play head.", key.bones.len()),
                    None => "No key at the play head.".to_string(),
                };
                ui.label(RichText::new(text).weak());
                ui.label("Turn a bone with the Turn tool in the 3D view to key the pose here.");
            }
            TrackKind::Sound { strips } => self.sound_track_section(ui, id, &strips, t),
        }
        egui::CollapsingHeader::new("Advanced").id_salt(("track_adv", id)).show(ui, |ui| {
            if let Some(new_name) = name_field(ui, ("track_name", id), &name) {
                self.timeline_change(format!("Renamed {name} to {new_name}"), |seq| {
                    if let Some(t) = seq.track_mut(id) {
                        t.name = new_name.clone();
                    }
                });
            }
            if ui
                .button("Remove this track")
                .note("Takes the whole track away, with its keys. Cuts to it go too. You can undo it.")
                .clicked()
            {
                self.tl.picked = Some(Picked::Track(id));
                self.remove_picked();
            }
        });
    }

    /// A Weather track: presets first, then the main settings, the rest
    /// under Advanced. Every change is a key at the play head.
    fn weather_track_section(
        &mut self,
        ui: &mut egui::Ui,
        id: u32,
        keys: &Channel<Settings>,
        t: f32,
    ) {
        let before = keys
            .sample(t)
            .map(|s| weather_from_settings(&self.weather, &s))
            .unwrap_or(self.weather);
        let mut w = before;
        let label = format!("Changed the weather at {}", secs(t));
        // A preset button is one undo step of its own; sliders are drags.
        let mut preset: Option<&str> = None;
        ui.label("Time of day");
        ui.horizontal_wrapped(|ui| {
            for p in tf_weather::TimePreset::ALL {
                let hour = p.hour(&w);
                if ui
                    .button(p.label())
                    .note(format!("Sets {} as a key here.", tf_weather::clock(hour)))
                    .clicked()
                {
                    w.time_of_day = hour;
                    preset = Some(p.label());
                }
            }
        });
        ui.label("Weather");
        ui.horizontal_wrapped(|ui| {
            for p in tf_weather::WeatherPreset::ALL {
                if ui.button(p.label()).note(p.help()).clicked() {
                    p.apply(&mut w);
                    preset = Some(p.label());
                }
            }
        });
        let slider = |ui: &mut egui::Ui,
                      app: &mut Self,
                      name: &str,
                      v: &mut f32,
                      range: std::ops::RangeInclusive<f32>,
                      suffix: &str| {
            let r = crate::app::labeled(ui, name, egui::Slider::new(v, range).suffix(suffix));
            app.timeline_drag(&r, &label);
        };
        let mut hours = w.time_of_day;
        slider(ui, self, "Time of day", &mut hours, 0.0..=24.0, " h");
        w.time_of_day = hours.rem_euclid(24.0);
        ui.label(RichText::new(format!("{} o'clock", tf_weather::clock(w.time_of_day))).weak());
        let pct = |ui: &mut egui::Ui, app: &mut Self, name: &str, v: &mut f32| {
            let mut p = *v * 100.0;
            slider(ui, app, name, &mut p, 0.0..=100.0, " %");
            *v = p / 100.0;
        };
        pct(ui, self, "Clouds", &mut w.clouds);
        pct(ui, self, "Fog", &mut w.fog);
        pct(ui, self, "Rain", &mut w.rain);
        pct(ui, self, "Snow", &mut w.snow);
        egui::CollapsingHeader::new("Advanced weather")
            .id_salt(("weather_adv", id))
            .show(ui, |ui| {
                let mut v = w.wind_speed;
                slider(ui, self, "Wind speed", &mut v, 0.0..=30.0, " m/s");
                w.wind_speed = v;
                let mut v = w.wind_from;
                slider(ui, self, "Wind from", &mut v, 0.0..=360.0, "°");
                w.wind_from = v;
                let mut v = w.gusts * 100.0;
                slider(ui, self, "Gusts", &mut v, 0.0..=100.0, " %");
                w.gusts = v / 100.0;
                let mut v = w.fog_height;
                slider(ui, self, "Fog height", &mut v, 1.0..=200.0, " m");
                w.fog_height = v;
                ui.label(
                    RichText::new(
                        "Sunrise, sunset and the sun's path come from Sky and Weather mode.",
                    )
                    .weak(),
                );
            });
        if let Some(p) = preset {
            let v = settings_from_weather(&w);
            self.timeline_change(format!("Set the weather to {p} at {}", secs(t)), |seq| {
                if let Some(TrackKind::Scene { keys }) = seq.track_mut(id).map(|t| &mut t.kind) {
                    set_scene_key(keys, t, v);
                }
            });
        } else if w != before {
            self.set_key_now(id, t, KeyValue::Scene(settings_from_weather(&w)));
        }
        ui.label(
            RichText::new("Time of day and wind direction turn the short way round between keys.")
                .weak(),
        );
    }

    fn camera_track_section(
        &mut self,
        ui: &mut egui::Ui,
        id: u32,
        name: &str,
        keys: &Channel<CameraPose>,
        t: f32,
    ) {
        if self.tl.moved_not_keyed {
            ui.label(
                RichText::new("Not keyed: you moved the shot camera. Press Key camera to keep this view, or Back to the shot.")
                    .color(ui.visuals().warn_fg_color),
            );
            if ui
                .button("Back to the shot")
                .note("Puts the view back to what the keys say. Nothing changes.")
                .clicked()
            {
                self.tl.moved_not_keyed = false;
                self.tl.shot_shown = None;
            }
        }
        if ui
            .button(RichText::new("Key camera from this view").strong())
            .note("Sets a key at the play head from where the 3D view looks now. Key: K. You can undo it.")
            .clicked()
        {
            self.key_camera(id);
        }
        let shot_here = self.tl.seq.shot_camera(t) == Some(id);
        let cut = ui.add_enabled(!shot_here, egui::Button::new("Cut to this camera here"));
        let cut = if shot_here {
            cut.disabled_note("The shot already uses this camera at the play head.")
        } else {
            cut.note(
                "From the play head on, the movie is seen through this camera. You can undo it.",
            )
        };
        if cut.clicked() {
            self.timeline_change(format!("Cut to {name} at {}", secs(t)), |seq| {
                seq.set_cut(t, id)
            });
        }
        if ui
            .button("Look through this camera")
            .note("Shows its view at the play head in the 3D view. Nothing changes.")
            .clicked()
            && let Some(pose) = keys.sample(t)
        {
            self.set_look_through(LookThrough::FreeView);
            if self.tl.free_camera.is_none() {
                self.tl.free_camera = Some(self.camera.clone());
            }
            self.camera = camera_from_pose(&pose, &self.camera);
            self.message = format!(
                "Showing {name} at {}. Press Free view at the top of the Timeline to get your own view back.",
                secs(t)
            );
        }
        let Some(pose) = keys.sample(t) else { return };
        let mut fov = pose.fov;
        let r = crate::app::labeled(
            ui,
            "Lens: field of view (°)",
            egui::Slider::new(&mut fov, 10.0..=100.0),
        )
        .note("Smaller is zoomed in, like a long lens. Unity uses the same number.");
        self.timeline_drag(&r, &format!("Changed the lens of {name} at {}", secs(t)));
        if (fov - pose.fov).abs() > 1e-4 {
            self.set_key_now(id, t, KeyValue::Camera(CameraPose { fov, ..pose }));
            if self.tl.look == LookThrough::ShotCamera {
                self.tl.shot_shown = None;
            }
        }
        ui.label(
            RichText::new(match keys.len() {
                1 => "1 key.".to_string(),
                n => format!("{n} keys."),
            })
            .weak(),
        );
    }

    fn clips_track_section(&mut self, ui: &mut egui::Ui, id: u32, strips: &[Strip], t: f32) {
        let Some(ch) = self.chars.doc.character.clone() else {
            ui.label("Bring in a character in Characters and Rigging mode first.");
            return;
        };
        if ch.clips.is_empty() {
            ui.label("This character has no clips yet. Add starter clips in Characters and Rigging mode.");
            return;
        }
        ui.label(format!(
            "{} strips. Add a clip at the play head:",
            strips.len()
        ));
        for clip in &ch.clips {
            ui.horizontal(|ui| {
                let r = ui.button("Add").note(format!(
                    "Puts {} on the Timeline at {}. If it overlaps a strip before it, the two fade into each other.",
                    clip.name,
                    secs(t)
                ));
                ui.label(format!("{} ({}{})", clip.name, secs(clip.length), if clip.looping { ", loops" } else { "" }));
                if r.clicked() {
                    let length = if clip.looping { clip.length.max(2.0) } else { clip.length.max(0.1) };
                    let length = length.min((self.tl.seq.length - t).max(0.1));
                    let strip = Strip::new(&clip.name, t, length, clip.looping);
                    let mut index = 0;
                    self.timeline_change(format!("Added the {} strip at {}", clip.name, secs(t)), |seq| {
                        if let Some(TrackKind::Clips { strips, .. }) = seq.track_mut(id).map(|t| &mut t.kind) {
                            index = strips.partition_point(|s| s.start <= t);
                            strips.insert(index, strip);
                        }
                    });
                    self.tl.picked = Some(Picked::Item { track: id, index });
                }
            });
        }
    }

    /// Set a key at `t` during a slider drag (the drag gives the History line).
    fn set_key_now(&mut self, id: u32, t: f32, value: KeyValue) {
        let Some(track) = self.tl.seq.track_mut(id) else {
            return;
        };
        match (&mut track.kind, value) {
            (TrackKind::Camera { keys }, KeyValue::Camera(v)) => {
                keys.set(t, v, Ease::default());
            }
            (TrackKind::Place { keys, .. }, KeyValue::Place(v)) => {
                keys.set(t, v, Ease::default());
            }
            (TrackKind::Scene { keys }, KeyValue::Scene(v)) => set_scene_key(keys, t, v),
            _ => {}
        }
        if let Some(d) = &mut self.tl.edit {
            d.moved = true;
        }
    }

    // ---- Adding tracks and the shot ------------------------------------

    fn add_tracks_section(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Camera from this view")
            .note("A new camera with one key at the play head, where the 3D view looks now.")
            .clicked()
        {
            self.add_camera_track();
        }
        let has_char = self.chars.doc.character.is_some();
        let rigged = self
            .chars
            .doc
            .character
            .as_ref()
            .is_some_and(|c| c.skeleton.is_some());
        let r = ui.add_enabled(rigged, egui::Button::new("Character clips"));
        let r = if rigged {
            r.note("Plays and blends the character's animation clips.")
        } else {
            r.disabled_note(
                "Needs a character with a skeleton. Make one in Characters and Rigging mode.",
            )
        };
        if r.clicked() {
            self.add_clips_track();
        }
        let r = ui.add_enabled(has_char, egui::Button::new("Character position"));
        let r = if has_char {
            r.note("Moves, turns and sizes the character over time.")
        } else {
            r.disabled_note("Needs a character. Bring one in in Characters and Rigging mode.")
        };
        if r.clicked() {
            self.add_place_track();
        }
        let object = self.picked_object();
        let r = ui.add_enabled(
            object.is_some(),
            egui::Button::new("Picked object position"),
        );
        let r = match object {
            Some(id) => r.note(format!(
                "Moves, turns and sizes {} over time.",
                self.target_name(&tf_timeline::Target::Object(id))
            )),
            None => r.disabled_note("Pick one placed object with the Select tool first."),
        };
        if r.clicked() {
            self.add_object_track();
        }
        if ui
            .button("Weather")
            .note("Keys the time of day, clouds, fog, rain, snow and wind over time. Starts from the weather set in Sky and Weather mode.")
            .clicked()
        {
            self.add_scene_track();
        }
        if ui
            .button("Sound")
            .note("A track for music, voices and sound effects. They play with the Timeline and go into movies.")
            .clicked()
        {
            self.add_sound_track();
        }
    }

    fn shot_section(&mut self, ui: &mut egui::Ui) {
        let current = self.tl.seq.name.clone();
        if let Some(name) = name_field(ui, "shot_name", &current) {
            self.timeline_change(format!("Renamed the shot to {name}"), |seq| {
                seq.name = name.clone()
            });
        }
        let mut length = self.tl.seq.length;
        let r = crate::app::labeled(
            ui,
            "Length (s)",
            egui::Slider::new(&mut length, 1.0..=120.0).logarithmic(true),
        )
        .note("How long the shot runs. Keys after the end stay but do not play.");
        self.timeline_drag(&r, "Changed the shot length");
        if (length - self.tl.seq.length).abs() > 1e-4 {
            self.tl.seq.length = length;
            self.tl.play.time = self.tl.play.time.min(length);
        }
        ui.label("Frames per second");
        ui.horizontal(|ui| {
            for fps in [24, 25, 30, 60] {
                let on = self.tl.seq.fps == fps;
                if ui
                    .selectable_label(
                        on,
                        if on {
                            format!("{fps} (in use)")
                        } else {
                            fps.to_string()
                        },
                    )
                    .note(match fps {
                        24 => "Film.",
                        25 => "TV in Europe.",
                        30 => "Video and most games.",
                        _ => "Smooth motion; twice the frames to render.",
                    })
                    .clicked()
                    && !on
                {
                    self.timeline_change(
                        format!("Set the shot to {fps} frames per second"),
                        |seq| seq.fps = fps,
                    );
                }
            }
        });
    }
}

/// A name box that changes the name once, when you press Enter or leave it.
fn name_field(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    current: &str,
) -> Option<String> {
    let id = ui.scope_id().with(salt);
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
        None
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
        let buf = buf.trim().to_string();
        (r.lost_focus() && !buf.is_empty() && buf != current).then_some(buf)
    }
}

enum KeyValue {
    Camera(CameraPose),
    Place(Place),
    Scene(Settings),
}

/// A small picture of an ease: how the value travels from one key to the next.
fn ease_picture(ui: &mut egui::Ui, ease: Ease, on: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::hover());
    let p = ui.painter_at(rect);
    let colour = if on {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().weak_text_color()
    };
    p.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    let r = rect.shrink(3.0);
    let pts: Vec<Pos2> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            let v = ease.shape(t);
            Pos2::new(r.left() + t * r.width(), r.bottom() - v * r.height())
        })
        .collect();
    p.add(Shape::line(
        pts,
        Stroke::new(if on { 2.0 } else { 1.5 }, colour),
    ));
    let _ = Color32::WHITE;
}

/// Sets a scene key at `t`, keeping settings this editor does not show.
fn set_scene_key(keys: &mut Channel<Settings>, t: f32, v: Settings) {
    let mut all = keys.sample(t).map(|s| s.0).unwrap_or_default();
    for s in v.0 {
        match all.iter_mut().find(|x| x.name == s.name) {
            Some(x) => *x = s,
            None => all.push(s),
        }
    }
    keys.set(t, Settings::new(all), Ease::default());
}
