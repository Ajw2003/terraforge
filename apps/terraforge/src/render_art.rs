//! The Render images tool: item icons, card art, sprite sheets and store
//! images made from the scene, saved as PNG files with a list that tells
//! Unity how to import them.
//!
//! Nothing here changes the scene, so nothing goes in the History. Each
//! picture is drawn into a second image by `tf_render`, made smooth and
//! decorated by `tf_art`, then saved. Pictures are made one frame of the
//! editor at a time, so the window keeps responding during a big batch.

use crate::app::EditorApp;
use crate::help::Note;
use crate::settings::WeatherView;
use crate::ui_kit::{self, Kind as Section, Sections};
use eframe::egui::{self, Color32, RichText};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use tf_anim::Pose;
use tf_art::framing::{self, AnglePreset};
use tf_art::manifest::{self, Entry, Kind, Manifest};
use tf_art::sheet::{self, Grid};
use tf_art::{Angle, Image, Lens, Outline, Shadow, View, effects};
use tf_core::glam::{Mat4, Vec3};
use tf_render::{DrawParts, FrameSettings, InstanceData, Precipitation, ViewportRenderer, wgpu};
use tf_select::ItemKind;
use tf_weather::{WeatherPreset, WeatherSettings, WeatherState, WeatherUniforms};

/// Square icon sizes offered, in pixels.
pub const ICON_SIZES: [u32; 3] = [128, 256, 512];
/// Card sizes: name, width, height in pixels.
pub const CARD_SIZES: [(&str, u32, u32); 3] = [
    ("Card", 512, 768),
    ("Large card", 768, 1152),
    ("Square", 1024, 1024),
];
/// Store image sizes: name, width, height in pixels.
pub const STILL_SIZES: [(&str, u32, u32); 5] = [
    ("Full HD", 1920, 1080),
    ("4K", 3840, 2160),
    ("Square", 2048, 2048),
    ("Phone, tall", 1080, 1920),
    ("Store banner", 920, 430),
];
/// Square sprite frame sizes, in pixels.
pub const FRAME_SIZES: [u32; 4] = [64, 128, 256, 512];
/// Longest side of a preview of a store image, in pixels.
const PREVIEW_SIDE: u32 = 640;
/// Field of view of the Normal lens, top to bottom, in degrees.
const NORMAL_FOV: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Make {
    Icons,
    Card,
    Sheet,
    Still,
}

impl Make {
    pub const ALL: [Self; 4] = [Self::Icons, Self::Card, Self::Sheet, Self::Still];

    pub fn label(self) -> &'static str {
        match self {
            Self::Icons => "Item icons",
            Self::Card => "Card art",
            Self::Sheet => "Sprite sheet",
            Self::Still => "Store image",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Icons => {
                "Small square pictures of single things on a see-through background, for inventories and shops."
            }
            Self::Card => "A tall picture of one thing in front of the sky, for cards and menus.",
            Self::Sheet => {
                "A sprite sheet: the frames of an animation in a grid in one picture, for 2D games."
            }
            Self::Still => {
                "A big, smooth picture of the 3D view as it looks now, for store pages and trailers."
            }
        }
    }
}

/// What goes in an icon or card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Library,
    Selected,
    Character,
}

impl Subject {
    pub const ALL: [Self; 3] = [Self::Library, Self::Selected, Self::Character];

    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "Highlighted Library objects",
            Self::Selected => "Selected objects",
            Self::Character => "The character",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Library => {
                "One picture for each object highlighted in the Library on the left. Ctrl+click there to highlight more."
            }
            Self::Selected => {
                "One picture of the placed objects you selected with the Select tool, as they stand in the scene."
            }
            Self::Character => "The character from Characters mode, in its current pose.",
        }
    }
}

/// Where sprite sheet frames come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSource {
    Clip,
    Weather,
}

impl SheetSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clip => "Character animation",
            Self::Weather => "Weather over time",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Clip => "Frames of one of the character's animations.",
            Self::Weather => {
                "Frames of the 3D view as rain, snow and wind move, seen from the current camera."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    SeeThrough,
    Sky,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// Clear, even light from the camera's upper left. No fog or rain.
    Studio,
    /// The scene's own sun, sky and weather.
    Scene,
}

pub struct ArtSettings {
    pub make: Make,
    pub subject: Subject,
    pub angle: AnglePreset,
    pub flat_lens: bool,
    pub custom_angle: bool,
    /// Degrees round from the front, when `custom_angle`.
    pub turn: f32,
    /// Degrees down from level, when `custom_angle`.
    pub tilt: f32,
    pub icon_sizes: [bool; 3],
    pub card_size: usize,
    pub still_size: usize,
    /// Draw this many times bigger, then shrink (supersampling).
    pub smoothing: u32,
    pub background: Background,
    pub light: Light,
    pub outline: bool,
    /// Outline thickness, % of the picture's shorter side.
    pub outline_percent: f32,
    pub outline_colour: [u8; 3],
    pub shadow: bool,
    /// How far the shadow falls down and right, % of the shorter side.
    pub shadow_offset_percent: f32,
    /// How soft the shadow is, % of the shorter side.
    pub shadow_blur_percent: f32,
    /// How dark the shadow is, %.
    pub shadow_darkness: f32,
    /// Empty space on each side, % of the picture.
    pub margin_percent: f32,
    pub sheet_source: SheetSource,
    pub clip: usize,
    pub frames: u32,
    pub frame_size: usize,
    /// Frames per row; 0 picks a near-square grid.
    pub columns: u32,
    /// Empty pixels between frames.
    pub gap: u32,
    /// Seconds of weather a weather sheet covers.
    pub weather_seconds: f32,
    /// File name start for store images and weather sheets.
    pub name: String,
    pub folder: PathBuf,
}

impl Default for ArtSettings {
    fn default() -> Self {
        let mut s = Self {
            make: Make::Icons,
            subject: Subject::Library,
            angle: AnglePreset::ThreeQuarter,
            flat_lens: false,
            custom_angle: false,
            turn: 35.0,
            tilt: 22.0,
            icon_sizes: [true, true, true],
            card_size: 0,
            still_size: 0,
            smoothing: 4,
            background: Background::SeeThrough,
            light: Light::Studio,
            outline: false,
            outline_percent: 1.5,
            outline_colour: [20, 22, 26],
            shadow: true,
            shadow_offset_percent: 2.0,
            shadow_blur_percent: 3.0,
            shadow_darkness: 45.0,
            margin_percent: 6.0,
            sheet_source: SheetSource::Clip,
            clip: 0,
            frames: 8,
            frame_size: 1,
            columns: 0,
            gap: 2,
            weather_seconds: 1.0,
            name: "scene".into(),
            folder: std::env::current_dir()
                .unwrap_or_default()
                .join("exports")
                .join("art"),
        };
        s.choose(Make::Icons);
        s
    }
}

impl ArtSettings {
    /// Switch what to make and set the choices that suit it.
    pub fn choose(&mut self, make: Make) {
        self.make = make;
        let (angle, smoothing, background, light) = match make {
            Make::Icons => (
                AnglePreset::ThreeQuarter,
                4,
                Background::SeeThrough,
                Light::Studio,
            ),
            Make::Card => (AnglePreset::Front, 2, Background::Sky, Light::Scene),
            Make::Sheet => (AnglePreset::Side, 4, Background::SeeThrough, Light::Studio),
            Make::Still => (self.angle, 2, Background::Sky, Light::Scene),
        };
        self.set_angle(angle);
        self.smoothing = smoothing;
        self.background = background;
        self.light = light;
        self.shadow = make == Make::Icons;
        self.outline = false;
        // Side-on 2D games want no perspective, so sizes stay the same.
        if make == Make::Sheet {
            self.flat_lens = true;
        }
    }

