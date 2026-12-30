//! The fixed window layout. Nine regions, always in the same places:
//!
//! ```text
//! +---------------------------- Top bar ----------------------------+
//! | Tool  | Scene list | Tool options strip      | Guide            |
//! | shelf |------------| Viewport                |------------------|
//! |       | Library    |                         | Inspector        |
//! +--------------------------- Timeline ----------------------------+
//! +-------------------------- Status bar ---------------------------+
//! ```
//!
//! Changing mode changes what is inside the Tool shelf and the Inspector,
//! never where the regions are. Only the user resizes a region, by dragging
//! its edge, and Layout > Reset layout puts every size back. Window hides
//! and shows regions; Layout saves and brings back arrangements.
//! Focus mode (F11) draws only one region besides the Top bar, the tool
//! options strip, the Viewport and the Status bar; see help/mod.rs.
//! The rules behind this are in docs/UI-RULES.md.

use crate::app::{EditorApp, SceneItem, Tool};
use crate::guide::{Spot, Spotted};
use crate::help::{HelpTab, Note, Region};
use crate::settings::{Detail, GuidePacing, HoverSpeed, Settings, Theme, WeatherView};
use eframe::egui::{self, Align, Align2, IntoAtoms, Layout, RichText};
use serde::{Deserialize, Serialize};

/// The nine modes. A mode chooses which tools and settings are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Scene,
    #[default]
    Terrain,
    /// Build props and buildings from shapes, as in Blender.
    Model,
    PaintScatter,
    Materials,
    SkyWeather,
    Characters,
    Effects,
    /// Make short game sounds (the sound maker).
    Sound,
    Animate,
    /// Game rules as Logic graphs.
    Logic,
    /// The game's menus, HUD and other screens.
    GameUi,
}

impl Mode {
    pub const ALL: [Mode; 12] = [
        Self::Scene,
        Self::Terrain,
        Self::Model,
        Self::PaintScatter,
        Self::Materials,
        Self::SkyWeather,
        Self::Characters,
        Self::Effects,
        Self::Sound,
        Self::Animate,
        Self::Logic,
        Self::GameUi,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Scene => "Scene",
            Self::Terrain => "Terrain",
            Self::Model => "Model",
            Self::PaintScatter => "Paint and Scatter",
            Self::Materials => "Materials",
            Self::SkyWeather => "Sky and Weather",
            Self::Characters => "Characters and Rigging",
            Self::Effects => "Effects",
            Self::Sound => "Sound",
            Self::Animate => "Animate",
            Self::Logic => "Logic",
            Self::GameUi => "Menus and HUD",
        }
    }

    /// The tab's name in a narrow window: the same words, shortened.
    pub fn short_label(self) -> &'static str {
        match self {
            Self::PaintScatter => "Paint",
            Self::SkyWeather => "Sky",
            Self::Characters => "Characters",
            Self::GameUi => "Menus",
            other => other.label(),
        }
    }

    /// The tab's name as the top bar shows it now: short in a narrow window.
    pub fn shown_label(self, ctx: &egui::Context) -> &'static str {
        if ctx.content_rect().width() < NARROW_MODE_ROW {
            self.short_label()
        } else {
            self.label()
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Scene => {
                "Look at the whole scene and change the object you pick in the Scene list."
            }
            Self::Terrain => "Shape the ground.",
            Self::Model => {
                "Build props, buildings and other models from shapes, then export them for Unity."
            }
            Self::PaintScatter => {
                "Paint ground materials, spread objects and paint plants that react to the weather."
            }
            Self::Materials => {
                "Build how a surface looks by linking nodes, see it on a ball, and export it for Unity."
            }
            Self::SkyWeather => "Set the sun, sky, fog and weather.",
            Self::Characters => "Bring in characters and give them a skeleton so they can move.",
            Self::Effects => {
                "Make particle effects such as sparks, splashes, spell trails and portals."
            }
            Self::Sound => {
                "Make short game sounds (jumps, pickups, hits) from presets and sliders, and save them to the Library."
            }
            Self::Animate => "Set what happens when, on the Timeline.",
            Self::Logic => {
                "Make game rules by linking boxes: when something happens, do something. Play runs them."
            }
            Self::GameUi => {
                "Make the game's menus, HUD and settings screens. They show over the game while playing."
            }
        }
    }

    /// The tools this mode puts in the Tool shelf.
    pub fn tools(self) -> &'static [Tool] {
        match self {
            Self::Scene => &[Tool::Look, Tool::Select, Tool::Prepare, Tool::RenderImages],
            Self::Terrain => &[
                Tool::Look,
                Tool::Sculpt,
                Tool::Lake,
                Tool::River,
                Tool::Ripple,
                Tool::TerrainGraph,
            ],
            Self::Model => &[
                Tool::Look,
                Tool::Select,
                Tool::Move,
                Tool::Turn,
                Tool::Resize,
                Tool::Transform,
                Tool::Knife,
                Tool::PaintTexture,
                Tool::Sculpt,
            ],
            Self::PaintScatter => &[
                Tool::Look,
                Tool::Paint,
                Tool::Scatter,
                Tool::Erase,
                Tool::Plants,
                Tool::Biomes,
            ],
            Self::Characters => &[Tool::Look, Tool::Markers, Tool::Pose, Tool::AddJoints],
            Self::Animate => &[
                Tool::Look,
                Tool::Select,
                Tool::Move,
                Tool::Turn,
                Tool::Resize,
                Tool::Transform,
            ],
            _ => &[Tool::Look],
        }
    }

    /// The tool a number key picks in this mode: the first in the Tool
    /// shelf with that key.
    pub fn tool_for_key(self, key: &str) -> Option<Tool> {
        self.tools().iter().copied().find(|t| t.key() == key)
    }

    /// What is still to be built in this mode, said plainly.
    fn not_built_yet(self) -> Option<&'static str> {
        match self {
            Self::Scene
            | Self::Terrain
            | Self::Model
            | Self::PaintScatter
            | Self::Materials
            | Self::SkyWeather
            | Self::Characters
            | Self::Effects
            | Self::Sound
            | Self::Animate
            | Self::Logic
            | Self::GameUi => None,
        }
    }
}

/// Below this window width (points), long tab names use [`Mode::short_label`].
const NARROW_TOP_BAR: f32 = 1760.0;

/// Region sizes the user can drag. Saved between sessions.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutState {
    /// Changing this gives every region a new id, so egui forgets dragged
    /// sizes and uses the defaults again.
    pub generation: u32,
    /// The Timeline shrunk to one row.
    pub timeline_small: bool,
    /// The starting sizes and hidden regions, from Layout menu (Unity's
    /// Layout menu and Unreal's saved layouts).
    pub sizes: LayoutSizes,
    /// The arrangement saved with Layout > Save my layout.
    pub saved: Option<LayoutSizes>,
    /// Which tab the right column shows.
    pub right_tab: RightTab,
    /// The History tab is open beside the Inspector.
    pub history_tab: bool,
    /// The Phones tab is open beside the Inspector.
    pub phones_tab: bool,
    /// The sizes of the regions as drawn last frame, for Save my layout.
    #[serde(skip)]
    pub drawn: LayoutSizes,
}

/// Region widths and the regions hidden from Window menu.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutSizes {
    pub left: f32,
    pub right: f32,
    pub timeline: f32,
    /// Window > Tool shelf unticked.
    pub hide_tool_shelf: bool,
    /// Window > Lists and Library unticked.
    pub hide_left: bool,
    /// Window > Timeline unticked.
    pub hide_timeline: bool,
}

impl Default for LayoutSizes {
    fn default() -> Self {
        Self {
            left: 260.0,
            right: 320.0,
            timeline: 190.0,
            hide_tool_shelf: false,
            hide_left: false,
            hide_timeline: false,
        }
    }
}

impl LayoutSizes {
    /// Layout menu's ready-made arrangements: name, hover note, sizes.
    pub fn presets() -> [(&'static str, &'static str, LayoutSizes); 3] {
        let d = LayoutSizes::default();
        [
            ("Default", "Every region at its starting size.", d),
            (
                "Wide graph and view",
                "Narrower side columns and no Tool shelf, for more room in the middle. Number keys still pick tools.",
                LayoutSizes {
                    left: 210.0,
                    right: 270.0,
                    hide_tool_shelf: true,
                    ..d
                },
            ),
            (
                "Small screen",
                "The narrowest columns, no Tool shelf and a short Timeline, for a laptop.",
                LayoutSizes {
                    left: 190.0,
                    right: 260.0,
                    timeline: 110.0,
                    hide_tool_shelf: true,
                    ..d
                },
            ),
        ]
    }
}

