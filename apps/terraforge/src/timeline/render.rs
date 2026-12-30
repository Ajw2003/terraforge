//! Render out (a video or a folder of pictures, one frame at a time while
//! the editor keeps running) and the Unity timeline export.

use super::{CHARACTER, camera_from_pose, secs};
use crate::app::EditorApp;
use crate::help::Note;
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tf_movie::{Format, MovieWriter};
use tf_render::ViewportRenderer;
use tf_timeline::Target;
use tf_timeline::unity::TargetInfo;

/// Picture sizes offered first. Width × height in pixels.
pub const SIZES: [(u32, u32, &str); 3] = [
    (1280, 720, "1280 × 720 (HD)"),
    (1920, 1080, "1920 × 1080 (Full HD)"),
    (3840, 2160, "3840 × 2160 (4K)"),
];

/// How long each editor frame may spend rendering movie frames.
const BUDGET: Duration = Duration::from_millis(60);

pub struct RenderSettings {
    pub size: usize,
    pub format: Format,
    /// Render only part of the shot.
    pub part: bool,
    pub from: f32,
    pub to: f32,
    /// Found once: ffmpeg's place, or None.
    pub ffmpeg: Option<PathBuf>,
    /// Mix the scene's sound into the movie (MP4), or write it beside it.
    pub sound: bool,
}

impl Default for RenderSettings {
    fn default() -> Self {
        let ffmpeg = tf_movie::find_ffmpeg();
        Self {
            size: 0,
            format: if ffmpeg.is_some() {
                Format::Mp4
            } else {
                Format::Avi
            },
            part: false,
            from: 0.0,
            to: 0.0,
            ffmpeg,
            sound: true,
        }
    }
}

pub struct RenderJob {
    writer: Option<MovieWriter>,
    next: u32,
    last: u32,
    first: u32,
    width: u32,
    height: u32,
    path: PathBuf,
    started: Instant,
    /// The MP4's sound, mixed before the first frame; removed at the end.
    sound_file: Option<PathBuf>,
}

impl RenderJob {
    pub fn progress(&self) -> f32 {
        (self.next - self.first) as f32 / (self.last - self.first + 1).max(1) as f32
    }
}

/// A name safe to use in a file name.
pub fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "shot".into() } else { s }
}

fn exports() -> PathBuf {
    std::env::current_dir().unwrap_or_default().join("exports")
}

impl EditorApp {
    fn movie_path(&self) -> PathBuf {
        let stem = file_safe(&self.tl.seq.name);
        let dir = exports().join("movies");
        match self.tl.render.format.extension() {
            Some(ext) => dir.join(format!("{stem}.{ext}")),
            None => dir.join(stem),
        }
    }

