use crate::history::{History, Snapshot};
use crate::plants_ui::{self, PlantBrush};
use crate::settings::{Detail, Settings, Theme, WeatherView};
use crate::theme;
use eframe::egui::{self, RichText};
use tf_core::FlyCamera;
use tf_core::glam::Vec3;
use tf_foliage::{FoliageCache, FoliageMap, Preview, StrokeRecord};
use tf_render::ViewportRenderer;
use tf_terrain::{Brush, BrushMode, Falloff, Heightmap, TerrainMesh};
use tf_weather::WeatherSettings;

/// Point counts offered for new terrains. Unity needs 2^n + 1.
pub const TERRAIN_SIZES: [usize; 4] = [129, 257, 513, 1025];
const HILL_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Look,
    Sculpt,
    Plants,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightTab {
    Scene,
    SkyAndWeather,
    Settings,
}

/// A sculpt stroke in progress: from mouse press to release.
pub struct Stroke {
    pub before: Heightmap,
    pub flatten_to: f32,
    pub label: &'static str,
    pub changed: bool,
}

/// A plant stroke in progress: from mouse press to release.
pub struct PlantStroke {
    pub record: StrokeRecord,
    pub remove: bool,
    pub mix_name: &'static str,
}

pub struct EditorApp {
    pub settings: Settings,
    applied_settings: Option<Settings>,
    pub camera: FlyCamera,
    pub terrain: Heightmap,
    pub mesh: TerrainMesh,
    /// Whole mesh must be re-sent to the GPU (new size, undo, new terrain).
    pub mesh_rebuild: bool,
    /// Heights changed while sculpting; only vertex data needs re-sending.
    pub vertices_dirty: bool,
    pub history: History,
    pub tool: Tool,
    pub brush: Brush,
    pub stroke: Option<Stroke>,
    /// Sky, time of day, fog, rain, snow and wind.
    pub weather: WeatherSettings,
    /// Weather as last recorded in the history, to spot new changes.
    weather_committed: WeatherSettings,
    /// Seconds of weather animation. Stops while weather is held still.
    pub weather_clock: f32,
    right_tab: RightTab,
    new_size: usize,
    /// Last thing that happened, shown in the bottom bar until replaced.
    pub message: String,
    pub renderer: Option<ViewportRenderer>,
    pub texture: Option<egui::TextureId>,
    /// Where the brush would land, if the mouse is over the terrain.
    pub hover_hit: Option<Vec3>,
    /// How thickly each plant kind grows where. Saved with the project (later).
    pub foliage: FoliageMap,
    /// Plants worked out from `foliage`, rebuilt tile by tile.
    pub foliage_cache: FoliageCache,
    pub plant_brush: PlantBrush,
    pub plant_stroke: Option<PlantStroke>,
    /// What the plant brush would do under the mouse, while not painting.
    pub plant_preview: Option<Preview>,
    /// The plant preview must be sent to the GPU again.
    pub plant_preview_dirty: bool,
    /// The preview shows plants that would be removed (Shift held).
    pub plant_preview_removes: bool,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let terrain = hilly_terrain(257);
        let mut camera = FlyCamera::default();
        frame_camera(&mut camera, &terrain);
        Self {
            settings,
            applied_settings: None,
            camera,
            mesh: tf_terrain::build_mesh(&terrain),
            terrain,
            mesh_rebuild: true,
            vertices_dirty: false,
            history: History::default(),
            tool: Tool::Sculpt,
            brush: Brush::default(),
            stroke: None,
            weather: WeatherSettings::default(),
            weather_committed: WeatherSettings::default(),
            weather_clock: 0.0,
            right_tab: RightTab::Scene,
            new_size: 257,
            message: "Ready. Hold the right mouse button and use W A S D to fly around.".into(),
            renderer: None,
            texture: None,
            hover_hit: None,
            foliage: FoliageMap::default(),
            foliage_cache: FoliageCache::default(),
            plant_brush: PlantBrush::default(),
            plant_stroke: None,
            plant_preview: None,
            plant_preview_dirty: false,
            plant_preview_removes: false,
        }
    }

    /// Replace the whole terrain as one undoable step.
    fn replace_terrain(&mut self, label: &str, new: Heightmap) {
        let before = std::mem::replace(&mut self.terrain, new);
        self.history.push(label, Snapshot::Terrain(before));
        self.terrain_changed_shape();
        frame_camera(&mut self.camera, &self.terrain);
        self.message = format!("{label}. You can undo this with Ctrl+Z.");
    }

    pub fn terrain_changed_shape(&mut self) {
        self.mesh = tf_terrain::build_mesh(&self.terrain);
        self.mesh_rebuild = true;
        // Plants follow the ground. The plant map only grows, so plants
        // outside a smaller terrain come back when it is undone.
        self.foliage.ensure_covers(self.terrain.size());
        self.foliage_cache.mark_all();
    }

    /// Put a snapshot into the project, returning what was there.
    fn swap_in(&mut self, snapshot: Snapshot) -> Snapshot {
        match snapshot {
            Snapshot::Terrain(t) => {
                let old = std::mem::replace(&mut self.terrain, t);
                self.terrain_changed_shape();
                Snapshot::Terrain(old)
            }
            Snapshot::Weather(w) => {
                let old = std::mem::replace(&mut self.weather, w);
                self.weather_committed = w;
                Snapshot::Weather(old)
            }
            Snapshot::Plants(diff) => {
                if let Some((lo, hi)) = diff.bounds() {
                    self.foliage_cache.mark_rect(lo, hi);
                }
                Snapshot::Plants(self.foliage.swap(diff))
            }
        }
    }

    pub fn undo(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        self.message = match history.undo(|s| self.swap_in(s)) {
            Some(label) => format!("Undid: {label}."),
            None => "Nothing to undo.".into(),
        };
        self.history = history;
    }

    pub fn redo(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        self.message = match history.redo(|s| self.swap_in(s)) {
            Some(label) => format!("Redid: {label}."),
            None => "Nothing to redo.".into(),
        };
        self.history = history;
    }

    /// Record a weather change in the history once the mouse is let go, so
    /// one slider drag is one undo step.
    fn commit_weather_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(label) = self.weather.describe_change(&self.weather_committed) {
            self.history
                .push(label.clone(), Snapshot::Weather(self.weather_committed));
            self.weather_committed = self.weather;
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    fn export_raw(&mut self) {
        let raw = tf_terrain::to_raw16(&self.terrain);
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let path = dir.join(format!("terrain_{}x{}.raw", raw.width, raw.depth));
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &raw.bytes));
        let size = self.terrain.size();
        self.message = match result {
            Ok(()) => format!(
                "Saved {}. In Unity: Import Raw, Depth 16 bit, Byte Order Windows, \
                 Resolution {}, Terrain Size {} x {:.1} x {}.",
                path.display(),
                raw.width,
                size.x,
                raw.max_height - raw.min_height,
                size.y
            ),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// Save every plant for Unity: meshes, places and sway numbers.
    fn export_plants(&mut self) {
        self.foliage_cache.rebuild(&self.foliage, &self.terrain);
        let total = self.foliage_cache.total();
        let json = tf_foliage::export::plants_json(&self.foliage_cache);
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let path = dir.join("plants.json");
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, json));
        self.message = match result {
            Ok(()) => format!(
                "Saved {} plants to {}. docs/FOLIAGE.md says how Unity reads it.",
                plants_ui::count(total as u64),
                path.display()
            ),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// Finish a plant stroke: one undo step with a plain name.
    pub fn end_plant_stroke(&mut self) {
        let Some(stroke) = self.plant_stroke.take() else {
            return;
        };
        let change = stroke.record.plant_change(&self.foliage);
        let diff = stroke.record.into_diff(&self.foliage);
        if diff.cells.is_empty() {
            return;
        }
        let words = plants_ui::change_words(change);
        let label = if stroke.remove {
            format!("Removed plants ({}): {words}", stroke.mix_name)
        } else {
            format!("Painted {}: {words}", stroke.mix_name)
        };
        self.message = format!("{label}. Ctrl+Z undoes it.");
        self.history.push(label, Snapshot::Plants(diff));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        let redo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
        let redo2 = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        // Check the longer shortcut first so Ctrl+Shift+Z is not read as Ctrl+Z.
        let (r2, r, u) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&redo2),
                i.consume_shortcut(&redo),
                i.consume_shortcut(&undo),
            )
        });
        if r || r2 {
            self.redo();
        } else if u {
            self.undo();
        }

        if ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.secondary_down()) {
            return; // typing in a field, or flying with WASD
        }
        ctx.input(|i| {
            if i.key_pressed(Key::Num1) {
                self.tool = Tool::Look;
            }
            if i.key_pressed(Key::Num2) {
                self.tool = Tool::Sculpt;
            }
            if i.key_pressed(Key::P) {
                self.tool = Tool::Plants;
            }
            let (radius, max) = match self.tool {
                Tool::Plants => (&mut self.plant_brush.radius, 64.0),
                _ => (&mut self.brush.radius, 128.0),
            };
            if i.key_pressed(Key::OpenBracket) {
                *radius = (*radius / 1.2).max(1.0);
            }
            if i.key_pressed(Key::CloseBracket) {
                *radius = (*radius * 1.2).min(max);
            }
        });
        if ctx.input(|i| i.key_pressed(Key::F)) {
            frame_camera(&mut self.camera, &self.terrain);
            self.message = "Moved the camera to show the whole terrain.".into();
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Export heightmap for Unity (.raw)").clicked() {
                    self.export_raw();
                }
                if ui
                    .button("Export plants for Unity (.json)")
                    .on_hover_text(
                        "Saves every plant's mesh, place and size to exports/plants.json.",
                    )
                    .clicked()
                {
                    self.export_plants();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo   Ctrl+Z"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo   Ctrl+Y"))
                    .clicked()
                {
                    self.redo();
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Show whole terrain   F").clicked() {
                    frame_camera(&mut self.camera, &self.terrain);
                }
                ui.checkbox(&mut self.settings.show_grid, "Grid lines");
                ui.checkbox(
                    &mut self.settings.show_hints,
                    "Control hints in the bottom bar",
                );
            });
        });
    }

    fn tools_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tools");
        ui.horizontal(|ui| {
            tool_button(
                ui,
                &mut self.tool,
                Tool::Look,
                "Look around",
                "1",
                "Only moves the camera. Nothing in the scene changes.",
            );
            tool_button(
                ui,
                &mut self.tool,
                Tool::Sculpt,
                "Sculpt ground",
                "2",
                "Shape the terrain with the left mouse button.",
            );
        });
        ui.horizontal(|ui| {
            tool_button(
                ui,
                &mut self.tool,
                Tool::Plants,
                "Paint plants",
                "P",
                "Paint grass, flowers, bushes and trees onto the ground. They react to wind, rain and snow.",
            );
        });
        ui.separator();

        match self.tool {
            Tool::Plants => {
                let weather = tf_weather::WeatherState::compute(&self.weather, self.weather_clock);
                let held_still =
                    (!self.settings.weather_moves()).then_some(if self.settings.reduce_motion {
                        "Reduce motion is on"
                    } else {
                        "weather in the view is set to Still or Hidden"
                    });
                let facts = plants_ui::PanelFacts {
                    plants_on_terrain: self.foliage_cache.total(),
                    preview_change: self.plant_preview.as_ref().map(|p| p.change),
                    weather: &weather,
                    held_still,
                };
                plants_ui::plants_panel(ui, &mut self.plant_brush, self.settings.detail, facts);
            }
            Tool::Look => {
                ui.label(RichText::new("Camera").strong());
                ui.label("Right mouse + W A S D: fly.\nQ / E: down / up.\nMiddle mouse: slide.\nWheel: move forward or back.\nF: show the whole terrain.");
            }
            Tool::Sculpt => {
                ui.label(RichText::new("Brush").strong());
                egui::Grid::new("brush_modes")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (i, mode) in BrushMode::ALL.into_iter().enumerate() {
                            let selected = self.brush.mode == mode;
                            let button = egui::Button::selectable(selected, mode.label())
                                .min_size(egui::vec2(110.0, 30.0));
                            if ui.add(button).on_hover_text(mode.help()).clicked() {
                                self.brush.mode = mode;
                            }
                            if i % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                // Always visible, so the effect never has to be remembered.
                ui.label(RichText::new(self.brush.mode.help()).italics());
                if matches!(self.brush.mode, BrushMode::Raise | BrushMode::Lower) {
                    ui.label(RichText::new("Hold Shift to do the opposite.").small());
                }
                ui.add_space(4.0);
                labeled(
                    ui,
                    "Size (m)",
                    egui::Slider::new(&mut self.brush.radius, 1.0..=128.0).logarithmic(true),
                )
                .on_hover_text(
                    "Width of the circle, from its centre to its edge. Keys [ and ] change it too.",
                );
                labeled(
                    ui,
                    "Strength",
                    egui::Slider::new(&mut self.brush.strength, 0.5..=40.0).logarithmic(true),
                )
                .on_hover_text("How fast the ground changes while you hold the mouse button.");
                if self.settings.detail == Detail::Full {
                    ui.horizontal(|ui| {
                        ui.label("Edge:")
                            .on_hover_text("How the effect fades toward the edge of the circle.");
                        for f in Falloff::ALL {
                            ui.selectable_value(&mut self.brush.falloff, f, f.label());
                        }
                    });
                }
            }
        }

        ui.separator();
        ui.label(RichText::new("History").strong());
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                self.redo();
            }
        });
        let upcoming: Vec<_> = self.history.upcoming().take(3).map(String::from).collect();
        let recent: Vec<_> = self.history.recent().take(6).map(String::from).collect();
        if recent.is_empty() && upcoming.is_empty() {
            ui.label(RichText::new("No changes yet.").weak());
        }
        for label in upcoming.iter().rev() {
            ui.label(RichText::new(format!("  {label} (undone)")).weak());
        }
        for (i, label) in recent.iter().enumerate() {
            let text = if i == 0 {
                format!("> {label}")
            } else {
                format!("  {label}")
            };
            ui.label(text);
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.right_tab, RightTab::Scene, "Scene");
            ui.selectable_value(
                &mut self.right_tab,
                RightTab::SkyAndWeather,
                "Sky and weather",
            );
            ui.selectable_value(&mut self.right_tab, RightTab::Settings, "Settings");
        });
        ui.separator();
        match self.right_tab {
            RightTab::Scene => self.scene_tab(ui),
            RightTab::SkyAndWeather => crate::weather_ui::sky_and_weather_panel(
                ui,
                &mut self.weather,
                self.settings.detail,
            ),
            RightTab::Settings => self.settings_tab(ui),
        }
    }

    fn scene_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Terrain").strong());
        let size = self.terrain.size();
        ui.label(format!(
            "{} x {} points, {} x {} m.",
            self.terrain.width(),
            self.terrain.depth(),
            size.x,
            size.y
        ));
        if self.settings.detail == Detail::Full {
            {
                ui.label("New terrain size");
                egui::ComboBox::from_id_salt("new_size")
            }
            .selected_text(format!("{0} x {0}", self.new_size))
            .show_ui(ui, |ui| {
                for n in TERRAIN_SIZES {
                    ui.selectable_value(&mut self.new_size, n, format!("{n} x {n}"));
                }
            });
        }
        let new_size = if self.settings.detail == Detail::Full {
            self.new_size
        } else {
            self.terrain.width()
        };
        ui.horizontal(|ui| {
            if ui
                .button("New flat terrain")
                .on_hover_text("Replaces the terrain. You can undo it.")
                .clicked()
            {
                self.replace_terrain("New flat terrain", Heightmap::flat(new_size, new_size, 1.0));
            }
            if ui
                .button("New hilly terrain")
                .on_hover_text("Replaces the terrain with fresh hills. You can undo it.")
                .clicked()
            {
                let seed = (ui.input(|i| i.time) * 1000.0) as u32;
                let mut hm = Heightmap::flat(new_size, new_size, 1.0);
                tf_terrain::add_hills(&mut hm, seed, HILL_HEIGHT);
                self.replace_terrain("New hilly terrain", hm);
            }
        });
        if ui.button("Export heightmap for Unity (.raw)").clicked() {
            self.export_raw();
        }

        ui.separator();
        ui.label(RichText::new("Coming next").strong());
        ui.label(
            RichText::new(
                "Object painting, characters and the timeline. See docs/DESIGN.md for the order.",
            )
            .weak(),
        );
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        ui.label(RichText::new("Look").strong());
        labeled(
            ui,
            "Text and button size",
            egui::Slider::new(&mut s.ui_scale, 0.8..=2.0),
        );
        ui.horizontal_wrapped(|ui| {
            for t in Theme::ALL {
                ui.selectable_value(&mut s.theme, t, t.label());
            }
        });
        ui.checkbox(&mut s.reduce_motion, "Reduce motion")
            .on_hover_text(
                "Turns off menu and panel animations, and holds rain, snow and clouds still.",
            );
        ui.label("Rain and snow in the view");
        ui.horizontal(|ui| {
            for v in WeatherView::ALL {
                ui.selectable_value(&mut s.weather_view, v, v.label())
                    .on_hover_text(v.help());
            }
        });
        let note = if s.reduce_motion && s.weather_view == WeatherView::Moving {
            "Held still because Reduce motion is on."
        } else {
            s.weather_view.help()
        };
        ui.label(RichText::new(note).weak());

        ui.separator();
        ui.label(RichText::new("Panels").strong());
        ui.horizontal(|ui| {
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
        ui.checkbox(&mut s.show_hints, "Control hints in the bottom bar");
        ui.checkbox(&mut s.show_grid, "Grid lines on the ground");

        ui.separator();
        ui.label(RichText::new("Mouse").strong());
        labeled(
            ui,
            "Look speed",
            egui::Slider::new(&mut s.look_speed, 0.2..=3.0),
        );
        ui.checkbox(&mut s.invert_y, "Invert up and down");
        labeled(
            ui,
            "Fly speed (m/s)",
            egui::Slider::new(&mut self.camera.speed, 2.0..=500.0).logarithmic(true),
        )
        .on_hover_text("The mouse wheel also changes this while you hold the right mouse button.");

        ui.separator();
        if ui
            .button("Reset settings")
            .on_hover_text("Puts every setting on this tab back to how it started.")
            .clicked()
        {
            *s = Settings::default();
        }
        ui.label(RichText::new("Settings are saved when you close TerraForge.").weak());
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let tool = match self.tool {
                Tool::Look => "Look around".to_string(),
                Tool::Sculpt => format!("Sculpt: {}", self.brush.mode.label()),
                Tool::Plants => format!("Paint plants: {}", self.plant_brush.mix_name()),
            };
            ui.label(RichText::new(tool).strong());
            if self.settings.show_hints {
                ui.separator();
                let hint = match self.tool {
                    Tool::Look => {
                        "Right mouse + W A S D: fly   Middle mouse: slide   F: whole terrain"
                    }
                    Tool::Sculpt => {
                        "Left mouse: sculpt   Right mouse + W A S D: fly   [ ]: brush size"
                    }
                    Tool::Plants => {
                        "Left mouse: paint   Shift + left mouse: remove   [ ]: brush size"
                    }
                };
                ui.label(hint);
            }
            ui.separator();
            ui.label(&self.message);
        });
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.applied_settings.as_ref() != Some(&self.settings) {
            theme::apply(ui.ctx(), &self.settings);
            self.applied_settings = Some(self.settings.clone());
        }
        self.handle_shortcuts(ui.ctx());

        // Fixed layout: the same panels in the same places every time.
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(34.0)
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(270.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| self.tools_panel(ui));
            });
        egui::Panel::right("scene")
            .resizable(false)
            .exact_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| self.right_panel(ui));
            });
        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport(ui, frame));
        self.commit_weather_change(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }
}