/// The tabs of the right column: the Inspector, and History and Phones
/// once opened from the Window menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RightTab {
    #[default]
    Inspector,
    History,
    Phones,
}

const TOP_BAR_HEIGHT: f32 = 40.0;
const MODE_ROW_HEIGHT: f32 = 40.0;
/// Under this window width the mode tabs use their short names.
pub(crate) const NARROW_MODE_ROW: f32 = 1500.0;
const STATUS_HEIGHT: f32 = 34.0;
const SHELF_WIDTH: f32 = 150.0;
const TIMELINE_ROW: f32 = 34.0;
const GUIDE_IDLE: f32 = 64.0;
const GUIDE_RUNNING: f32 = 330.0;

impl EditorApp {
    /// Draw all nine regions. Order matters to egui: outer panels first.
    pub fn layout(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let g = self.layout_state.generation;

        if self.live.connected() {
            egui::Panel::top("ai_bar")
                .exact_size(TOP_BAR_HEIGHT)
                .frame(
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(52, 40, 72))
                        .inner_margin(egui::Margin::symmetric(8, 0)),
                )
                .show(ui, |ui| self.ai_bar(ui));
        }
        let r = egui::Panel::top("top_bar")
            .exact_size(TOP_BAR_HEIGHT)
            .show(ui, |ui| self.top_bar(ui));
        self.help.drawn(None, r.response.rect);
        let r = egui::Panel::top("mode_tabs")
            .exact_size(MODE_ROW_HEIGHT)
            .show(ui, |ui| self.mode_tabs(ui));
        self.help.drawn(None, r.response.rect);
        let r = egui::Panel::bottom("status_bar")
            .exact_size(STATUS_HEIGHT)
            .show(ui, |ui| self.status_bar(ui));
        self.help.drawn(None, r.response.rect);
        // A running guide has the whole right edge, outside the Inspector,
        // so there's one place to look (guide/panel.rs).
        if let Some(rect) = self.guide_column(ui) {
            self.help.drawn(None, rect);
        }

        // Each mode shows only the regions it needs (mode_panels.rs), and
        // Focus mode only the one in use (help/mod.rs).
        let visible = self.visible_regions();
        let shown = visible.panels;
        if shown.timeline {
            let timeline = egui::Panel::bottom(format!("timeline_{g}"));
            let timeline = if self.layout_state.timeline_small {
                timeline.exact_size(TIMELINE_ROW)
            } else {
                timeline
                    .resizable(true)
                    .default_size(self.layout_state.sizes.timeline)
                    .size_range(80.0..=400.0)
            };
            let editing = !self.playing();
            let r = timeline.show(ui, |ui| {
                ui.add_enabled_ui(editing, |ui| self.timeline(ui));
            });
            self.layout_state.drawn.timeline = r.response.rect.height();
            self.help.drawn(Some(Region::Timeline), r.response.rect);
        }