    pub fn render_section(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.tl.job {
            let done = job.next - job.first;
            let total = job.last - job.first + 1;
            ui.add(
                egui::ProgressBar::new(job.progress())
                    .text(format!("Rendering frame {done} of {total}")),
            );
            ui.label(RichText::new(format!("Saving to {}", job.path.display())).weak());
            if ui
                .button("Stop rendering")
                .note("Stops now. A video stops at the frames made so far; pictures already saved stay.")
                .clicked()
            {
                self.stop_render(true);
            }
            return;
        }
        let r = &mut self.tl.render;
        ui.label("Picture size");
        for (i, (_, _, label)) in SIZES.iter().enumerate() {
            let on = r.size == i;
            ui.radio_value(
                &mut r.size,
                i,
                if on {
                    format!("{label} (in use)")
                } else {
                    label.to_string()
                },
            );
        }
        ui.label("Save as");
        for f in Format::ALL {
            let on = r.format == f;
            ui.radio_value(
                &mut r.format,
                f,
                if on {
                    format!("{} (in use)", f.label())
                } else {
                    f.label().to_string()
                },
            )
            .note(f.help());
        }
        if r.format == Format::Mp4 && r.ffmpeg.is_none() {
            ui.label(
                RichText::new("Missing: ffmpeg was not found, so MP4 cannot be made. Put ffmpeg next to TerraForge, or pick Video (.avi).")
                    .color(ui.visuals().warn_fg_color),
            );
        }
        let sound_help = match self.tl.render.format {
            Format::Mp4 => {
                "Puts the placed sounds, weather sound and the Timeline's Sound tracks into the movie, heard from the shot camera."
            }
            _ => {
                "Writes the placed sounds, weather sound and the Timeline's Sound tracks as a WAV file beside the movie, heard from the shot camera."
            }
        };
        ui.checkbox(&mut self.tl.render.sound, "Include sound")
            .note(sound_help);
        let length = self.tl.seq.length;
        egui::CollapsingHeader::new("Advanced")
            .id_salt("render_adv")
            .show(ui, |ui| {
                let r = &mut self.tl.render;
                ui.checkbox(&mut r.part, "Render only part of the shot");
                if r.part {
                    if r.to <= 0.0 {
                        r.to = length;
                    }
                    crate::app::labeled(
                        ui,
                        "From (s)",
                        egui::Slider::new(&mut r.from, 0.0..=length),
                    );
                    crate::app::labeled(ui, "To (s)", egui::Slider::new(&mut r.to, 0.0..=length));
                }
            });
        let path = self.movie_path();
        let frames = self.render_range().1 - self.render_range().0 + 1;
        let can = !(self.tl.render.format == Format::Mp4 && self.tl.render.ffmpeg.is_none());
        let b = ui
            .add_enabled(
                can,
                egui::Button::new(RichText::new("Render movie").strong()),
            )
            .disabled_note(
                "MP4 needs ffmpeg, which wasn't found. Pick another format, or install ffmpeg.",
            );
        let b = b.note(format!(
            "Makes {frames} frames at {} frames per second, seen through the shot camera, into {}. The editor keeps working while it renders.",
            self.tl.seq.fps,
            path.display()
        ));
        if b.clicked() {
            self.start_render();
        }
        if self.tl.seq.camera_count() == 0 {
            ui.label(
                RichText::new("There is no camera track yet, so the movie uses the current view.")
                    .weak(),
            );
        }
    }

    fn render_range(&self) -> (u32, u32) {
        // The end time is not rendered, so a 10 s shot at 30 frames per
        // second is 300 frames and 10.00 s long, as films and Unity expect.
        let seq = &self.tl.seq;
        let last = seq.frame_count().saturating_sub(2);
        let r = &self.tl.render;
        if !r.part {
            return (0, last);
        }
        let fps = seq.fps.max(1) as f32;
        let a = ((r.from.min(r.to) * fps).round() as u32).min(last);
        let b = ((r.from.max(r.to) * fps).round() as u32).saturating_sub(1);
        (a, b.clamp(a, last))
    }

    pub fn start_render(&mut self) {
        let (mut w, mut h, _) = SIZES[self.tl.render.size.min(SIZES.len() - 1)];
        if self.tl.render.format == Format::Mp4 {
            w = tf_movie::even(w);
            h = tf_movie::even(h);
        }
        let path = self.movie_path();
        let (first, last) = self.render_range();
        let format = self.tl.render.format;
        // Sound first, so it exists when ffmpeg starts.
        let mut sound_file = None;
        let mut sound_note = String::new();
        if self.tl.render.sound {
            let sound = self.movie_sound(first, last);
            let wav = match format {
                Format::Mp4 => path.with_extension("sound.wav"),
                Format::Avi => path.with_extension("wav"),
                Format::Images => {
                    let stem = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    path.join(format!("{stem}.wav"))
                }
            };
            match tf_sound::save_wav(&wav, &sound, tf_sound::Channels::Stereo) {
                Ok(()) if format == Format::Mp4 => sound_file = Some(wav),
                Ok(()) => sound_note = format!(" The sound is in {}.", wav.display()),
                Err(e) => {
                    let text = format!(
                        "The movie's sound could not be written ({e}), so it will be silent."
                    );
                    self.notices.push(text);
                }
            }
        }
        match MovieWriter::create_with_sound(
            format,
            &path,
            w,
            h,
            self.tl.seq.fps,
            sound_file.as_deref(),
        ) {
            Ok(writer) => {
                self.tl.play.playing = false;
                self.tl.job = Some(RenderJob {
                    writer: Some(writer),
                    next: first,
                    last,
                    first,
                    width: w,
                    height: h,
                    path,
                    started: Instant::now(),
                    sound_file,
                });
                self.message = format!(
                    "Rendering. The editor keeps working; Stop rendering is in the Inspector.{sound_note}"
                );
            }
            Err(e) => {
                if let Some(f) = &sound_file {
                    let _ = std::fs::remove_file(f);
                }
                let text = format!("Could not start the movie {}: {e}.", path.display());
                self.notices.push(text.clone());
                self.message = text;
            }
        }
    }