    pub fn set_angle(&mut self, preset: AnglePreset) {
        self.angle = preset;
        self.custom_angle = false;
        let a = preset.angle();
        self.turn = a.turn;
        self.tilt = a.tilt;
        self.flat_lens = preset.lens() == Lens::Flat;
    }

    pub fn camera_angle(&self) -> Angle {
        if self.custom_angle {
            Angle {
                turn: self.turn,
                tilt: self.tilt.clamp(-89.0, 90.0),
            }
        } else {
            self.angle.angle()
        }
    }

    pub fn lens(&self) -> Lens {
        if self.flat_lens {
            Lens::Flat
        } else {
            Lens::Normal { fov_y: NORMAL_FOV }
        }
    }

    pub fn angle_file_part(&self) -> String {
        if self.custom_angle {
            format!("turn{:.0}_tilt{:.0}", self.turn, self.tilt)
        } else {
            self.angle.file_part().into()
        }
    }

    /// Outlines and shadows need a see-through background to show.
    pub fn effects_apply(&self) -> bool {
        self.make != Make::Still && self.background == Background::SeeThrough
    }

    /// The outline and shadow for a picture whose shorter side is `side`
    /// pixels.
    pub fn effects(&self, side: u32) -> (Option<Outline>, Option<Shadow>) {
        if !self.effects_apply() {
            return (None, None);
        }
        let px = |percent: f32| percent / 100.0 * side as f32;
        let outline = self.outline.then(|| Outline {
            width: px(self.outline_percent).max(0.5),
            color: self.outline_colour,
        });
        let shadow = self.shadow.then(|| {
            let d = px(self.shadow_offset_percent);
            Shadow {
                offset: (d, d),
                blur: px(self.shadow_blur_percent),
                opacity: (self.shadow_darkness / 100.0).clamp(0.0, 1.0),
                color: [0, 0, 0],
            }
        });
        (outline, shadow)
    }

    fn margin(&self) -> f32 {
        (self.margin_percent / 100.0).clamp(0.0, 0.4)
    }
}

/// A preview shown in the Inspector.
struct PreviewPicture {
    texture: egui::TextureHandle,
    size: (u32, u32),
    label: String,
}

/// One frame to draw.
struct FrameJob {
    frame: FrameSettings,
    parts: DrawParts,
    objects: Option<Vec<(u32, Vec<InstanceData>)>>,
    /// Draw the character in this pose (None: its rest shape), placed by
    /// the matrix.
    character: Option<(Option<Pose>, Mat4)>,
}

/// One picture to make: a single frame, or a sheet of frames.
struct Shot {
    file: String,
    kind: Kind,
    shows: String,
    frame_size: (u32, u32),
    smoothing: u32,
    frames: Vec<FrameJob>,
    grid: Option<Grid>,
    pivot: [f32; 2],
    pixels_per_unit: f32,
    fps: Option<f32>,
    looping: Option<bool>,
    outline: Option<Outline>,
    shadow: Option<Shadow>,
}

impl Shot {
    fn size(&self) -> (u32, u32) {
        self.grid.map_or(self.frame_size, |g| g.size())
    }

    fn entry(&self) -> Entry {
        let mut e = Entry::new(&self.file, self.kind, &self.shows, self.size());
        e.pixels_per_unit = self.pixels_per_unit;
        e.pivot = self.pivot;
        e.fps = self.fps;
        e.looping = self.looping;
        if let Some(grid) = &self.grid {
            let base = self.file.trim_end_matches(".png");
            e.frames = (0..self.frames.len() as u32)
                .map(|i| {
                    manifest::frame_from_top(format!("{base}_{i}"), grid.size().1, grid.cell(i))
                })
                .collect();
        }
        e
    }
}

/// Pictures being made, one frame per editor frame.
struct Job {
    shots: Vec<Shot>,
    shot: usize,
    frame: usize,
    frames: Vec<Image>,
    preview: bool,
    folder: PathBuf,
    manifest: Manifest,
}

impl Job {
    fn total_frames(&self) -> usize {
        self.shots.iter().map(|s| s.frames.len()).sum()
    }

    fn frames_done(&self) -> usize {
        self.shots[..self.shot]
            .iter()
            .map(|s| s.frames.len())
            .sum::<usize>()
            + self.frame
    }
}

#[derive(Default)]
pub struct ArtState {
    pub settings: ArtSettings,
    preview: Option<PreviewPicture>,
    job: Option<Job>,
    /// What the last batch did, shown under the Save button.
    last: Option<String>,
}

/// What a framed picture shows, in world space.
struct Subject3d {
    /// For file names: "pine_tree".
    name: String,
    /// For people: "Pine tree".
    label: String,
    min: Vec3,
    max: Vec3,
    /// Where it touches the ground: the sprite's pivot.
    base: Vec3,
    objects: Option<Vec<(u32, Vec<InstanceData>)>>,
    character: bool,
}

impl EditorApp {
    /// The Render images tool's Inspector.
    pub fn render_art_panel(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let max_side = frame
            .wgpu_render_state()
            .map_or(4096, |rs| ViewportRenderer::max_picture_side(&rs.device));
        ui_kit::heading(ui, Section::Start, "Render images");
        ui.label(
            RichText::new("Saves pictures of the scene as PNG files. The scene is not changed.")
                .weak(),
        );
        ui.add_space(4.0);
        ui.label(RichText::new("What to make").strong());
        ui.horizontal_wrapped(|ui| {
            for make in Make::ALL {
                let on = self.art.settings.make == make;
                if ui
                    .add(egui::Button::selectable(on, make.label()))
                    .note(make.help())
                    .clicked()
                    && !on
                {
                    self.art.settings.choose(make);
                    self.art.preview = None;
                }
            }
        });
        ui.add_space(6.0);
        let before = self.art_settings_key();
        self.art_simple_settings(ui);
        ui.add_space(6.0);
        // Saving stays in view; the finer settings fold away.
        self.art_actions(ui, max_side);
        ui.add_space(6.0);
        let sections = Sections::new("render_art");
        let s = &self.art.settings;
        let summary = format!(
            "{} background, {} light{}",
            match s.background {
                Background::SeeThrough => "See-through",
                Background::Sky => "Sky",
            },
            match s.light {
                Light::Studio => "studio",
                Light::Scene => "scene",
            },
            if s.outline { ", outline" } else { "" }
        );
        sections.show(ui, "more", Section::Look, "More settings", summary, |ui| {
            self.art_more_settings(ui)
        });
        if self.art_settings_key() != before {
            self.art.preview = None;
        }
    }

    /// A rough fingerprint of the settings, so a preview is dropped when
    /// they change.
    fn art_settings_key(&self) -> String {
        let s = &self.art.settings;
        format!(
            "{:?}{:?}{:?}{}{}{}{}{:?}{}{}{}{:?}{:?}{}{}{}{}{}{}{:?}{}{}{}{}{}{}{}",
            s.make,
            s.subject,
            s.angle,
            s.flat_lens,
            s.custom_angle,
            s.turn,
            s.tilt,
            s.icon_sizes,
            s.card_size,
            s.still_size,
            s.smoothing,
            s.background,
            s.light,
            s.outline,
            s.outline_percent,
            s.shadow,
            s.shadow_offset_percent,
            s.shadow_blur_percent,
            s.shadow_darkness,
            s.outline_colour,
            s.margin_percent,
            s.clip,
            s.frames,
            s.frame_size,
            s.columns,
            s.gap,
            s.weather_seconds,
        )
    }