        if shown.tool_shelf {
            let r = egui::Panel::left("tool_shelf")
                .exact_size(SHELF_WIDTH)
                .show(ui, |ui| {
                    let editing = !self.playing();
                    ui.add_enabled_ui(editing, |ui| self.tool_shelf(ui));
                });
            self.help.drawn(Some(Region::ToolShelf), r.response.rect);
        }
        // The left column holds the lists and Library, and the help panel
        // (Glossary, the other help tabs and the Rigging steps) at its foot.
        // A running guide has its own column at the right edge.
        if shown.left_column() || shown.guide {
            let r = egui::Panel::left(format!("left_column_{g}"))
                .resizable(true)
                .default_size(self.layout_state.sizes.left)
                .size_range(180.0..=480.0)
                .show(ui, |ui| self.left_column(ui));
            self.layout_state.drawn.left = r.response.rect.width();
            if shown.left_column() {
                self.help.drawn(Some(Region::LeftColumn), r.response.rect);
            }
        }
        if visible.inspector {
            let r = egui::Panel::right(format!("right_column_{g}"))
                .resizable(true)
                .default_size(self.layout_state.sizes.right)
                .size_range(240.0..=520.0)
                .show(ui, |ui| {
                    // The Phones tab works while playing: it tests the game
                    // on a phone. right_column keeps the rest still.
                    let editing = !self.playing() || self.phones_shown();
                    ui.add_enabled_ui(editing, |ui| self.right_column(ui, frame));
                });
            self.layout_state.drawn.right = r.response.rect.width();
        }

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let r = egui::Panel::top("tool_options")
                .exact_size(TOP_BAR_HEIGHT)
                .show(ui, |ui| {
                    if self.playing() {
                        ui.horizontal_centered(|ui| {
                            ui.label(crate::play::STOP_HINT);
                        });
                    } else if self.mode == Mode::GameUi {
                        self.game_ui_tool_options(ui);
                    } else if self.mode == Mode::Materials && self.textures.open {
                        self.texture_tool_options(ui);
                    } else if self.mode == Mode::Materials {
                        self.material_tool_options(ui);
                    } else if self.mode == Mode::Logic {
                        self.logic_tool_options(ui);
                    } else if self.mode == Mode::Sound {
                        // No camera here, so no Look around strip.
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new("Sound maker").strong());
                            ui.separator();
                            ui.label("Pick a preset in the Inspector, then drag the sliders. Space plays the sound.");
                        });
                    } else {
                        self.tool_options(ui);
                    }
                });
            self.help.drawn(None, r.response.rect);
            let r = egui::CentralPanel::no_frame().show(ui, |ui| {
                // Materials mode shows its node graph where the 3D view is.
                // Playing always shows the world, also from Logic mode.
                if self.playing() {
                    self.viewport(ui, frame);
                } else if self.mode == Mode::Logic {
                    self.logic_canvas(ui);
                } else if self.terrain_graph_shown() {
                    self.terrain_graph_canvas(ui);
                } else if self.mode == Mode::GameUi {
                    self.game_ui_canvas(ui);
                } else if self.mode == Mode::Materials && self.textures.open {
                    self.texture_canvas(ui);
                } else if self.mode == Mode::Materials {
                    self.material_canvas(ui);
                } else if self.mode == Mode::Sound {
                    self.sound_mode_view(ui);
                } else {
                    self.viewport(ui, frame);
                }
            });
            self.help.drawn(Some(Region::Viewport), r.response.rect);
        });

        self.settings_window(ui.ctx());
        self.notices_window(ui.ctx());
        self.left_off_card(ui.ctx());
        // Remember the region a press landed in, for Focus mode.
        self.help.finish_frame(ui.ctx());
    }

    // ---- Top bar ----------------------------------------------------------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            // A narrow window packs the top bar tighter, so Play, Undo and
            // Saved all keep their own room.
            if ui.ctx().content_rect().width() < NARROW_TOP_BAR {
                let s = ui.spacing_mut();
                s.button_padding.x = s.button_padding.x.min(6.0);
                s.item_spacing.x = s.item_spacing.x.min(4.0);
            }
            // While playing, nothing else is edited: Stop first.
            let editing = !self.playing();
            ui.add_enabled_ui(editing, |ui| self.menus(ui));
            ui.separator();
            ui.separator();
            self.play_buttons(ui);
            // Phones sit with Play while playing: they test the game on a phone.
            if self.playing()
                && ui
                    .button("Phones")
                    .note("Phones\nPlay with phones' tilt and touch. Opens the Phones tab beside the Inspector.")
                    .clicked()
            {
                self.open_right_tab(RightTab::Phones);
            }
            // A narrow window can't fit Undo and Redo after the modes and
            // Play: they stay in the Edit menu (Ctrl+Z, Ctrl+Y) so they
            // never cover Play.
            let undo_fits = ui.available_width() > 320.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Settings")
                    .note("Theme, text size, motion, detail level, mouse and autosave.")
                    .clicked()
                {
                    self.settings_open = true;
                }
                if let Some(version) = self.updater.ready_version() {
                    let text = RichText::new(format!("Update {version} ready"))
                        .color(ui.visuals().hyperlink_color);
                    if ui
                        .button(text)
                        .note("A newer TerraForge is ready to install. Opens Settings > Updates.")
                        .clicked()
                    {
                        self.settings_open = true;
                    }
                }
                self.save_state_button(ui);
                if !undo_fits {
                    return;
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo")).disabled_note("Nothing to redo. Redo brings back a change you undid.")
                    .note("Do the last undone change again. Ctrl+Y")
                    .clicked()
                {
                    self.redo();
                }
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo")).disabled_note("Nothing to undo yet.")
                    .note("Take back the last change. Ctrl+Z. Edit > Undo history lists the last changes.")
                    .clicked()
                {
                    self.undo();
                }
            });
        });
    }

    /// The row of twelve mode tabs under the top bar: a picture and the
    /// full name on each, so a mode is found by its shape before its word.
    /// A row of its own keeps the full names and pictures at every window
    /// width, and leaves Play, Undo and Saved their room in the top bar.
    fn mode_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let editing = !self.playing();
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().icon_spacing = 5.0;
            let narrow = ui.ctx().content_rect().width() < NARROW_MODE_ROW;
            for mode in Mode::ALL {
                let label = if narrow {
                    mode.short_label()
                } else {
                    mode.label()
                };
                let button = egui::Button::selectable(
                    self.mode == mode,
                    (crate::ui_kit::Glyph::of_mode(mode).atom(16.0), label),
                );
                let note = if label == mode.label() {
                    mode.help().to_owned()
                } else {
                    format!("{}: {}", mode.label(), mode.help())
                };
                if ui
                    .add_enabled(editing, button)
                    .disabled_note("Stop playing first (F5 or Esc) to change mode.")
                    .note(note)
                    .spot(Spot::ModeTab(mode))
                    .clicked()
                {
                    self.set_mode(mode);
                }
            }
        });
    }

    /// "Saved" or "Not saved" beside Undo, in words and colour. Pressing it saves.
    fn save_state_button(&mut self, ui: &mut egui::Ui) {
        use crate::project::{SaveState, ago};
        let p = &self.project;
        use crate::ui_kit::Tone;
        let (text, colour, tone) = match self.save_state() {
            SaveState::Saved if p.path.is_some() => {
                ("Saved", ui.visuals().weak_text_color(), Tone::Good)
            }
            SaveState::Saved => ("Not saved yet", ui.visuals().weak_text_color(), Tone::Off),
            SaveState::Changed => ("Not saved", ui.visuals().warn_fg_color, Tone::Busy),
        };
        let changed = self.save_state() == SaveState::Changed;
        let mut hover = match (&p.path, p.last_save) {
            (None, _) => "This scene has no file yet. Ctrl+S asks where to save it.".to_string(),
            (Some(path), Some(t)) => format!("Saved to {} {}.", path.display(), ago(t)),
            (Some(path), None) => format!("Opened from {}.", path.display()),
        };
        if changed && p.path.is_some() {
            hover.push_str(" It has changed since. Ctrl+S or a click here saves it.");
        }
        match (&p.last_autosave, self.settings.autosave_minutes) {
            (_, 0) => hover.push_str(" Autosave is off (Settings)."),
            (Some((t, path)), m) => hover.push_str(&format!(
                " Autosave keeps a copy every {m} minute{} while there are changes; the last went to {} {}.",
                if m == 1 { "" } else { "s" },
                path.display(),
                ago(*t)
            )),
            (None, m) => hover.push_str(&format!(
                " Autosave keeps a copy every {m} minute{} while there are changes.",
                if m == 1 { "" } else { "s" }
            )),
        }
        let dot = crate::ui_kit::dot(tone, ui.visuals().dark_mode);
        let button = egui::Button::new((dot, RichText::new(text).color(colour)));
        if ui.add(button).note(hover).clicked() {
            self.save_scene();
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        // Plain menu buttons rather than egui's MenuBar, which takes the
        // whole row and would hide the mode tabs.
        {
            ui.menu_button("File", |ui| {
                if ui
                    .button("New scene  (Ctrl+N)")
                    .note("A fresh terrain and an empty scene. Changes not saved yet go to the autosave first.")
                    .clicked()
                {
                    self.new_scene();
                }
                if ui
                    .button("Open an example game")
                    .note("Opens Coin hunt, a finished small game, as a new scene to play, look inside and change. Changes not saved yet go to the autosave first.")
                    .clicked()
                {
                    self.open_example_game();
                }
                if ui
                    .button("Open scene...  (Ctrl+O)")
                    .note("A .tfscene file: terrain, objects, plants, water, weather, characters, models, effect, timeline and camera.")
                    .clicked()
                {
                    self.open_scene_dialog();
                }
                if ui
                    .button("Save scene  (Ctrl+S)")
                    .note("Saves everything in the scene to its .tfscene file. The first time, asks where.")
                    .clicked()
                {
                    self.save_scene();
                }
                if ui
                    .button("Save scene as...  (Ctrl+Shift+S)")
                    .note("Saves the scene to a new file. Ctrl+S saves there from then on.")
                    .clicked()
                {
                    self.save_scene_as();
                }
                if ui
                    .button("Open an autosave...")
                    .note(format!(
                        "Copies TerraForge keeps in the {} folder while you work, and when it closes with changes not saved.",
                        crate::project::AUTOSAVE_DIR
                    ))
                    .clicked()
                {
                    self.open_autosave_dialog();
                }
                ui.separator();
                if ui
                    .button("Build your game...")
                    .spot(Spot::Named("file.build"))
                    .note("Makes a folder with your game in it that anyone can run, with no Terra Forge needed. Opens the Build tab at the foot of the left column.")
                    .clicked()
                {
                    self.open_build();
                }
                ui.separator();
                if ui
                    .button("Open a model...")
                    .note("Bring in a character or object: .glb, .gltf, .fbx or .obj.")
                    .clicked()
                {
                    self.open_model_dialog();
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::Animate]) {
                    ui.separator();
                    if ui
                        .button("Export whole scene (.glb)")
                        .note(
                            "The ground, water, objects, plants, character, cameras, sun and the timeline's animation in one glTF file, for Blender, Godot, Unreal or Unity.",
                        )
                        .clicked()
                    {
                        self.export_scene_gltf();
                    }
                }
                // Each mode lists only its own exports (mode_panels.rs).
                if self.file_menu_shows(&[Mode::Scene, Mode::Terrain, Mode::PaintScatter]) {
                    ui.separator();
                    if ui
                        .button("Import heightmap (.raw or .png)")
                        .note("Shows the file as a preview first. You can undo it.")
                        .clicked()
                        && let Some(path) = crate::file_dialog::FileDialog::new()
                            .add_filter("Heightmap", &["raw", "r16", "png"])
                            .pick_file()
                    {
                        self.import_heightmap_file(&path);
                    }
                    if ui
                        .button("Export terrain for Unity")
                        .note("Heightmap, paint layers and a note with the Unity settings.")
                        .clicked()
                    {
                        self.export_terrain();
                    }
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::Terrain]) {
                    ui.separator();
                    if ui
                        .button("Export water for Unity (water.json)")
                        .note(
                            "Lakes and rivers with their looks, for the TerraForge package in Unity.",
                        )
                        .clicked()
                    {
                        self.export_water();
                    }
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::Model, Mode::SkyWeather, Mode::Sound]) {
                    ui.separator();
                    if ui
                        .button("Export sound for Unity (sound.json)")
                        .note("Placed sounds and weather sound, with their files, for the Sound page of the TerraForge package in Unity.")
                        .clicked()
                    {
                        self.export_sound_for_unity();
                    }
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::SkyWeather]) {
                    ui.separator();
                    if ui
                        .button("Export weather for Unity (weather.json)")
                        .note(
                            "Time of day, sky and weather, for the TerraForge package in Unity.",
                        )
                        .clicked()
                    {
                        self.export_weather();
                    }
                    if ui
                        .button("Load weather (weather.json)")
                        .note("For example weather changed in Unity. You can undo it.")
                        .clicked()
                        && let Some(path) = crate::file_dialog::FileDialog::new()
                            .add_filter("Weather", &["json"])
                            .pick_file()
                    {
                        self.load_weather(&path);
                    }
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::Animate]) {
                    ui.separator();
                    if ui
                        .button("Export look for Unity (look.json)")
                        .note(
                            "The scene look (outlines, hatching, paper, light bands), for the TerraForge package in Unity.",
                        )
                        .clicked()
                    {
                        self.export_look();
                    }
                    if ui
                        .button("Load look (look.json)")
                        .note("A look saved from TerraForge or Unity. You can undo it.")
                        .clicked()
                        && let Some(path) = crate::file_dialog::FileDialog::new()
                            .add_filter("Look", &["json"])
                            .pick_file()
                    {
                        self.load_look(&path);
                    }
                }
                if self.file_menu_shows(&[Mode::Scene, Mode::PaintScatter]) {
                    ui.separator();
                    if ui
                        .button("Export placed objects for Unity")
                        .note(
                            "Saves every placed object, its model and your pools to the exports/unity_objects folder.",
                        )
                        .clicked()
                    {
                        self.export_objects_for_unity();
                    }
                    if ui
                        .button("Export plants for Unity (plants.json)")
                        .note(
                            "Saves every plant's mesh, place, size and sway to exports/plants.json.",
                        )
                        .clicked()
                    {
                        self.export_plants();
                    }
                }
                if self.file_menu_shows(&[Mode::Terrain, Mode::Scene, Mode::PaintScatter]) {
                    ui.separator();
                    for engine in crate::engine_exports::Engine::ALL {
                        if ui
                            .button(engine.menu_label())
                            .note(engine.hover())
                            .clicked()
                        {
                            self.export_for_engine(engine);
                        }
                    }
                }
                if self.file_menu_shows(&[Mode::Characters, Mode::Animate]) {
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.chars.doc.character.is_some(),
                            egui::Button::new("Export character for Unity (.glb)"),
                        ).disabled_note("Bring in a character first, in Characters and Rigging mode.")
                        .note("Saves the model, skeleton and clips as a .glb file.")
                        .clicked()
                    {
                        self.export_character();
                    }
                }
                if self.file_menu_shows(&[Mode::Model]) {
                    ui.separator();
                    if ui
                        .button("Bring in a model...")
                        .note("A .glb, .gltf, .fbx or .obj file. A model with a skeleton becomes the character; others become models you can edit.")
                        .clicked()
                    {
                        self.bring_in_model_dialog(false);
                    }
                    if ui
                        .button("Bring in as a shape only...")
                        .note("Brings in only the shape, as a model you can edit, even if the file has a skeleton.")
                        .clicked()
                    {
                        self.bring_in_model_dialog(true);
                    }
                    if ui
                        .add_enabled(
                            !self.models.doc.list.models.is_empty(),
                            egui::Button::new("Export models for Unity (.fbx)"),
                        ).disabled_note("Make or bring in a model first, in Model mode.")
                        .note(
                            "Saves the picked models (or all) from Model mode, with modifiers applied.",
                        )
                        .clicked()
                    {
                        self.export_models(crate::modeling::ExportFormat::Fbx);
                    }
                }
                if self.file_menu_shows(&[Mode::Animate]) {
                    ui.separator();
                    if ui
                        .button("Export timeline for Unity")
                        .note("Saves timeline.json and the character, for the TerraForge Unity tools to build a Timeline.")
                        .clicked()
                    {
                        self.export_timeline();
                    }
                    if ui
                        .add_enabled(self.tl.job.is_none(), egui::Button::new("Render movie")).disabled_note("A movie is being rendered now.")
                        .note("Renders the shot with the settings under Render out in Animate mode.")
                        .clicked()
                    {
                        self.start_render();
                    }
                }
                if self.file_menu_shows(&[Mode::Effects]) {
                    ui.separator();
                    if ui
                        .button("Open effect...")
                        .note("A TerraForge effect file. Shown first; you can undo it.")
                        .clicked()
                    {
                        self.open_effect_dialog();
                    }
                    if ui
                        .button("Save effect...")
                        .note("The effect from Effects mode, as a .tfx.json file.")
                        .clicked()
                    {
                        self.save_effect_dialog();
                    }
                    if ui
                        .button("Export effect for Unity")
                        .note(
                            "Unity Particle Systems, with pictures and shapes, in the exports/unity_effects folder.",
                        )
                        .clicked()
                    {
                        self.export_effect_for_unity();
                    }
                }
                if self.file_menu_shows(&[Mode::GameUi]) {
                    ui.separator();
                    if ui
                        .button("Export game UI for Godot and Unity")
                        .note(
                            "Every screen from Menus and HUD as Godot Control scenes, a screens.json for the Unity companion's Canvas with TextMeshPro, and UI Toolkit files, in the exports/game_ui folder.",
                        )
                        .clicked()
                    {
                        self.export_game_ui();
                    }
                }
                if !self.settings.show_every_panel {
                    ui.label(RichText::new("Other modes list their own exports here.").weak())
                        .note(
                            "Switch to a mode to see its exports, or turn on Settings > Show every panel in every mode.",
                        );
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo   Ctrl+Z"))
                    .disabled_note("Nothing to undo yet.")
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo   Ctrl+Y"))
                    .disabled_note("Nothing to redo. Redo brings back a change you undid.")
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                self.undo_list_menu(ui);
                if self.mode == Mode::Logic
                    && self.logic.current().is_some_and(|b| b.script.is_none())
                {
                    ui.separator();
                    if ui
                        .button("Tidy up boxes")
                        .note("Puts the open behaviour's boxes in neat columns. You can undo this.")
                        .clicked()
                    {
                        self.tidy_logic();
                    }
                }
            });
            ui.menu_button("View", |ui| {
                let mut focus = self.help.focus.is_some();
                if ui
                    .checkbox(&mut focus, "Focus mode   F11")
                    .note("Hides every panel except the 3D view and the one you last clicked in. F11 shows them all again.")
                    .changed()
                {
                    self.toggle_focus();
                }
                ui.separator();
                if self.mode == Mode::Model && ui.button("Show picked models   F").clicked() {
                    self.frame_models();
                }
                if ui.button("Show whole terrain   F").clicked() {
                    self.frame_terrain();
                }
                ui.checkbox(&mut self.settings.show_grid, "Grid lines");
                ui.checkbox(&mut self.physics.show_shapes, "Physics shapes")
                    .note("Draws the collision shape of each solid thing as a thin outline. Trigger zones are dashed.");
                ui.checkbox(
                    &mut self.settings.show_hints,
                    "Control hints in the bottom bar",
                );
                ui.separator();
                if ui.button("Where you left off").clicked() {
                    self.left_off_open = true;
                }
            });
            ui.menu_button("Window", |ui| self.window_menu(ui));
            ui.menu_button("Layout", |ui| self.layout_menu(ui));
            ui.menu_button("Help", |ui| {
                if ui
                    .button("What do you want to make?")
                    .note("Pick something to make and follow short guides from start to end, at the foot of the left column.")
                    .clicked()
                {
                    self.open_guides(true);
                }
                if ui
                    .button("Guides")
                    .note("Every step-by-step guide, grouped by what you make, at the foot of the left column.")
                    .clicked()
                {
                    self.open_guides(false);
                }
                ui.separator();
                ui.menu_button("What the section colours mean", crate::ui_kit::legend);
                if ui
                    .button("Glossary   F1")
                    .note("Key words in plain language, at the foot of the left column.")
                    .clicked()
                {
                    self.open_glossary(Vec::new());
                }
                if ui
                    .button("Keyboard shortcuts   Ctrl+/")
                    .note("Every key for this mode, at the foot of the left column. Stays open until you close it.")
                    .clicked()
                {
                    self.open_keys();
                }
                if ui
                    .button("Performance   Ctrl+Shift+P")
                    .note("Whether this view would fit a phone, a Steam Deck or a PC, what to change when it doesn't, and where this computer spends each frame. At the foot of the left column.")
                    .clicked()
                {
                    self.open_performance();
                }
                ui.separator();
                if ui
                    .button("What's new")
                    .note("What changed in this version of TerraForge and the ones before, at the foot of the left column. Works with no internet.")
                    .clicked()
                {
                    self.open_whats_new();
                }
                if ui
                    .button("Check for updates")
                    .note("Looks for a newer TerraForge and shows it in Settings > Updates.")
                    .clicked()
                {
                    self.settings_open = true;
                    self.updater.check(ui.ctx(), false);
                }
            });
        }
    }

    /// Window menu: show or hide regions, and open the panels that have
    /// no region of their own.
    fn window_menu(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let sizes = &mut self.layout_state.sizes;
        let mut shelf = !sizes.hide_tool_shelf;
        let mut left = !sizes.hide_left;
        let mut timeline = !sizes.hide_timeline;
        changed |= ui
            .checkbox(&mut shelf, "Tool shelf")
            .note("The tools at the left edge. Number keys still pick tools when it is hidden.")
            .changed();
        changed |= ui
            .checkbox(&mut left, "Lists and Library")
            .note("The left column: the Scene list, the Library and Logic's lists. The Guide still shows there when one is open.")
            .changed();
        changed |= ui
            .checkbox(&mut timeline, "Timeline")
            .note("The Timeline at the bottom, in Animate mode.")
            .changed();
        if changed {
            sizes.hide_tool_shelf = !shelf;
            sizes.hide_left = !left;
            sizes.hide_timeline = !timeline;
        }
        ui.separator();
        if ui
            .button("History")
            .note("Every change you can undo, as a tab beside the Inspector.")
            .clicked()
        {
            self.open_right_tab(RightTab::History);
            ui.close();
        }
        if ui
            .button("Phones")
            .note("Join phones with Drop Motion and watch their tilt and touch, as a tab beside the Inspector. For Logic's Phones boxes.")
            .clicked()
        {
            self.open_right_tab(RightTab::Phones);
            ui.close();
        }
        if ui
            .button("Guides")
            .note("Every step-by-step guide, at the foot of the left column.")
            .clicked()
        {
            self.open_guides(false);
            ui.close();
        }
        if ui.button("Glossary   F1").clicked() {
            self.open_glossary(Vec::new());
            ui.close();
        }
        if ui.button("Keyboard shortcuts   Ctrl+/").clicked() {
            self.open_keys();
            ui.close();
        }
        if ui.button("Performance   Ctrl+Shift+P").clicked() {
            self.open_performance();
            ui.close();
        }
    }

    /// Layout menu: ready-made arrangements, your own, and Reset.
    fn layout_menu(&mut self, ui: &mut egui::Ui) {
        let mut pick: Option<(String, LayoutSizes)> = None;
        for (name, note, sizes) in LayoutSizes::presets() {
            if ui
                .add(egui::Button::selectable(
                    self.layout_state.sizes == sizes,
                    name,
                ))
                .note(note)
                .clicked()
            {
                pick = Some((name.to_owned(), sizes));
            }
        }
        if let Some(saved) = self.layout_state.saved
            && ui
                .add(egui::Button::selectable(
                    self.layout_state.sizes == saved,
                    "My layout",
                ))
                .note("The arrangement you saved with Save my layout.")
                .clicked()
        {
            pick = Some(("My layout".to_owned(), saved));
        }
        ui.separator();
        if ui
            .button("Save my layout")
            .note("Keeps the column widths and the regions you hid now, as My layout in this menu.")
            .clicked()
        {
            let mut mine = self.layout_state.drawn;
            let s = self.layout_state.sizes;
            mine.hide_tool_shelf = s.hide_tool_shelf;
            mine.hide_left = s.hide_left;
            mine.hide_timeline = s.hide_timeline;
            if mine.left <= 0.0 {
                mine.left = s.left;
            }
            if mine.right <= 0.0 {
                mine.right = s.right;
            }
            if mine.timeline <= 0.0 {
                mine.timeline = s.timeline;
            }
            self.layout_state.saved = Some(mine);
            self.layout_state.sizes = mine;
            self.message = "Saved your layout. Layout > My layout brings it back.".into();
            ui.close();
        }
        if ui
            .button("Reset layout")
            .note("Puts every panel back to its starting size and shows every region again.")
            .clicked()
        {
            pick = Some(("Default".to_owned(), LayoutSizes::default()));
        }
        if let Some((name, sizes)) = pick {
            self.layout_state.sizes = sizes;
            self.layout_state.generation = self.layout_state.generation.wrapping_add(1);
            self.layout_state.timeline_small = sizes.timeline < 120.0;
            self.message = format!("Layout: {name}.");
            ui.close();
        }
    }

    // ---- Tool shelf -------------------------------------------------------

    fn tool_shelf(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        if self.mode == Mode::Materials {
            if self.textures.open {
                self.texture_shelf(ui);
            } else {
                self.material_shelf(ui);
            }
            return;
        }
        ui.label(RichText::new("Tools").strong());
        for &tool in self.mode.tools() {
            let button = egui::Button::selectable(
                self.tool == tool,
                (crate::ui_kit::Glyph::of_tool(tool).atom(18.0), tool.label()),
            )
            .wrap_mode(egui::TextWrapMode::Wrap)
            .min_size(egui::vec2(ui.available_width(), 38.0));
            // Sculpt ground in Model mode shares its key with Select (decision Q3).
            let key = if self.mode.tool_for_key(tool.key()) == Some(tool) {
                format!("Key: {}", tool.key())
            } else {
                "No number key in this mode.".to_string()
            };
            if ui
                .add(button)
                .note(format!("{} {key}", tool.help()))
                .spot(Spot::Tool(tool))
                .clicked()
            {
                self.tool = tool;
            }
        }
    }

    // ---- Left column: Scene list and Library -------------------------------

    fn left_column(&mut self, ui: &mut egui::Ui) {
        let g = self.layout_state.generation;
        let shown = self.visible_regions().panels;
        let editing = !self.playing();
        if shown.guide {
            if !shown.left_column() {
                // Only the help: it has the whole column.
                let r = egui::CentralPanel::default_margins().show(ui, |ui| self.help_slot(ui));
                self.help.drawn(Some(Region::HelpSlot), r.response.rect);
                return;
            }
            let running = self.help_slot_running();
            let guide = egui::Panel::bottom(format!("guide_{g}_{running}"));
            let guide = if running {
                guide
                    .resizable(true)
                    .default_size(GUIDE_RUNNING)
                    .size_range(120.0..=760.0)
            } else {
                guide.exact_size(GUIDE_IDLE)
            };
            let r = guide.show(ui, |ui| self.help_slot(ui));
            self.help.drawn(Some(Region::HelpSlot), r.response.rect);
        }
        if !shown.library {
            // The Scene list has the rest of the column.
            egui::CentralPanel::default_margins().show(ui, |ui| {
                ui.add_enabled_ui(editing, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.scene_list(ui));
                });
            });
            return;
        }
        if shown.scene_list {
            egui::Panel::top(format!("scene_list_{g}"))
                .resizable(true)
                .default_size(220.0)
                .size_range(120.0..=600.0)
                .show(ui, |ui| {
                    ui.add_enabled_ui(editing, |ui| self.scene_list(ui))
                });
        }
        egui::CentralPanel::default_margins().show(ui, |ui| {
            ui.add_enabled_ui(editing, |ui| {
                if self.mode == Mode::Materials && self.textures.open {
                    self.texture_library(ui);
                } else if self.mode == Mode::Materials {
                    self.material_library(ui);
                } else if self.mode == Mode::Sound {
                    self.sound_library_panel(ui);
                } else if self.mode == Mode::Logic {
                    self.logic_library(ui);
                } else if self.mode == Mode::GameUi {
                    self.game_ui_library(ui);
                } else {
                    self.library_drawer(ui);
                }
            });
        });
    }

    /// Whether the help slot has steps or a list open, so it needs room.
    fn help_slot_running(&self) -> bool {
        self.mode == Mode::Characters
            || self.help.glossary_open
            || self.help.keys_open
            || self.help.whats_new_open
            || self.help.performance_open
    }

    /// The Scene list, or the model list in Model mode.
    fn scene_list(&mut self, ui: &mut egui::Ui) {
        if self.mode == Mode::Model {
            egui::ScrollArea::vertical().show(ui, |ui| self.model_list(ui));
            return;
        }
        ui.label(RichText::new("Scene list").strong());
        // In Scene mode the list holds everything in the scene, as Unity's
        // Hierarchy and Unreal's Outliner do, with a search box.
        let everything = self.mode == Mode::Scene;
        if everything {
            self.hierarchy_filters(ui);
        }
        let ctx = ui.ctx().clone();
        let shows = |name: &str| {
            !everything || crate::hierarchy::row_passes(&ctx, name, crate::hierarchy::Show::World)
        };
        let thing_picked =
            everything && (self.active_thing().is_some() || self.picked_group().is_some());
        for item in SceneItem::ALL {
            if !shows(item.label()) {
                continue;
            }
            let row =
                egui::Button::selectable(self.selected == item && !thing_picked, item.label())
                    .min_size(egui::vec2(ui.available_width(), 28.0));
            if ui.add(row).note(item.help()).clicked() {
                self.selected = item;
                if thing_picked {
                    self.pick_thing(None, false, false);
                }
            }
        }
        let water: Vec<_> = self
            .water
            .doc
            .bodies
            .iter()
            .map(|b| (b.id, b.name.clone()))
            .collect();
        for (id, name) in water {
            if !shows(&name) {
                continue;
            }
            let item = SceneItem::Water(id);
            let row = egui::Button::selectable(self.selected == item && !thing_picked, name)
                .min_size(egui::vec2(ui.available_width(), 28.0));
            if ui.add(row).note(item.help()).clicked() {
                self.selected = item;
                if thing_picked {
                    self.pick_thing(None, false, false);
                }
            }
        }
        if everything {
            ui.add_space(6.0);
            self.model_list(ui);
        }
    }

    // ---- Tool options strip -------------------------------------------------

    fn tool_options(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().slider_width = 100.0;
        ui.horizontal_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            let text = ui.visuals().strong_text_color();
            crate::ui_kit::Glyph::of_tool(self.tool).paint(ui.painter(), rect, text);
            ui.label(RichText::new(self.tool.label()).strong());
            ui.separator();
            match self.tool {
                Tool::PaintTexture if self.mode == Mode::Model => self.paint_tool_options(ui),
                Tool::Sculpt if self.mode == Mode::Model => {
                    ui.label(self.brush.mode.help());
                }
                _ if self.mode == Mode::Model => self.model_tool_options(ui),
                Tool::Look => {
                    ui.label("Only moves the camera. Nothing in the scene changes.");
                }
                Tool::Sculpt => {
                    ui.label(self.brush.mode.help());
                }
                Tool::Paint => {
                    let layer = &self.paint.layers()[self.paint_brush.layer].name;
                    ui.label(format!(
                        "Paints {layer} under the circle. Hold Shift to remove it."
                    ));
                }
                Tool::Markers | Tool::AddJoints | Tool::Pose => self.character_tool_options(ui),
                Tool::Scatter => {
                    ui.label("Places Library objects under the circle. Hold Shift to erase.");
                }
                Tool::Erase => {
                    ui.label("Removes placed objects under the circle. Hold Shift to place.");
                }
                Tool::Plants => {
                    ui.label(format!(
                        "Paints {} under the circle. Hold Shift to remove plants.",
                        self.plant_brush.mix_name()
                    ));
                }
                Tool::Biomes => {
                    ui.label(self.biomes_strip_text());
                }
                Tool::Select if self.mode == Mode::Animate => {
                    ui.label("Click the character or a placed object, or drag a box. Shift adds, Ctrl takes away.");
                }
                Tool::Select => {
                    ui.label("Drag a box over the view. Shift adds, Ctrl takes away.");
                }
                Tool::Prepare => {
                    ui.label("Click a model in the Library to prepare it. Ctrl+click picks more to send to Unity.");
                }
                Tool::Lake | Tool::River | Tool::Ripple => self.water_tool_options(ui),
                Tool::TerrainGraph => self.terrain_graph_tool_options(ui),
                Tool::Move | Tool::Turn | Tool::Resize | Tool::Transform | Tool::Knife => {
                    self.model_tool_options(ui)
                }
                Tool::PaintTexture => self.paint_tool_options(ui),
                Tool::RenderImages => {
                    ui.label("Pick what to make in the Inspector. Preview it there, then save.");
                }
            }
            ui.separator();
            ui.label(RichText::new("Settings are in the Inspector.").weak());
        });
    }

    // ---- Right column: Guide and Inspector ----------------------------------

    fn right_column(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // Tabs only when History or Phones is open beside the Inspector.
        let playing = self.playing();
        let ls = &self.layout_state;
        let mut tab = ls.right_tab;
        if (tab == RightTab::History && !ls.history_tab)
            || (tab == RightTab::Phones && !ls.phones_tab)
        {
            tab = RightTab::Inspector;
        }
        if ls.history_tab || ls.phones_tab {
            let tabs = [
                (RightTab::Inspector, "Inspector", true),
                (RightTab::History, "History", ls.history_tab),
                (RightTab::Phones, "Phones", ls.phones_tab),
            ];
            let mut pick = tab;
            let mut close = None;
            ui.horizontal_wrapped(|ui| {
                // Tabs change only while editing, so playing can't open
                // the Inspector or History to change the scene.
                if playing {
                    ui.disable();
                }
                for (t, word, open) in tabs {
                    if !open {
                        continue;
                    }
                    let glyph = match t {
                        RightTab::Inspector => crate::ui_kit::Glyph::Inspector,
                        RightTab::History => crate::ui_kit::Glyph::History,
                        RightTab::Phones => crate::ui_kit::Glyph::Phone,
                    };
                    if ui
                        .add(egui::Button::selectable(tab == t, (glyph.atom(15.0), word)))
                        .note(match t {
                            RightTab::Inspector => "Inspector\nThe settings of what you picked.",
                            RightTab::History => "History\nEvery change you can undo, newest first.",
                            RightTab::Phones => "Phones\nJoin phones with Drop Motion and watch their tilt and touch.",
                        })
                        .clicked()
                    {
                        pick = t;
                    }
                    if t != RightTab::Inspector
                        && ui
                            .small_button("x")
                            .note(format!("Close {word}\nWindow > {word} opens it again."))
                            .clicked()
                    {
                        close = Some(t);
                    }
                }
            });
            ui.separator();
            let ls = &mut self.layout_state;
            ls.right_tab = pick;
            match close {
                Some(RightTab::History) => ls.history_tab = false,
                Some(RightTab::Phones) => ls.phones_tab = false,
                _ => {}
            }
            if close == Some(pick) {
                ls.right_tab = RightTab::Inspector;
            }
            tab = ls.right_tab;
        }
        let r = egui::CentralPanel::default_margins().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("right_column", tab))
                .auto_shrink(false)
                .show(ui, |ui| match tab {
                    RightTab::Phones => self.phones_section(ui),
                    RightTab::History => {
                        ui.add_enabled_ui(!playing, |ui| self.history_list(ui));
                    }
                    RightTab::Inspector => {
                        ui.add_enabled_ui(!playing, |ui| self.inspector(ui, frame));
                    }
                });
        });
        self.help.drawn(Some(Region::Inspector), r.response.rect);
    }

    /// The Help slot: Guide (or Rigging steps), Glossary, Keyboard
    /// shortcuts and What's new, with tabs when more than one is open.
    fn help_slot(&mut self, ui: &mut egui::Ui) {
        let tab = self.help_tabs(ui);
        egui::ScrollArea::vertical()
            .id_salt(("help_slot", tab))
            .auto_shrink(false)
            .show(ui, |ui| match tab {
                HelpTab::Guide if self.mode == Mode::Characters => self.character_guide(ui),
                HelpTab::Guide => self.guide_tab(ui),
                HelpTab::Glossary => self.glossary_panel(ui),
                HelpTab::Keys => self.keys_panel(ui),
                HelpTab::WhatsNew => self.whats_new_panel(ui),
                HelpTab::Performance => self.performance_panel(ui),
                HelpTab::Build => self.build_panel(ui),
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        ui.label(RichText::new("Inspector").strong());
        if let Some(note) = self.mode.not_built_yet() {
            ui.label(RichText::new(note).weak());
            ui.separator();
        }
        match self.mode {
            Mode::Scene if self.tool == Tool::Select => self.selection_panel(ui),
            Mode::Scene if self.tool == Tool::Prepare => self.library_inspector(ui),
            Mode::Scene if self.tool == Tool::RenderImages => self.render_art_panel(ui, frame),
            Mode::Scene if self.active_thing().is_some() || self.picked_group().is_some() => {
                self.thing_inspector(ui);
            }
            Mode::Scene => match self.selected {
                SceneItem::Terrain => self.terrain_inspector(ui),
                SceneItem::SkyAndWeather => self.weather_section(ui),
                SceneItem::Look => self.look_section(ui),
                SceneItem::Water(id) => self.water_inspector(ui, id),
            },
            Mode::Terrain if matches!(self.tool, Tool::Lake | Tool::River | Tool::Ripple) => {
                self.water_panel(ui);
            }
            Mode::Terrain if self.tool == Tool::TerrainGraph => self.terrain_graph_inspector(ui),
            Mode::Terrain => {
                if self.tool == Tool::Sculpt {
                    self.sculpt_panel(ui);
                    ui.add_space(8.0);
                }
                self.terrain_inspector(ui);
            }
            Mode::PaintScatter => match self.tool {
                Tool::Scatter | Tool::Erase => self.scatter_options(ui),
                Tool::Plants => self.plants_section(ui),
                Tool::Biomes => self.biomes_panel(ui),
                _ => self.paint_panel(ui),
            },
            Mode::Materials if self.textures.open => self.texture_inspector(ui, frame),
            Mode::Materials => self.material_inspector(ui, frame),
            Mode::Model => self.model_inspector(ui),
            Mode::SkyWeather => self.weather_section(ui),
            Mode::Characters => self.character_inspector(ui),
            Mode::Effects => self.effects_inspector(ui),
            Mode::Sound => self.maker_inspector(ui),
            Mode::Animate => self.timeline_inspector(ui),
            Mode::Logic => self.logic_inspector(ui),
            Mode::GameUi => self.game_ui_inspector(ui),
        }
    }

    /// The History tab: every change, newest first. Clicking one goes back
    /// to just after it, as Unity's Undo History window does; clicking an
    /// undone one does it again.
    fn history_list(&mut self, ui: &mut egui::Ui) {
        let upcoming: Vec<String> = self.history.upcoming().map(String::from).collect();
        let recent: Vec<String> = self.history.recent().map(String::from).collect();
        if recent.is_empty() && upcoming.is_empty() {
            ui.label(RichText::new("No changes yet.").weak());
            return;
        }
        crate::ui_kit::list_header(
            ui,
            crate::ui_kit::Kind::Play,
            "Changes",
            Some(recent.len() + upcoming.len()),
            |_| {},
        );
        crate::ui_kit::does(
            ui,
            "Click a change to go back to just after it. Undone changes are grey: click one to do it again.",
        );
        let mut redo = 0;
        let mut undo = 0;
        let wide = egui::vec2(ui.available_width(), 28.0);
        for (i, label) in upcoming.iter().enumerate().rev() {
            if ui
                .add(
                    egui::Button::new(RichText::new(format!("{label} (undone)")).weak())
                        .frame(false)
                        .min_size(wide),
                )
                .note("Does the changes up to this one again.")
                .clicked()
            {
                redo = upcoming.len() - i;
            }
        }
        for (i, label) in recent.iter().enumerate() {
            // An AI agent's changes (the MCP connector) carry a purple AI mark.
            let (ai, label) = match label.strip_prefix("AI: ") {
                Some(rest) => (true, format!(" {rest}")),
                None => (false, label.clone()),
            };
            let text = if i == 0 {
                RichText::new(format!("{label} (last change)")).strong()
            } else {
                RichText::new(label)
            };
            let atoms = if ai {
                (crate::ui_kit::tag(crate::mcp::live::AI_COLOUR, "AI"), text).into_atoms()
            } else {
                text.into_atoms()
            };
            // The newest change is picked, like the open tab; the rest are boxes.
            if ui
                .add(egui::Button::selectable(i == 0, atoms).min_size(wide))
                .note("Undoes every change after this one.")
                .clicked()
            {
                undo = i;
            }
        }
        for _ in 0..undo {
            self.undo();
        }
        for _ in 0..redo {
            self.redo();
        }
    }

    /// Edit > Undo history: the last changes, to undo several at once.
    fn undo_list_menu(&mut self, ui: &mut egui::Ui) {
        let recent: Vec<String> = self.history.recent().take(10).map(String::from).collect();
        let mut undo = None;
        let mut open_all = false;
        ui.menu_button("Undo history", |ui| {
            if recent.is_empty() {
                ui.label(RichText::new("No changes yet.").weak());
            }
            for (i, label) in recent.iter().enumerate() {
                if ui
                    .button(label)
                    .note(format!(
                        "Undoes {} change{}, back to before this one.",
                        i + 1,
                        if i == 0 { "" } else { "s" }
                    ))
                    .clicked()
                {
                    undo = Some(i + 1);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Show the whole history").clicked() {
                open_all = true;
                ui.close();
            }
        })
        .response
        .note("Undo history\nThe last changes, to undo several at once. Window > History shows them all.");
        if let Some(n) = undo {
            for _ in 0..n {
                self.undo();
            }
        }
        if open_all {
            self.open_right_tab(RightTab::History);
        }
    }

    /// Open History or Phones as a tab beside the Inspector, and show it.
    /// The Phones tab is the one showing beside the Inspector.
    fn phones_shown(&self) -> bool {
        let ls = &self.layout_state;
        ls.phones_tab && ls.right_tab == RightTab::Phones
    }

    pub fn open_right_tab(&mut self, tab: RightTab) {
        let ls = &mut self.layout_state;
        match tab {
            RightTab::History => ls.history_tab = true,
            RightTab::Phones => ls.phones_tab = true,
            RightTab::Inspector => {}
        }
        ls.right_tab = tab;
    }

    // ---- Timeline -----------------------------------------------------------

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let mut small = self.layout_state.timeline_small;
        self.timeline_panel(ui, &mut small);
        self.layout_state.timeline_small = small;
    }

    // ---- Status bar -----------------------------------------------------------

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
            let text = ui.visuals().strong_text_color();
            crate::ui_kit::Glyph::of_tool(self.tool).paint(ui.painter(), rect, text);
            ui.label(RichText::new(self.status_tool_name()).strong());
            if let Some(focus) = self.help.focus_status() {
                ui.separator();
                let accent = ui.visuals().selection.bg_fill;
                ui.label(RichText::new(focus).strong().color(accent));
            }
            if self.settings.show_hints {
                ui.separator();
                ui.label(self.status_hint());
            }
            ui.separator();
            // While a scatter tool hovers the ground, say what a click will do.
            let preview = matches!(self.tool, Tool::Scatter | Tool::Erase)
                .then(|| self.scatter.status_line())
                .flatten();
            if self.tool == Tool::Select && !self.selection.is_empty() {
                ui.label(format!("Selected: {}", self.selection.describe()));
                ui.separator();
            }
            ui.label(preview.as_deref().unwrap_or(&self.message));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = format!("Notices: {}", self.notices.len());
                let tone = if self.notices.is_empty() {
                    crate::ui_kit::Tone::Off
                } else {
                    crate::ui_kit::Tone::Busy
                };
                let dot = crate::ui_kit::dot(tone, ui.visuals().dark_mode);
                if ui
                    .add(egui::Button::new((dot, label)))
                    .note("Messages that did not need to interrupt you.")
                    .clicked()
                {
                    self.notices_open = !self.notices_open;
                }
                self.performance_light(ui);
            });
        });
    }

    // ---- Windows that open only when asked ------------------------------------

    fn notices_window(&mut self, ctx: &egui::Context) {
        let mut open = self.notices_open;
        fixed_window("Notices", ctx, &mut open, |ui| {
            if self.notices.is_empty() {
                ui.label(RichText::new("No notices.").weak());
            }
            for n in self.notices.iter().rev() {
                ui.label(n);
            }
            if !self.notices.is_empty() && ui.button("Clear notices").clicked() {
                self.notices.clear();
            }
        });
        self.notices_open = open;
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        let mut fly_speed = self.camera.speed;
        fixed_window("Settings", ctx, &mut open, |ui| {
            settings_contents(ui, &mut self.settings, &mut fly_speed);
            ui.separator();
            theme_file_section(ui, &mut self.theme_watch, &mut self.message);
            ui.separator();
            crate::ui_kit::heading(ui, crate::ui_kit::Kind::World, "Sound");
            self.sound_settings(ui);
            ui.separator();
            if crate::updater::settings_section(
                ui,
                &mut self.updater,
                &mut self.settings.check_updates_on_start,
            ) {
                self.open_whats_new();
            }
        });
        self.camera.speed = fly_speed;
        self.settings_open = open;
    }

    /// The card shown on start, and from View > Where you left off.
    fn left_off_card(&mut self, ctx: &egui::Context) {
        if !self.left_off_open {
            return;
        }
        // Closes by itself the moment the user starts doing something else,
        // so it never stands in the way.
        let card_rect = ctx.memory(|m| m.area_rect(egui::Id::unique("left_off_card")));
        let clicked_elsewhere = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| card_rect.is_none_or(|r| !r.contains(p)))
        });
        if clicked_elsewhere {
            self.left_off_open = false;
            return;
        }

        let lines = self.left_off_saved.lines();
        let mut continue_pressed = false;
        let mut close = false;
        egui::Area::new(egui::Id::unique("left_off_card"))
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(RichText::new("Where you left off").heading());
                        for line in &lines {
                            ui.label(line);
                        }
                        ui.add_space(4.0);
                        ui.label("Your note for next time");
                        ui.text_edit_singleline(&mut self.left_off_saved.note);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let hover = if self.left_off_saved.scene_to_open().is_some() {
                                "Opens the scene and goes back to the same mode and guide step."
                            } else {
                                "Goes back to the same mode and guide step."
                            };
                            continue_pressed = ui.button("Continue").note(hover).clicked();
                            close = ui.button("Close").clicked();
                        });
                    });
            });
        if continue_pressed {
            if let Some(path) = self.left_off_saved.scene_to_open().map(|p| p.to_path_buf()) {
                let unsaved = self.left_off_saved.unsaved.as_deref() == Some(path.as_path());
                self.open_scene(&path);
                if unsaved {
                    // Ctrl+S saves over the scene, not the autosave.
                    self.project.path = self.left_off_saved.scene.clone();
                }
            }
            self.set_mode(self.left_off_saved.mode);
            if let Some(g) = &self.left_off_saved.guide
                && g.def().is_some()
            {
                self.guide = Some(g.clone());
            }
            if !self.message.starts_with("Opened") {
                self.message = "Picked up where you left off.".into();
            }
        }
        if continue_pressed || close {
            self.left_off_open = false;
        }
    }
}