fn tool_button(
    ui: &mut egui::Ui,
    current: &mut Tool,
    tool: Tool,
    label: &str,
    key: &str,
    help: &str,
) {
    let button =
        egui::Button::selectable(*current == tool, label).min_size(egui::vec2(120.0, 34.0));
    if ui
        .add(button)
        .on_hover_text(format!("{help} Key: {key}"))
        .clicked()
    {
        *current = tool;
    }
}

fn hilly_terrain(points: usize) -> Heightmap {
    let mut hm = Heightmap::flat(points, points, 1.0);
    tf_terrain::add_hills(&mut hm, 1, HILL_HEIGHT);
    hm
}

pub fn frame_camera(camera: &mut FlyCamera, terrain: &Heightmap) {
    let (lo, hi) = terrain.range();
    let size = terrain.size();
    camera.yaw = 0.0;
    camera.pitch = -0.6;
    camera.frame(Vec3::new(0.0, lo, 0.0), Vec3::new(size.x, hi, size.y));
    camera.far = (size.length() * 4.0).max(1000.0);
}

/// A setting name on its own line, then its slider, so long names never get cut off.
fn labeled(ui: &mut egui::Ui, label: &str, slider: egui::Slider<'_>) -> egui::Response {
    ui.label(label);
    ui.add(slider)
}