    fn art_simple_settings(&mut self, ui: &mut egui::Ui) {
        let make = self.art.settings.make;
        let clips: Vec<String> = self
            .chars
            .doc
            .character
            .as_ref()
            .map(|c| c.clips.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        let s = &mut self.art.settings;
        egui::Grid::new("art_simple")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                if matches!(make, Make::Icons | Make::Card) {
                    ui.label("Show").note("What goes in the picture.");
                    egui::ComboBox::from_id_salt("art_subject")
                        .selected_text(s.subject.label())
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for subject in Subject::ALL {
                                ui.selectable_value(&mut s.subject, subject, subject.label())
                                    .note(subject.help());
                            }
                        })
                        .response
                        .note(s.subject.help());
                    ui.end_row();
                }
                if make == Make::Sheet {
                    ui.label("Frames from")
                        .note("Where the frames of the sheet come from.");
                    egui::ComboBox::from_id_salt("art_sheet_source")
                        .selected_text(s.sheet_source.label())
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for source in [SheetSource::Clip, SheetSource::Weather] {
                                ui.selectable_value(&mut s.sheet_source, source, source.label())
                                    .note(source.help());
                            }
                        })
                        .response
                        .note(s.sheet_source.help());
                    ui.end_row();
                    if s.sheet_source == SheetSource::Clip {
                        ui.label("Animation")
                            .note("Which of the character's animations to draw.");
                        let shown = clips
                            .get(s.clip)
                            .cloned()
                            .unwrap_or_else(|| "No animations yet".into());
                        egui::ComboBox::from_id_salt("art_clip")
                            .selected_text(shown)
                            .width(210.0)
                            .show_ui(ui, |ui| {
                                for (i, name) in clips.iter().enumerate() {
                                    ui.selectable_value(&mut s.clip, i, name);
                                }
                            })
                            .response
                            .note(
                                "Animations are made in Characters mode. Each becomes its own sheet.",
                            );
                        ui.end_row();
                    }
                    ui.label("Frames")
                        .note("How many pictures the animation is cut into.");
                    ui.add(egui::DragValue::new(&mut s.frames).range(1..=64).suffix(" frames"))
                        .note(
                            "How many pictures the animation is cut into, evenly spaced in time. More frames move more smoothly but make a bigger sheet.",
                        );
                    ui.end_row();
                    ui.label("Frame size")
                        .note("Width and height of each frame.");
                    pick_size(ui, "art_frame_size", &mut s.frame_size, FRAME_SIZES.iter().map(|&n| format!("{n} x {n} px")), "Width and height of each frame, in pixels.");
                    ui.end_row();
                }
                let framed = make != Make::Still
                    && !(make == Make::Sheet && s.sheet_source == SheetSource::Weather);
                if framed {
                    ui.label("Angle")
                        .note("Where the camera looks from. The subject is fitted to the picture.");
                    let shown = if s.custom_angle {
                        "Your own (More settings)".to_string()
                    } else {
                        s.angle.label().to_string()
                    };
                    let mut picked = None;
                    egui::ComboBox::from_id_salt("art_angle")
                        .selected_text(shown)
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for preset in AnglePreset::ALL {
                                let on = !s.custom_angle && s.angle == preset;
                                if ui
                                    .selectable_label(on, preset.label())
                                    .note(preset.help())
                                    .clicked()
                                {
                                    picked = Some(preset);
                                }
                            }
                        })
                        .response
                        .note(s.angle.help());
                    if let Some(p) = picked {
                        let keep_flat = make == Make::Sheet && s.flat_lens;
                        s.set_angle(p);
                        s.flat_lens |= keep_flat;
                    }
                    ui.end_row();
                }
                match make {
                    Make::Icons => {
                        ui.label("Sizes")
                            .note("One picture is saved for each ticked size.");
                        ui.horizontal(|ui| {
                            for (on, size) in s.icon_sizes.iter_mut().zip(ICON_SIZES) {
                                ui.checkbox(on, format!("{size} px")).note(format!(
                                    "Save a {size} x {size} pixel picture of each object."
                                ));
                            }
                        });
                        ui.end_row();
                        ui.label("Outline").note("A solid line around the shape.");
                        ui.checkbox(&mut s.outline, "Draw an outline").note(
                            "A solid line around the shape, so it reads on any background. Thickness and colour are in More settings.",
                        );
                        ui.end_row();
                        ui.label("Shadow").note("A soft shadow under the shape.");
                        ui.checkbox(&mut s.shadow, "Drop shadow").note(
                            "A soft dark copy of the shape, a little down and right, so it stands off the background.",
                        );
                        ui.end_row();
                    }
                    Make::Card => {
                        ui.label("Size").note("Width and height of the picture.");
                        pick_size(ui, "art_card_size", &mut s.card_size, CARD_SIZES.iter().map(|(n, w, h)| format!("{n}, {w} x {h} px")), "Width and height of the picture, in pixels.");
                        ui.end_row();
                        background_row(ui, s);
                    }
                    Make::Sheet => {}
                    Make::Still => {
                        ui.label("Size").note("Width and height of the picture.");
                        pick_size(ui, "art_still_size", &mut s.still_size, STILL_SIZES.iter().map(|(n, w, h)| format!("{n}, {w} x {h} px")), "Width and height of the picture, in pixels. It shows what the 3D view's camera sees.");
                        ui.end_row();
                        smoothing_row(ui, s);
                        background_row(ui, s);
                    }
                }
            });
        if matches!(make, Make::Icons | Make::Card) {
            let line = self.subject_line();
            ui.label(RichText::new(line).weak());
        }
    }

    /// Says what the picked subject is right now, or how to pick one.
    fn subject_line(&self) -> String {
        match self.art.settings.subject {
            Subject::Library => {
                let names: Vec<&str> = unique(&self.scatter.highlighted)
                    .into_iter()
                    .map(|id| self.scatter.library.name(id))
                    .collect();
                if names.is_empty() {
                    "Highlight objects in the Library on the left.".into()
                } else {
                    format!("Showing: {}.", names.join(", "))
                }
            }
            Subject::Selected => {
                let n = self.selection.ids(ItemKind::Object).len();
                match n {
                    0 => {
                        "Nothing selected. Pick the Select tool and drag a box over objects.".into()
                    }
                    1 => "Showing: 1 selected object.".into(),
                    n => format!("Showing: {n} selected objects, together."),
                }
            }
            Subject::Character => match &self.chars.doc.character {
                Some(c) => format!("Showing: {}.", c.name),
                None => "No character yet. Bring one in from Characters mode.".into(),
            },
        }
    }

    fn art_more_settings(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.art.settings;
        let make = s.make;
        let framed =
            make != Make::Still && !(make == Make::Sheet && s.sheet_source == SheetSource::Weather);
        egui::Grid::new("art_more")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                if make != Make::Still {
                    smoothing_row(ui, s);
                }
                if make != Make::Still && make != Make::Card {
                    background_row(ui, s);
                }
                if framed {
                    ui.label("Light").note("How the subject is lit.");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut s.light, Light::Studio, "Studio").note(
                            "Clear, even light from the camera's upper left, with no fog or rain. Every picture matches.",
                        );
                        ui.selectable_value(&mut s.light, Light::Scene, "Scene").note(
                            "The scene's own sun, sky and weather, as set in Sky and weather.",
                        );
                    });
                    ui.end_row();
                    ui.label("Lens").note("How the camera shows depth.");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut s.flat_lens, false, "Normal").note(
                            "Perspective: far parts look a little smaller, like a photo.",
                        );
                        ui.selectable_value(&mut s.flat_lens, true, "Flat").note(
                            "No perspective (orthographic): sizes stay the same at any distance. Suits 2D and isometric games.",
                        );
                    });
                    ui.end_row();
                    ui.label("Own angle")
                        .note("Set the camera angle by number instead of a preset.");
                    ui.checkbox(&mut s.custom_angle, "Use my own angle")
                        .note("Set the camera angle by number instead of a preset.");
                    ui.end_row();
                    if s.custom_angle {
                        ui.label("Turn").note("Degrees round from the subject's front. 90 is its left side.");
                        ui.add(egui::Slider::new(&mut s.turn, -180.0..=180.0).suffix(" °"))
                            .note("Degrees round from the subject's front. 90 is its left side.");
                        ui.end_row();
                        ui.label("Tilt").note("Degrees the camera looks down. 90 is straight down.");
                        ui.add(egui::Slider::new(&mut s.tilt, -30.0..=90.0).suffix(" °"))
                            .note("Degrees the camera looks down. 90 is straight down.");
                        ui.end_row();
                    }
                    ui.label("Space around").note("Empty space left on each side of the subject.");
                    ui.add(egui::Slider::new(&mut s.margin_percent, 0.0..=30.0).suffix(" %"))
                        .note("Empty space left on each side, as a share of the picture. Outlines and shadows need some.");
                    ui.end_row();
                }
                if s.effects_apply() {
                    ui.label("Outline").note("A solid line around the shape.");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut s.outline, "").note("Draw an outline around the shape.");
                        ui.add_enabled(
                            s.outline,
                            egui::Slider::new(&mut s.outline_percent, 0.2..=6.0).suffix(" %"),
                        ).disabled_note("Tick the outline box first.")
                        .note("Outline thickness, as a share of the picture's shorter side.");
                        ui.color_edit_button_srgb(&mut s.outline_colour)
                            .note("Outline colour.");
                    });
                    ui.end_row();
                    ui.label("Shadow").note("A soft shadow under the shape.");
                    ui.checkbox(&mut s.shadow, "Drop shadow")
                        .note("A soft dark copy of the shape, a little down and right.");
                    ui.end_row();
                    if s.shadow {
                        ui.label("Shadow distance").note("How far down and right the shadow falls.");
                        ui.add(egui::Slider::new(&mut s.shadow_offset_percent, 0.0..=10.0).suffix(" %"))
                            .note("How far down and right the shadow falls, as a share of the picture's shorter side.");
                        ui.end_row();
                        ui.label("Shadow softness").note("How blurred the shadow's edge is.");
                        ui.add(egui::Slider::new(&mut s.shadow_blur_percent, 0.0..=10.0).suffix(" %"))
                            .note("How blurred the shadow's edge is, as a share of the picture's shorter side.");
                        ui.end_row();
                        ui.label("Shadow darkness").note("How dark the shadow is.");
                        ui.add(egui::Slider::new(&mut s.shadow_darkness, 0.0..=100.0).suffix(" %"))
                            .note("How dark the shadow is. 100 % is solid black.");
                        ui.end_row();
                    }
                }
                if make == Make::Sheet {
                    ui.label("Columns").note("Frames in each row of the sheet.");
                    ui.add(
                        egui::DragValue::new(&mut s.columns)
                            .range(0..=64)
                            .custom_formatter(|v, _| {
                                if v < 0.5 { "Automatic".into() } else { format!("{v:.0} frames") }
                            }),
                    )
                    .note("Frames in each row of the sheet. 0 picks a near-square grid.");
                    ui.end_row();
                    ui.label("Gap").note("Empty pixels between frames.");
                    ui.add(egui::DragValue::new(&mut s.gap).range(0..=16).suffix(" px"))
                        .note("Empty pixels between frames, so frames never bleed into each other in the game.");
                    ui.end_row();
                    if s.sheet_source == SheetSource::Weather {
                        ui.label("Length").note("Seconds of weather the frames cover.");
                        ui.add(egui::Slider::new(&mut s.weather_seconds, 0.1..=10.0).suffix(" s"))
                            .note("Seconds of weather the frames cover, starting now.");
                        ui.end_row();
                    }
                }
                if make == Make::Still || (make == Make::Sheet && s.sheet_source == SheetSource::Weather) {
                    ui.label("File name").note("The start of the file name. The size is added.");
                    ui.text_edit_singleline(&mut s.name)
                        .note("The start of the file name. The size is added.");
                    ui.end_row();
                }
                ui.label("Folder").note("Where the pictures are saved.");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(short_path(&s.folder)).weak())
                        .note(s.folder.display().to_string());
                    if ui
                        .button("Choose…")
                        .note("Pick the folder. A folder inside a Unity project's Assets folder lets Unity import them straight away.")
                        .clicked()
                        && let Some(dir) = crate::file_dialog::FileDialog::new().set_directory(&s.folder).pick_folder()
                    {
                        s.folder = dir;
                    }
                });
                ui.end_row();
            });
    }

    fn art_actions(&mut self, ui: &mut egui::Ui, max_side: u32) {
        if let Some(job) = &self.art.job {
            let done = job.frames_done();
            let total = job.total_frames().max(1);
            let what = if job.preview {
                "Making the preview"
            } else {
                "Saving pictures"
            };
            ui.add(
                egui::ProgressBar::new(done as f32 / total as f32).text(format!(
                    "{what}: frame {} of {total}",
                    (done + 1).min(total)
                )),
            );
            if ui
                .button("Stop")
                .note("Stops after the current frame. Pictures already saved stay.")
                .clicked()
            {
                self.art.job = None;
                self.message = "Stopped making pictures.".into();
            }
            return;
        }
        let plan = self.art_plan(max_side, false);
        match &plan {
            Ok(shots) => {
                let folder = &self.art.settings.folder;
                let replaced = shots
                    .iter()
                    .filter(|s| folder.join(&s.file).exists())
                    .count();
                let mut line = format!(
                    "Saves {} to {}.",
                    count(shots.len(), "picture"),
                    short_path(folder)
                );
                if replaced > 0 {
                    line += &format!(" {} there will be replaced.", count(replaced, "file"));
                }
                ui.label(line);
            }
            Err(e) => {
                ui.label(RichText::new(e).color(ui.visuals().warn_fg_color));
            }
        }
        ui.horizontal(|ui| {
            let ok = plan.is_ok();
            if ui
                .add_enabled(ok, egui::Button::new("Preview")).disabled_note("Fix what the line above says first.")
                .note("Draws the first picture here so you can check it. Nothing is saved.")
                .clicked()
            {
                self.start_art_job(max_side, true);
            }
            if ui
                .add_enabled(ok, egui::Button::new("Save pictures")).disabled_note("Fix what the line above says first.")
                .note("Saves every picture listed above as a PNG file, and a list Unity reads to set them up.")
                .clicked()
            {
                self.start_art_job(max_side, false);
            }
        });
        if let Some(last) = &self.art.last {
            ui.label(RichText::new(last).weak());
        }
        if let Some(p) = &self.art.preview {
            ui.add_space(6.0);
            ui.label(RichText::new(&p.label).weak());
            show_preview(ui, p);
        }
    }

    fn start_art_job(&mut self, max_side: u32, preview: bool) {
        let shots = match self.art_plan(max_side, true) {
            Ok(s) => s,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let mut shots: Vec<Shot> = if preview {
            shots.into_iter().take(1).map(shrink_for_preview).collect()
        } else {
            shots
        };
        shots.retain(|s| !s.frames.is_empty());
        let folder = self.art.settings.folder.clone();
        self.art.job = Some(Job {
            manifest: if preview {
                Manifest::default()
            } else {
                Manifest::load(&folder)
            },
            shots,
            shot: 0,
            frame: 0,
            frames: Vec::new(),
            preview,
            folder,
        });
        self.message = if preview {
            "Making a preview. Nothing is saved.".into()
        } else {
            "Saving pictures…".into()
        };
    }

    /// Draw the next frame of the pictures being made. Called by the 3D
    /// view each frame, after it has drawn itself.
    pub fn step_art_job(
        &mut self,
        ctx: &egui::Context,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let Some(mut job) = self.art.job.take() else {
            return;
        };
        let Some(mut renderer) = self.renderer.take() else {
            self.art.job = Some(job);
            return;
        };
        ctx.request_repaint();
        let result = self.art_step(&mut job, &mut renderer, ctx, device, queue);
        let finished = !matches!(result, Ok(false));
        if finished {
            renderer.release_offscreen();
        }
        self.renderer = Some(renderer);
        match result {
            Ok(false) => self.art.job = Some(job),
            Ok(true) if job.preview => {
                self.message = "Preview ready in the Inspector. Nothing was saved.".into();
            }
            Ok(true) => {
                let n = job.shots.len();
                let folder = short_path(&job.folder);
                let saved = job.manifest.save(&job.folder);
                let line = match saved {
                    Ok(()) => format!(
                        "Saved {} to {folder}. {} there tells Unity how to import them.",
                        count(n, "picture"),
                        manifest::FILE_NAME
                    ),
                    Err(e) => {
                        self.notices.push(e.clone());
                        format!("Saved {} to {folder}, but {e}", count(n, "picture"))
                    }
                };
                self.message = line.clone();
                self.art.last = Some(line);
            }
            Err(e) => {
                self.notices.push(e.clone());
                self.message = format!("Stopped making pictures: {e}");
                self.art.last = Some(self.message.clone());
            }
        }
    }

    /// One frame of `job`. Ok(true) once every picture is done.
    fn art_step(
        &mut self,
        job: &mut Job,
        renderer: &mut ViewportRenderer,
        ctx: &egui::Context,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<bool, String> {
        let Some(shot) = job.shots.get(job.shot) else {
            return Ok(true);
        };
        let f = &shot.frames[job.frame];
        if let Some((pose, at)) = &f.character {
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
                None => return Err("The character was removed.".into()),
            };
            if let Some(p) =
                self.chars
                    .upload_pose(renderer, *at, device, queue, material, pose.clone())
            {
                problems.push(p);
            }
            self.notices.extend(problems);
        }
        let (w, h) = shot.frame_size;
        let k = shot.smoothing;
        let mut frame = f.frame;
        frame.picture_height = h * k;
        if f.parts.terrain {
            // Terrain detail for the size actually drawn.
            self.sync_terrain(renderer, device, queue, &frame);
        }
        let drawn = renderer.render_offscreen(
            device,
            queue,
            &frame,
            (w * k, h * k),
            f.parts,
            f.objects.as_deref(),
        )?;
        let mut picture = Image::from_srgba8(drawn.width, drawn.height, &drawn.rgba).downsample(k);
        if shot.outline.is_some() || shot.shadow.is_some() {
            picture = effects::decorate(&picture, shot.outline, shot.shadow);
        }
        job.frames.push(picture);
        job.frame += 1;
        if job.frame < shot.frames.len() {
            return Ok(false);
        }

        // The picture is complete.
        let mut whole = match &shot.grid {
            Some(grid) => sheet::pack(&job.frames, grid),
            None => job.frames.pop().expect("one frame drawn"),
        };
        effects::fill_edge_colours(&mut whole);
        let rgba = whole.to_srgba8();
        if job.preview {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [whole.width as usize, whole.height as usize],
                &rgba,
            );
            let texture = ctx.load_texture("art_preview", image, egui::TextureOptions::LINEAR);
            self.art.preview = Some(PreviewPicture {
                texture,
                size: (whole.width, whole.height),
                label: format!(
                    "Preview of {}, {} x {} px. Nothing saved yet.",
                    shot.file, whole.width, whole.height
                ),
            });
        } else {
            tf_art::write_png(
                &job.folder.join(&shot.file),
                whole.width,
                whole.height,
                &rgba,
            )?;
            job.manifest.put(shot.entry());
        }
        job.frames.clear();
        job.frame = 0;
        job.shot += 1;
        Ok(job.shot >= job.shots.len())
    }

    /// Work out every picture the settings ask for. `full`: also work out
    /// exact character bounds over every frame (slower), for drawing.
    fn art_plan(&self, max_side: u32, full: bool) -> Result<Vec<Shot>, String> {
        let s = &self.art.settings;
        let mut shots = Vec::new();
        match s.make {
            Make::Icons => {
                let sizes: Vec<u32> = ICON_SIZES
                    .iter()
                    .zip(s.icon_sizes)
                    .filter(|(_, on)| *on)
                    .map(|(n, _)| *n)
                    .rev()
                    .collect();
                if sizes.is_empty() {
                    return Err("Tick at least one size.".into());
                }
                for subject in self.art_subjects(full)? {
                    for &n in &sizes {
                        let file = format!("{}_{}_{n}.png", subject.name, s.angle_file_part());
                        shots.push(self.framed_shot(
                            &subject,
                            file,
                            Kind::Icon,
                            (n, n),
                            max_side,
                        )?);
                    }
                }
            }
            Make::Card => {
                let (_, w, h) = CARD_SIZES[s.card_size.min(CARD_SIZES.len() - 1)];
                for subject in self.art_subjects(full)? {
                    let file = format!("{}_card_{w}x{h}.png", subject.name);
                    shots.push(self.framed_shot(&subject, file, Kind::Still, (w, h), max_side)?);
                }
            }
            Make::Sheet => shots.push(match s.sheet_source {
                SheetSource::Clip => self.clip_sheet(max_side, full)?,
                SheetSource::Weather => self.weather_sheet(max_side)?,
            }),
            Make::Still => {
                let (_, w, h) = STILL_SIZES[s.still_size.min(STILL_SIZES.len() - 1)];
                let smoothing = smoothing_for((w, h), s.smoothing, max_side)?;
                let parts = DrawParts {
                    sky: s.background == Background::Sky,
                    ..DrawParts::SCENE
                };
                let file = format!("{}_{w}x{h}.png", tf_art::file_name_part(&s.name));
                shots.push(Shot {
                    shows: "The 3D view".into(),
                    kind: Kind::Still,
                    frame_size: (w, h),
                    smoothing,
                    frames: vec![FrameJob {
                        frame: self.view_frame(w as f32 / h as f32, self.weather_clock),
                        parts,
                        objects: None,
                        character: self.scene_character(),
                    }],
                    grid: None,
                    pivot: [0.5, 0.5],
                    pixels_per_unit: 100.0,
                    fps: None,
                    looping: None,
                    outline: None,
                    shadow: None,
                    file,
                });
            }
        }
        Ok(shots)
    }

    /// What icons and cards show, one entry per picture.
    fn art_subjects(&self, full: bool) -> Result<Vec<Subject3d>, String> {
        let ground = &self.terrain;
        match self.art.settings.subject {
            Subject::Library => {
                let ids = unique(&self.scatter.highlighted);
                if ids.is_empty() {
                    return Err("Highlight one or more objects in the Library on the left.".into());
                }
                Ok(ids
                    .into_iter()
                    .filter_map(|id| self.scatter.library.get(id))
                    .map(|asset| {
                        let (min, max) = asset.mesh.bounds();
                        Subject3d {
                            name: tf_art::file_name_part(&asset.name),
                            label: asset.name.clone(),
                            min,
                            max,
                            base: Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5),
                            objects: Some(vec![(
                                asset.id.0,
                                vec![InstanceData::new(Mat4::IDENTITY, [0.0; 4])],
                            )]),
                            character: false,
                        }
                    })
                    .collect())
            }
            Subject::Selected => {
                let ids: HashSet<u64> = self.selection.ids(ItemKind::Object).into_iter().collect();
                let mut groups: BTreeMap<u32, Vec<InstanceData>> = BTreeMap::new();
                let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for inst in self
                    .scatter
                    .placements
                    .iter()
                    .filter(|i| ids.contains(&i.id))
                {
                    let Some(asset) = self.scatter.library.get(tf_assets::AssetId(inst.object))
                    else {
                        continue;
                    };
                    let m = inst.transform(ground);
                    let (lo, hi) = asset.mesh.bounds();
                    for c in corners(lo, hi) {
                        let p = m.transform_point3(c);
                        min = min.min(p);
                        max = max.max(p);
                    }
                    groups
                        .entry(inst.object)
                        .or_default()
                        .push(InstanceData::new(m, [0.0; 4]));
                }
                if groups.is_empty() {
                    return Err(
                        "Select placed objects first: pick the Select tool and drag a box over them."
                            .into(),
                    );
                }
                Ok(vec![Subject3d {
                    name: "selected_objects".into(),
                    label: "Selected objects".into(),
                    min,
                    max,
                    base: Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5),
                    objects: Some(groups.into_iter().collect()),
                    character: false,
                }])
            }
            Subject::Character => {
                let ch = self
                    .chars
                    .doc
                    .character
                    .as_ref()
                    .ok_or("No character yet. Bring one in from Characters mode.")?;
                let pose = self.chars.view_pose();
                let offset = self.character_offset();
                let (min, max) = if full {
                    posed_bounds(ch, [pose.as_ref()], offset)
                } else {
                    let (lo, hi) = ch.mesh.bounds();
                    (lo + offset, hi + offset)
                };
                Ok(vec![Subject3d {
                    name: tf_art::file_name_part(&ch.name),
                    label: ch.name.clone(),
                    min,
                    max,
                    base: offset + rest_base(ch),
                    objects: None,
                    character: true,
                }])
            }
        }
    }

    /// One framed picture of `subject`.
    fn framed_shot(
        &self,
        subject: &Subject3d,
        file: String,
        kind: Kind,
        size: (u32, u32),
        max_side: u32,
    ) -> Result<Shot, String> {
        let s = &self.art.settings;
        let view = framing::fit(
            subject.min,
            subject.max,
            s.camera_angle(),
            s.lens(),
            size,
            s.margin(),
        );
        let (outline, shadow) = s.effects(size.0.min(size.1));
        Ok(Shot {
            shows: subject.label.clone(),
            kind,
            frame_size: size,
            smoothing: smoothing_for(size, s.smoothing, max_side)?,
            frames: vec![FrameJob {
                frame: self.subject_frame(&view, framing::eye_direction(s.camera_angle())),
                parts: subject_parts(s, subject.character),
                objects: subject.objects.clone(),
                character: subject.character.then(|| {
                    (
                        self.chars.view_pose(),
                        Mat4::from_translation(self.character_offset()),
                    )
                }),
            }],
            grid: None,
            pivot: if kind == Kind::Icon {
                [0.5, 0.5]
            } else {
                pivot_of(&view, subject.base)
            },
            pixels_per_unit: if kind == Kind::Icon {
                100.0
            } else {
                view.pixels_per_metre
            },
            fps: None,
            looping: None,
            outline,
            shadow,
            file,
        })
    }

    fn clip_sheet(&self, max_side: u32, full: bool) -> Result<Shot, String> {
        let s = &self.art.settings;
        let ch = self
            .chars
            .doc
            .character
            .as_ref()
            .ok_or("No character yet. Bring one in from Characters mode.")?;
        let skel = self
            .chars
            .doc
            .skeleton()
            .ok_or("The character has no skeleton yet. Finish its steps in Characters mode.")?;
        let clip = ch
            .clips
            .get(s.clip)
            .ok_or("The character has no animations yet. Make one in Characters mode.")?;
        let count = s.frames.max(1);
        let times = sheet::frame_times(clip.length, count, clip.looping);
        let rest = Pose::rest(skel);
        let poses: Vec<Pose> = times.iter().map(|&t| clip.sample(skel, &rest, t)).collect();
        let offset = self.character_offset();
        // One framing for every frame, so the character does not jump.
        let (min, max) = if full {
            posed_bounds(ch, poses.iter().map(Some), offset)
        } else {
            let (lo, hi) = ch.mesh.bounds();
            (lo + offset, hi + offset)
        };
        let n = FRAME_SIZES[s.frame_size.min(FRAME_SIZES.len() - 1)];
        let view = framing::fit(min, max, s.camera_angle(), s.lens(), (n, n), s.margin());
        let frame = self.subject_frame(&view, framing::eye_direction(s.camera_angle()));
        let parts = subject_parts(s, true);
        let (outline, shadow) = s.effects(n);
        let grid = Grid::new(count, (s.columns > 0).then_some(s.columns), (n, n), s.gap);
        check_size(grid.size(), max_side)?;
        Ok(Shot {
            file: format!(
                "{}_{}_{}_sheet.png",
                tf_art::file_name_part(&ch.name),
                tf_art::file_name_part(&clip.name),
                s.angle_file_part()
            ),
            kind: Kind::SpriteSheet,
            shows: format!("{}: {}", ch.name, clip.name),
            frame_size: (n, n),
            smoothing: smoothing_for((n, n), s.smoothing, max_side)?,
            frames: poses
                .into_iter()
                .map(|p| FrameJob {
                    frame,
                    parts,
                    objects: None,
                    character: Some((Some(p), Mat4::from_translation(offset))),
                })
                .collect(),
            grid: Some(grid),
            pivot: pivot_of(&view, offset + rest_base(ch)),
            pixels_per_unit: view.pixels_per_metre,
            fps: Some(sheet::playback_fps(clip.length, count, clip.looping)),
            looping: Some(clip.looping),
            outline,
            shadow,
        })
    }

    fn weather_sheet(&self, max_side: u32) -> Result<Shot, String> {
        let s = &self.art.settings;
        let count = s.frames.max(1);
        let n = FRAME_SIZES[s.frame_size.min(FRAME_SIZES.len() - 1)];
        let length = s.weather_seconds.max(0.01);
        let grid = Grid::new(count, (s.columns > 0).then_some(s.columns), (n, n), s.gap);
        check_size(grid.size(), max_side)?;
        let parts = DrawParts {
            sky: s.background == Background::Sky,
            previews: false,
            ..DrawParts::VIEW
        };
        let (outline, shadow) = s.effects(n);
        Ok(Shot {
            file: format!("{}_weather_sheet.png", tf_art::file_name_part(&s.name)),
            kind: Kind::SpriteSheet,
            shows: "Weather over time".into(),
            frame_size: (n, n),
            smoothing: smoothing_for((n, n), s.smoothing, max_side)?,
            frames: sheet::frame_times(length, count, false)
                .into_iter()
                .map(|t| FrameJob {
                    frame: self.view_frame(1.0, self.weather_clock + t),
                    parts,
                    objects: None,
                    character: self.scene_character(),
                })
                .collect(),
            grid: Some(grid),
            pivot: [0.5, 0.5],
            pixels_per_unit: 100.0,
            fps: Some(sheet::playback_fps(length, count, false)),
            looping: Some(false),
            outline,
            shadow,
        })
    }

    /// The character as the 3D view shows it, but in its own colours: the
    /// view may be showing which bone moves each part.
    fn scene_character(&self) -> Option<(Option<Pose>, Mat4)> {
        self.chars
            .doc
            .character
            .is_some()
            .then(|| (self.chars.view_pose(), self.character_placement()))
    }

    /// The 3D view's camera at `aspect`, with the weather at `seconds`.
    fn view_frame(&self, aspect: f32, seconds: f32) -> FrameSettings {
        let weather = WeatherState::compute(&self.weather, seconds).uniforms();
        FrameSettings {
            view_proj: self.camera.view_projection(aspect),
            camera_pos: self.camera.position,
            weather,
            precipitation: match self.settings.weather_view {
                WeatherView::Hidden => Precipitation::Hidden,
                WeatherView::Moving | WeatherView::Still => Precipitation::Shown,
            },
            // The 3D view as it looks now, so with the scene's look.
            look: self.look.uniforms(1080),
            look_overlay: self.look.needs_overlay(),
            fov_y: self.camera.fov_y,
            ..self.art_frame_base()
        }
    }

    /// A camera fitted to a subject, lit as the settings say.
    fn subject_frame(&self, view: &View, eye_dir: Vec3) -> FrameSettings {
        let weather = match self.art.settings.light {
            Light::Studio => studio_light(eye_dir),
            Light::Scene => WeatherState::compute(&self.weather, self.weather_clock).uniforms(),
        };
        FrameSettings {
            view_proj: view.view_proj,
            camera_pos: view.eye,
            weather,
            ..self.art_frame_base()
        }
    }

    /// No brush rings, grid or falling rain: just the picture.
    pub(crate) fn art_frame_base(&self) -> FrameSettings {
        let (_, max_h) = self.terrain.range();
        FrameSettings {
            view_proj: Mat4::IDENTITY,
            camera_pos: Vec3::ZERO,
            weather: studio_light(Vec3::Z),
            precipitation: Precipitation::Hidden,
            brush: None,
            marker: None,
            plant_preview_removes: false,
            grid_spacing: 0.0,
            max_height: max_h.max(1.0),
            // No painted look: its paper would cover the see-through edges.
            look: Default::default(),
            look_overlay: false,
            fov_y: 60f32.to_radians(),
            picture_height: 0,
        }
    }
}