    /// Stop the render. `by_user`: the user pressed Stop.
    pub fn stop_render(&mut self, by_user: bool) {
        let Some(mut job) = self.tl.job.take() else {
            return;
        };
        if let Some(r) = self.renderer.as_mut() {
            r.drop_export_image();
        }
        let made = job.next - job.first;
        let writer = job.writer.take();
        let result = match writer {
            Some(w) if made > 0 => w.finish().map(Some),
            Some(w) => {
                w.cancel();
                Ok(None)
            }
            None => Ok(None),
        };
        // The MP4 holds its sound now; the mixed file is not needed.
        if let Some(f) = job.sound_file.take() {
            let _ = std::fs::remove_file(f);
        }
        self.message = match result {
            Ok(Some(path)) if by_user => {
                format!("Stopped after {made} frames. Saved {}.", path.display())
            }
            Ok(Some(path)) => format!(
                "Saved {} ({made} frames, {}) in {:.0} s.",
                path.display(),
                secs(made as f32 / self.tl.seq.fps.max(1) as f32),
                job.started.elapsed().as_secs_f32()
            ),
            Ok(None) => "Stopped before any frame was made. Nothing was saved.".into(),
            Err(e) => {
                let text = format!("Could not finish {}: {e}.", job.path.display());
                self.notices.push(text.clone());
                text
            }
        };
    }