/// A window that always opens in the middle of the screen and cannot be
/// dragged, so it is never lost behind a panel.
fn fixed_window(
    title: &str,
    ctx: &egui::Context,
    open: &mut bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Window::new(title)
        .open(open)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, add);
}

/// Settings > Theme file: make the file that changes the look without
/// rebuilding, and say where it is and whether it has a mistake.
fn theme_file_section(
    ui: &mut egui::Ui,
    watch: &mut crate::theme::ThemeWatch,
    message: &mut String,
) {
    crate::ui_kit::heading(ui, crate::ui_kit::Kind::Files, "Theme file");
    if watch.exists() {
        ui.label("Your theme file changes the colours and sizes of every theme. Change it in any text editor and save: TerraForge shows the change within a second.");
        ui.label(RichText::new(watch.path.display().to_string()).weak().monospace());
        if let Some(problem) = &watch.problem {
            ui.colored_label(ui.visuals().warn_fg_color, problem);
        }
    } else if ui
        .button("Make a theme file")
        .note("Writes theme.json in TerraForge's folder with every colour and size of the three themes, ready to change in any text editor. Delete it to go back to the built-in look.")
        .clicked()
    {
        *message = match watch.make() {
            Ok(()) => format!("Made the theme file: {}", watch.path.display()),
            Err(e) => e,
        };
    }
}

