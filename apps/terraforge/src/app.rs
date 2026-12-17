use crate::history::{History, Project, Snapshot};
use crate::settings::{Detail, Settings, Theme, WeatherView};
use crate::terrain_tools::{Preview, TerrainToolState};
use crate::theme;
use eframe::egui::{self, RichText};
use tf_core::FlyCamera;
use tf_core::glam::Vec3;
use tf_render::ViewportRenderer;
use tf_terrain::{Brush, Heightmap, PaintBrush, PaintLayers, TerrainMesh};
use tf_weather::WeatherSettings;

/// Point counts offered for new terrains. Unity needs 2^n + 1.
pub const TERRAIN_SIZES: [usize; 4] = [129, 257, 513, 1025];
pub const HILL_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Look,
    Sculpt,
    Paint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightTab {
    Scene,
    SkyAndWeather,
    Settings,
}

/// A sculpt or paint stroke in progress: from mouse press to release.
pub struct Stroke {
    pub before: crate::history::Snapshot,
    pub flatten_to: f32,
    pub label: String,
    pub changed: bool,
}

pub struct EditorApp {
    pub settings: Settings,
    applied_settings: Option<Settings>,
    pub camera: FlyCamera,
    pub terrain: Heightmap,
    /// Which ground material covers each point. Always the same size as `terrain`.
    pub paint: PaintLayers,
    pub mesh: TerrainMesh,
    /// Whole mesh must be re-sent to the GPU (new size, undo, new terrain).
    pub mesh_rebuild: bool,
    /// Heights changed while sculpting; only vertex data needs re-sending.
    pub vertices_dirty: bool,
    pub history: History,
    pub tool: Tool,
    pub brush: Brush,
    pub paint_brush: PaintBrush,
    pub stroke: Option<Stroke>,
    /// Where a ramp starts, after the first click with the Ramp brush.
    pub ramp_start: Option<Vec3>,
    /// A big change shown before it is applied (ramp, import, new terrain...).
    pub preview: Option<Preview>,
    pub tool_state: TerrainToolState,
    /// Sky, time of day, fog, rain, snow and wind.
    pub weather: WeatherSettings,
    /// Weather as last recorded in the history, to spot new changes.
    weather_committed: WeatherSettings,
    /// Seconds of weather animation. Stops while weather is held still.
    pub weather_clock: f32,
    right_tab: RightTab,
    pub new_size: usize,
    /// Last thing that happened, shown in the bottom bar until replaced.
    pub message: String,
    pub renderer: Option<ViewportRenderer>,
    pub texture: Option<egui::TextureId>,
    /// Where the brush would land, if the mouse is over the terrain.
    pub hover_hit: Option<Vec3>,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let terrain = hilly_terrain(257);
        let mut paint = PaintLayers::for_heightmap(&terrain);
        paint.auto_paint(&terrain);
        let mut camera = FlyCamera::default();
        frame_camera(&mut camera, &terrain);
        Self {
            settings,
            applied_settings: None,
            camera,
            mesh: tf_terrain::build_mesh(&terrain, &paint),
            terrain,
            paint,
            mesh_rebuild: true,
            vertices_dirty: false,
            history: History::default(),
            tool: Tool::Sculpt,
            brush: Brush::default(),
            paint_brush: PaintBrush::default(),
            stroke: None,
            ramp_start: None,
            preview: None,
            tool_state: TerrainToolState::default(),
            weather: WeatherSettings::default(),
            weather_committed: WeatherSettings::default(),
            weather_clock: 0.0,
            right_tab: RightTab::Scene,
            new_size: 257,
            message: "Ready. Hold the right mouse button and use W A S D to fly around.".into(),
            renderer: None,
            texture: None,
            hover_hit: None,
        }
    }

    /// Rebuild the whole mesh from what is shown (the preview, if any).
    pub fn terrain_changed_shape(&mut self) {
        self.mesh = tf_terrain::build_mesh(self.shown_heights(), self.shown_paint());
        self.mesh_rebuild = true;
    }

    /// Before undo or redo: drop any preview or half-built ramp, so the
    /// history only ever swaps the real terrain.
    fn clear_unfinished(&mut self) {
        self.ramp_start = None;
        if self.preview.is_some() {
            self.cancel_preview();
        }
    }

    fn project(&mut self) -> Project<'_> {
        Project {
            heights: &mut self.terrain,
            paint: &mut self.paint,
            weather: &mut self.weather,
        }
    }

    /// After undo or redo: rebuild the terrain and keep weather changes from
    /// being recorded a second time.
    fn after_history_step(&mut self) {
        self.terrain_changed_shape();
        self.weather_committed = self.weather;
    }

    pub fn undo(&mut self) {
        self.clear_unfinished();
        let mut history = std::mem::take(&mut self.history);
        self.message = match history.undo(self.project()) {
            Some(label) => format!("Undid: {label}."),
            None => "Nothing to undo.".into(),
        };
        self.history = history;
        self.after_history_step();
    }

    pub fn redo(&mut self) {
        self.clear_unfinished();
        let mut history = std::mem::take(&mut self.history);
        self.message = match history.redo(self.project()) {
            Some(label) => format!("Redid: {label}."),
            None => "Nothing to redo.".into(),
        };
        self.history = history;
        self.after_history_step();
    }

    /// Write the weather to `exports/weather.json`.
    fn export_weather(&mut self) {
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let path = dir.join("weather.json");
        let text = tf_weather::export::to_json(&self.weather);
        self.message = match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text))
        {
            Ok(()) => format!(
                "Saved {}. In Unity, the TerraForge package reads it as the scene's weather.",
                path.display()
            ),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// Replace the weather with a `weather.json` file, as one undo step.
    fn load_weather(&mut self, path: &std::path::Path) {
        let loaded = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| tf_weather::export::from_json(&t));
        match loaded {
            Ok(w) => {
                self.history
                    .push("Loaded weather", Snapshot::weather(self.weather));
                self.weather = w;
                self.weather_committed = w;
                self.message = "Loaded the weather. Ctrl+Z undoes it.".into();
            }
            Err(e) => self.message = format!("Could not read {}: {e}", path.display()),
        }
    }

    /// Record a weather change in the history once the mouse is let go, so
    /// one slider drag is one undo step.
    fn commit_weather_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(label) = self.weather.describe_change(&self.weather_committed) {
            self.history
                .push(label.clone(), Snapshot::weather(self.weather_committed));
            self.weather_committed = self.weather;
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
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

        if let Some(path) = crate::terrain_tools::dropped_heightmap(ctx) {
            self.import_heightmap_file(&path);
        }
        // Enter applies a preview; Esc cancels it or a half-built ramp.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.ramp_start.is_some() {
                self.cancel_ramp();
            } else {
                self.cancel_preview();
            }
        }
        if !ctx.egui_wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(Key::Enter))
            && self.preview.as_ref().is_some_and(|p| !p.from_ramp)
        {
            self.apply_preview();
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
            if i.key_pressed(Key::Num3) {
                self.tool = Tool::Paint;
            }
            let radius = if self.tool == Tool::Paint {
                &mut self.paint_brush.radius
            } else {
                &mut self.brush.radius
            };
            if i.key_pressed(Key::OpenBracket) {
                *radius = (*radius / 1.2).max(1.0);
            }
            if i.key_pressed(Key::CloseBracket) {
                *radius = (*radius * 1.2).min(128.0);
            }
        });
        if self.tool != Tool::Sculpt {
            self.cancel_ramp();
        }
        if ctx.input(|i| i.key_pressed(Key::F)) {
            frame_camera(&mut self.camera, &self.terrain);
            self.message = "Moved the camera to show the whole terrain.".into();
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui
                    .button("Import heightmap (.raw or .png)")
                    .on_hover_text("Shows the file as a preview first. You can undo it.")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Heightmap", &["raw", "r16", "png"])
                        .pick_file()
                {
                    self.import_heightmap_file(&path);
                }
                if ui
                    .button("Export terrain for Unity")
                    .on_hover_text("Heightmap, paint layers and a note with the Unity settings.")
                    .clicked()
                {
                    self.export_terrain();
                }
                if ui
                    .button("Export weather for Unity (weather.json)")
                    .on_hover_text(
                        "Time of day, sky and weather, for the TerraForge package in Unity.",
                    )
                    .clicked()
                {
                    self.export_weather();
                }
                if ui
                    .button("Load weather (weather.json)")
                    .on_hover_text("For example weather changed in Unity. You can undo it.")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Weather", &["json"])
                        .pick_file()
                {
                    self.load_weather(&path);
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
        tool_button(
            ui,
            &mut self.tool,
            Tool::Paint,
            "Paint ground",
            "3",
            "Paint grass, dirt, rock or sand onto the terrain with the left mouse button.",
        );
        ui.separator();

        match self.tool {
            Tool::Look => {
                ui.label(RichText::new("Camera").strong());
                ui.label("Right mouse + W A S D: fly.\nQ / E: down / up.\nMiddle mouse: slide.\nWheel: move forward or back.\nF: show the whole terrain.");
            }
            Tool::Sculpt => self.sculpt_panel(ui),
            Tool::Paint => self.paint_panel(ui),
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
        self.terrain_inspector(ui);

        ui.separator();
        ui.label(RichText::new("Coming next").strong());
        ui.label(RichText::new("Object and foliage painting, characters and the timeline. See docs/DESIGN.md for the order.").weak());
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
            ui.label(RichText::new(self.status_tool_name()).strong());
            if self.settings.show_hints {
                ui.separator();
                ui.label(self.status_hint());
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
pub fn labeled(ui: &mut egui::Ui, label: &str, slider: egui::Slider<'_>) -> egui::Response {
    ui.label(label);
    ui.add(slider)
}