    /// Render as many movie frames as fit in this editor frame. Called by
    /// the 3D view, which owns the GPU.
    pub fn render_step(
        &mut self,
        ctx: &egui::Context,
        device: &tf_render::wgpu::Device,
        queue: &tf_render::wgpu::Queue,
    ) {
        if self.tl.job.is_none() {
            return;
        }
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let start = Instant::now();
        let mut failed = None;
        while start.elapsed() < BUDGET {
            let Some(job) = &self.tl.job else { break };
            if job.next > job.last {
                break;
            }
            let (frame, w, h) = (job.next, job.width, job.height);
            match self.render_movie_frame(&mut renderer, device, queue, frame, w, h) {
                Ok(()) => {
                    if let Some(job) = &mut self.tl.job {
                        job.next += 1;
                    }
                }
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        self.renderer = Some(renderer);
        if let Some(e) = failed {
            let text = format!("Rendering stopped: {e}.");
            self.notices.push(text.clone());
            self.stop_render(true);
            self.message = text;
        } else if self.tl.job.as_ref().is_some_and(|j| j.next > j.last) {
            self.stop_render(false);
        }
        // Put the view back to the play head on the next frame.
        self.chars.uploaded = None;
        ctx.request_repaint();
    }

    fn render_movie_frame(
        &mut self,
        renderer: &mut ViewportRenderer,
        device: &tf_render::wgpu::Device,
        queue: &tf_render::wgpu::Queue,
        frame: u32,
        w: u32,
        h: u32,
    ) -> Result<(), String> {
        let t = self.tl.seq.frame_time(frame);
        self.show_timeline_at(t);
        let placement = self.character_placement();
        let mut problems = Vec::new();
        let material = match &self.chars.doc.character {
            Some(ch) => {
                let what = ch.name.clone();
                self.materials.scene_for(
                    &crate::material_uses::character_key(&what),
                    &what,
                    &mut problems,
                )
            }
            None => None,
        };
        if let Some(p) = self
            .chars
            .upload(renderer, placement, device, queue, material)
        {
            problems.push(p);
        }
        self.notices.extend(problems);
        // Objects the Timeline moves are sent again for this frame's time.
        self.scatter
            .upload(renderer, device, queue, &self.terrain, false);
        let base = self
            .tl
            .free_camera
            .clone()
            .unwrap_or_else(|| self.camera.clone());
        let cam = match self.timeline_sample(t).shot {
            Some((_, pose)) => camera_from_pose(&pose, &base),
            None => base,
        };
        let weather = self.weather_at(t);
        let mut settings = self.scene_frame(&cam, &weather, t, w as f32 / h as f32, false);
        settings.picture_height = h;
        // Terrain detail for this frame's camera.
        self.sync_terrain(renderer, device, queue, &settings);
        let rgba = renderer.render_image(device, queue, &settings, w, h)?;
        let job = self.tl.job.as_mut().ok_or("the render was stopped")?;
        job.writer
            .as_mut()
            .ok_or("the movie file is closed")?
            .add_frame(&rgba)
            .map_err(|e| e.to_string())
    }

    /// Write exports/timeline_<shot>/timeline.json, and the character as a
    /// .glb beside it, for the Unity tools to build a Timeline from.
    pub fn export_timeline(&mut self) {
        let dir = exports().join(format!("timeline_{}", file_safe(&self.tl.seq.name)));
        let mut written = Vec::new();
        let character = self.chars.doc.character.clone();
        let mut char_file = None;
        let uses_character = self.tl.seq.tracks.iter().any(|t| match &t.kind {
            tf_timeline::TrackKind::Place { target, .. }
            | tf_timeline::TrackKind::Clips { target, .. } => *target == CHARACTER,
            _ => false,
        });
        // Sound files go into sounds/ beside timeline.json, under the names
        // the file uses (FLAC is written as WAV, which Unity reads).
        let mut seq = self.tl.seq.clone();
        let mut sound_files: Vec<(String, Vec<u8>)> = Vec::new();
        for t in &mut seq.tracks {
            if let tf_timeline::TrackKind::Sound { strips } = &mut t.kind {
                for s in strips {
                    if let Some((file, bytes)) = self.sound_export_file(&s.sound) {
                        s.sound = file.clone();
                        if !sound_files.iter().any(|(n, _)| *n == file) {
                            sound_files.push((file, bytes));
                        }
                    }
                }
            }
        }
        let result = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            if !sound_files.is_empty() {
                let folder = dir.join(tf_timeline::unity::SOUND_FOLDER);
                std::fs::create_dir_all(&folder)?;
                for (name, bytes) in &sound_files {
                    std::fs::write(folder.join(name), bytes)?;
                }
                written.push(format!("{} sounds", sound_files.len()));
            }
            if let (Some(ch), true) = (&character, uses_character) {
                let rel = format!("characters/{}.glb", file_safe(&ch.name));
                let path = dir.join(&rel);
                std::fs::create_dir_all(path.parent().unwrap_or(&dir))?;
                let material = self.character_material(ch);
                let (bytes, problems) = crate::app::character_glb(
                    ch,
                    self.chars.doc.pose.as_ref(),
                    material.as_ref(),
                    &dir.join("materials"),
                );
                std::fs::write(&path, bytes)?;
                self.notices.extend(problems);
                written.push(rel.clone());
                char_file = Some(rel);
            }
            let name = character
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let json = tf_timeline::unity::to_json(&seq, |target| match target {
                Target::Character(0) => TargetInfo {
                    name: name.clone(),
                    file: char_file.clone(),
                },
                other => TargetInfo {
                    name: self.target_name(other),
                    file: None,
                },
            });
            let text = serde_json::to_string_pretty(&json).map_err(std::io::Error::other)?;
            std::fs::write(dir.join("timeline.json"), text)?;
            written.push("timeline.json".into());
            Ok(())
        })();
        let has_pose = self
            .tl
            .seq
            .tracks
            .iter()
            .any(|t| matches!(t.kind, tf_timeline::TrackKind::Pose { .. }));
        self.message = match result {
            Ok(()) => format!(
                "Saved {} in {}. The TerraForge Unity tools build a Timeline from timeline.json.{}",
                written.join(" and "),
                dir.display(),
                if has_pose {
                    " Pose tracks are not sent to Unity yet."
                } else {
                    ""
                }
            ),
            Err(e) => {
                let text = format!("Could not save the timeline in {}: {e}", dir.display());
                self.notices.push(text.clone());
                text
            }
        };
    }
}