fn settings_contents(ui: &mut egui::Ui, s: &mut Settings, fly_speed: &mut f32) {
    crate::ui_kit::heading(ui, crate::ui_kit::Kind::Look, "Comfort");
    ui.label("Text and button size");
    ui.add(egui::Slider::new(&mut s.ui_scale, 0.8..=2.0));
    ui.horizontal_wrapped(|ui| {
        for t in Theme::ALL {
            ui.selectable_value(&mut s.theme, t, t.label());
        }
    });
    ui.checkbox(&mut s.reduce_motion, "Reduce motion")
        .note("Turns off menu and panel animations, and holds rain, snow and clouds still.");
    ui.horizontal(|ui| {
        ui.label("Rain and snow in the view");
        for v in WeatherView::ALL {
            ui.selectable_value(&mut s.weather_view, v, v.label())
                .note(v.help());
        }
    });
    let note = if s.reduce_motion && s.weather_view == WeatherView::Moving {
        "Held still because Reduce motion is on."
    } else {
        s.weather_view.help()
    };
    ui.label(RichText::new(note).weak());
    ui.horizontal(|ui| {
        ui.label("Detail level");
        ui.selectable_value(&mut s.detail, Detail::Simple, "Simple");
        ui.selectable_value(&mut s.detail, Detail::Full, "Full");
    });
    ui.label(
        RichText::new(match s.detail {
            Detail::Simple => "Shows only the options most tasks need.",
            Detail::Full => "Shows every option.",
        })
        .weak(),
    );
    ui.horizontal(|ui| {
        ui.label("Hover notes");
        for h in HoverSpeed::ALL {
            ui.selectable_value(&mut s.hover_speed, h, h.label());
        }
    })
    .response
    .note("How long to rest the mouse on a control before its note appears.");
    ui.horizontal(|ui| {
        ui.label("Guides");
        for p in GuidePacing::ALL {
            ui.selectable_value(&mut s.guide_pacing, p, p.label());
        }
    });
    ui.checkbox(&mut s.outline_next, "Outline the next thing to press")
        .note("While a guide runs, a steady outline sits on the control its step needs, with a word tag.");
    ui.checkbox(
        &mut s.show_left_off,
        "Show \"Where you left off\" when TerraForge opens",
    );
    ui.checkbox(&mut s.show_every_panel, "Show every panel in every mode")
        .note(
            "Off: each mode shows only the panels it needs. On: every panel stays on screen in every mode.",
        );
    ui.checkbox(&mut s.show_hints, "Control hints in the bottom bar");
    ui.label("Autosave every (minutes)").note(
        "While a scene has changes not saved, TerraForge keeps a copy in the autosave folder this often. 0 turns it off. Ctrl+S always saves the scene itself.",
    );
    ui.add(egui::Slider::new(&mut s.autosave_minutes, 0..=30).suffix(" min"));
    ui.checkbox(&mut s.ai_agents, "Let AI agents work in this window").note(
        "An AI app started with terraforge --mcp works in the scene you have open, and you watch it. Its changes are in History, marked AI, and Ctrl+Z undoes them. Only programs on this computer can join. docs/MCP.md says how to set one up.",
    );
    ui.checkbox(&mut s.show_grid, "Grid lines on the ground");

    ui.separator();
    crate::ui_kit::heading(ui, crate::ui_kit::Kind::Motion, "Mouse");
    ui.label("Look speed");
    ui.add(egui::Slider::new(&mut s.look_speed, 0.2..=3.0));
    ui.checkbox(&mut s.invert_y, "Invert up and down");
    ui.label("Fly speed (m/s)")
        .note("The mouse wheel also changes this while you hold the right mouse button.");
    ui.add(egui::Slider::new(fly_speed, 2.0..=500.0).logarithmic(true));

    ui.separator();
    if ui
        .button("Reset settings")
        .note("Puts every setting in this window back to how it started.")
        .clicked()
    {
        *s = Settings::default();
    }
    ui.label(RichText::new("Settings are saved when you close TerraForge.").weak());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keys_keep_their_tools() {
        let model = [
            ("2", Tool::Select),
            ("3", Tool::Move),
            ("4", Tool::Turn),
            ("5", Tool::Resize),
            ("6", Tool::Knife),
            ("7", Tool::PaintTexture),
        ];
        for (key, tool) in model {
            assert_eq!(Mode::Model.tool_for_key(key), Some(tool), "key {key}");
        }
        assert_eq!(Mode::Model.tools().last(), Some(&Tool::Sculpt));
        assert_eq!(Mode::Terrain.tool_for_key("2"), Some(Tool::Sculpt));
        assert_eq!(Mode::PaintScatter.tool_for_key("7"), Some(Tool::Biomes));
    }
}