/// What to draw for a framed subject.
fn subject_parts(s: &ArtSettings, character: bool) -> DrawParts {
    DrawParts {
        sky: s.background == Background::Sky,
        character,
        ..DrawParts::NONE
    }
}

fn background_row(ui: &mut egui::Ui, s: &mut ArtSettings) {
    ui.label("Background").note("What is behind the subject.");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut s.background, Background::SeeThrough, "See-through")
            .note("No background: the picture is transparent around the subject.");
        ui.selectable_value(&mut s.background, Background::Sky, "Sky")
            .note("The scene's sky behind the subject.");
    });
    ui.end_row();
}

fn smoothing_row(ui: &mut egui::Ui, s: &mut ArtSettings) {
    let help = "Smoothing (supersampling): the picture is drawn this many times bigger, then shrunk, so edges come out smooth. Higher takes longer.";
    ui.label("Smoothing").note(help);
    ui.add(egui::Slider::new(&mut s.smoothing, 1..=4).suffix(" ×"))
        .note(help);
    ui.end_row();
}

fn pick_size(
    ui: &mut egui::Ui,
    id: &str,
    index: &mut usize,
    names: impl Iterator<Item = String>,
    help: &str,
) {
    let names: Vec<String> = names.collect();
    let shown = names.get(*index).cloned().unwrap_or_default();
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(210.0)
        .show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(index, i, name);
            }
        })
        .response
        .note(help);
}

/// The preview, on a checkerboard so see-through parts show.
fn show_preview(ui: &mut egui::Ui, p: &PreviewPicture) {
    let width = ui.available_width().min(320.0);
    let scale = width / p.size.0.max(p.size.1) as f32;
    let size = egui::vec2(p.size.0 as f32 * scale, p.size.1 as f32 * scale);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let cell = 8.0;
    let (a, b) = (
        ui.visuals().extreme_bg_color,
        ui.visuals().widgets.inactive.bg_fill,
    );
    let (cols, rows) = ((size.x / cell).ceil() as i32, (size.y / cell).ceil() as i32);
    for y in 0..rows {
        for x in 0..cols {
            let min = rect.min + egui::vec2(x as f32 * cell, y as f32 * cell);
            let r = egui::Rect::from_min_size(min, egui::vec2(cell, cell)).intersect(rect);
            painter.rect_filled(r, 0.0, if (x + y) % 2 == 0 { a } else { b });
        }
    }
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(p.texture.id(), rect, uv, Color32::WHITE);
}

/// A preview is quick: store images shrink to fit the Inspector.
fn shrink_for_preview(mut shot: Shot) -> Shot {
    if shot.grid.is_none() {
        let (w, h) = shot.frame_size;
        let longest = w.max(h);
        if longest > PREVIEW_SIDE {
            let f = PREVIEW_SIDE as f32 / longest as f32;
            shot.frame_size = (
                ((w as f32 * f).round() as u32).max(1),
                ((h as f32 * f).round() as u32).max(1),
            );
            // Outlines and shadows shrink with the picture.
            if let Some(o) = &mut shot.outline {
                o.width *= f;
            }
            if let Some(sh) = &mut shot.shadow {
                sh.offset = (sh.offset.0 * f, sh.offset.1 * f);
                sh.blur *= f;
            }
        }
    }
    shot
}

/// Clear, even light from the camera's upper left, with no fog, cloud
/// shadows, rain or snow. `eye_dir` points from the subject to the camera.
pub fn studio_light(eye_dir: Vec3) -> WeatherUniforms {
    let mut s = WeatherSettings::default();
    WeatherPreset::Clear.apply(&mut s);
    s.time_of_day = 13.0;
    s.clouds = 0.0;
    s.fog = 0.0;
    s.rain = 0.0;
    s.snow = 0.0;
    s.wetness = 0.0;
    s.snow_cover = 0.0;
    s.wind_speed = 0.0;
    let mut u = WeatherState::compute(&s, 0.0).uniforms();
    let l = studio_light_dir(eye_dir);
    u.light_dir = [l.x, l.y, l.z, 0.0];
    // A little softer than the midday sun, so pale things keep their shape.
    for c in &mut u.light_color[..3] {
        *c *= 0.85;
    }
    u.clouds[0] = 0.0;
    u.fog[0] = 0.0;
    u.fog_color[3] = 0.0;
    u.precip = [0.0; 4];
    u
}

/// From the subject towards the light: in front, above and to the left of
/// the camera.
pub fn studio_light_dir(eye_dir: Vec3) -> Vec3 {
    let e = eye_dir.normalize_or(Vec3::Z);
    let up = if e.y.abs() > 0.999 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    // The camera looks along -e; its right is (-e) x up.
    let right = (-e).cross(up).normalize_or(Vec3::X);
    let above = right.cross(-e).normalize_or(Vec3::Y);
    (e * 0.9 + above * 0.8 - right * 0.55).normalize()
}

/// How much bigger to draw a `size` picture: the chosen smoothing, cut
/// down to what the graphics card can draw.
pub fn smoothing_for(size: (u32, u32), wanted: u32, max_side: u32) -> Result<u32, String> {
    check_size(size, max_side)?;
    let longest = size.0.max(size.1).max(1);
    Ok(wanted.clamp(1, 8).min((max_side / longest).max(1)))
}

fn check_size((w, h): (u32, u32), max_side: u32) -> Result<(), String> {
    if w.max(h) > max_side {
        return Err(format!(
            "A picture of {w} x {h} px is too big for this graphics card (at most {max_side} px on a side). Pick a smaller size or fewer frames."
        ));
    }
    Ok(())
}

/// Where `base` lands, counted from the picture's bottom left as Unity does.
fn pivot_of(view: &View, base: Vec3) -> [f32; 2] {
    let (u, v) = view.to_picture(base);
    [u.clamp(0.0, 1.0), (1.0 - v).clamp(0.0, 1.0)]
}

/// The middle of the bottom of the character's rest shape.
fn rest_base(ch: &tf_anim::Character) -> Vec3 {
    let (lo, hi) = ch.mesh.bounds();
    Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5)
}

/// The box around the character over all `poses`.
fn posed_bounds<'a>(
    ch: &tf_anim::Character,
    poses: impl IntoIterator<Item = Option<&'a Pose>>,
    offset: Vec3,
) -> (Vec3, Vec3) {
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for pose in poses {
        for p in ch.deformed(pose).0 {
            min = min.min(p + offset);
            max = max.max(p + offset);
        }
    }
    if min.x > max.x {
        return (offset, offset);
    }
    (min, max)
}

fn corners(lo: Vec3, hi: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    })
}

/// Each id once, in the order first seen.
fn unique(ids: &[tf_assets::AssetId]) -> Vec<tf_assets::AssetId> {
    let mut seen = HashSet::new();
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The folder relative to where TerraForge was started, when it is inside.
fn short_path(path: &Path) -> String {
    let here = std::env::current_dir().unwrap_or_default();
    path.strip_prefix(&here)
        .unwrap_or(path)
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_light_comes_from_the_front_above_and_left() {
        for preset in AnglePreset::ALL {
            let e = framing::eye_direction(preset.angle());
            let l = studio_light_dir(e);
            assert!(l.dot(e) > 0.3, "{preset:?}: light behind the subject");
            if preset != AnglePreset::Top {
                assert!(l.y > 0.3, "{preset:?}: light not from above");
                // Left of the camera: against the camera's right.
                let right = (-e).cross(Vec3::Y).normalize();
                assert!(l.dot(right) < 0.0, "{preset:?}: light not from the left");
            }
        }
    }

    #[test]
    fn studio_light_has_no_fog_rain_or_cloud() {
        let u = studio_light(Vec3::Z);
        assert_eq!(u.precip, [0.0; 4]);
        assert_eq!(u.fog[0], 0.0);
        assert_eq!(u.clouds[0], 0.0);
        assert!(u.light_color[0] > 0.1, "studio light is dark");
    }

    #[test]
    fn smoothing_fits_the_graphics_card() {
        assert_eq!(smoothing_for((256, 256), 4, 8192), Ok(4));
        assert_eq!(smoothing_for((3840, 2160), 4, 8192), Ok(2));
        assert_eq!(smoothing_for((3840, 2160), 4, 4096), Ok(1));
        assert!(smoothing_for((9000, 100), 1, 8192).is_err());
        assert_eq!(smoothing_for((64, 64), 0, 8192), Ok(1));
    }

    #[test]
    fn choosing_what_to_make_sets_matching_defaults() {
        let mut s = ArtSettings::default();
        assert_eq!(s.make, Make::Icons);
        assert_eq!(s.background, Background::SeeThrough);
        assert!(s.shadow);
        s.choose(Make::Sheet);
        assert!(s.flat_lens, "sprite sheets default to no perspective");
        assert_eq!(s.angle, AnglePreset::Side);
        s.choose(Make::Still);
        assert_eq!(s.background, Background::Sky);
        assert!(!s.effects_apply(), "store images have no outline or shadow");
        assert_eq!(s.effects(1000), (None, None));
    }

    #[test]
    fn effects_scale_with_the_picture() {
        let mut s = ArtSettings {
            outline: true,
            ..Default::default()
        };
        let (o, sh) = s.effects(200);
        let (o, sh) = (o.unwrap(), sh.unwrap());
        assert!((o.width - 3.0).abs() < 1e-4);
        assert!((sh.offset.0 - 4.0).abs() < 1e-4);
        assert!((sh.blur - 6.0).abs() < 1e-4);
        assert!((sh.opacity - 0.45).abs() < 1e-4);
        s.background = Background::Sky;
        assert_eq!(s.effects(200), (None, None));
    }

    #[test]
    fn previews_of_big_pictures_shrink() {
        let shot = Shot {
            file: "a.png".into(),
            kind: Kind::Still,
            shows: String::new(),
            frame_size: (1920, 1080),
            smoothing: 2,
            frames: Vec::new(),
            grid: None,
            pivot: [0.5, 0.5],
            pixels_per_unit: 100.0,
            fps: None,
            looping: None,
            outline: None,
            shadow: None,
        };
        let small = shrink_for_preview(shot);
        assert_eq!(small.frame_size, (640, 360));
    }

    #[test]
    fn sheet_entries_list_every_frame_from_the_bottom() {
        let grid = Grid::new(3, Some(2), (64, 64), 2);
        let frame = || FrameJob {
            frame: FrameSettings {
                view_proj: Mat4::IDENTITY,
                camera_pos: Vec3::ZERO,
                weather: studio_light(Vec3::Z),
                precipitation: Precipitation::Hidden,
                brush: None,
                marker: None,
                plant_preview_removes: false,
                grid_spacing: 0.0,
                max_height: 1.0,
                look: Default::default(),
                look_overlay: false,
                fov_y: 1.0,
                picture_height: 64,
            },
            parts: DrawParts::NONE,
            objects: None,
            character: None,
        };
        let shot = Shot {
            file: "hero_walk_side_sheet.png".into(),
            kind: Kind::SpriteSheet,
            shows: "Hero: Walk".into(),
            frame_size: (64, 64),
            smoothing: 1,
            frames: vec![frame(), frame(), frame()],
            grid: Some(grid),
            pivot: [0.5, 0.1],
            pixels_per_unit: 32.0,
            fps: Some(12.0),
            looping: Some(true),
            outline: None,
            shadow: None,
        };
        let e = shot.entry();
        assert_eq!((e.width, e.height), grid.size());
        assert_eq!(e.frames.len(), 3);
        assert_eq!(e.frames[0].name, "hero_walk_side_sheet_0");
        // The first row is at the top of the picture, so highest from the bottom.
        assert!(e.frames[0].y > e.frames[2].y);
        assert_eq!(e.pixels_per_unit, 32.0);
        assert_eq!(e.looping, Some(true));
    }

    #[test]
    fn counts_read_plainly() {
        assert_eq!(count(1, "picture"), "1 picture");
        assert_eq!(count(3, "file"), "3 files");
    }
}
