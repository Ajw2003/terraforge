use crate::guide::{GuideDef, RunningGuide};
use crate::history::{History, Parts};
use crate::layout::{LayoutState, Mode};
use crate::left_off::{self, LeftOff};
use crate::materials::MaterialsState;
use crate::settings::Settings;
use crate::terrain_tools::{Preview, TerrainToolState};
use crate::theme;
use eframe::egui::{self, RichText};
use tf_core::FlyCamera;
use tf_core::glam::Vec3;
use tf_render::ViewportRenderer;
use tf_terrain::{Brush, Heightmap, PaintBrush, PaintLayers, TerrainMesh};

/// Point counts offered for new terrains. Unity needs 2^n + 1.
pub const TERRAIN_SIZES: [usize; 4] = [129, 257, 513, 1025];
pub const HILL_HEIGHT: f32 = 30.0;

const LEFT_OFF_KEY: &str = "where_you_left_off";
const LAYOUT_KEY: &str = "layout";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Look,
    Sculpt,
    Paint,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Look => "Look around",
            Self::Sculpt => "Sculpt ground",
            Self::Paint => "Paint ground",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Look => "Only moves the camera. Nothing in the scene changes.",
            Self::Sculpt => "Shape the terrain with the left mouse button.",
            Self::Paint => {
                "Paint grass, dirt, rock or sand onto the terrain with the left mouse button."
            }
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Look => "1",
            Self::Sculpt => "2",
            Self::Paint => "3",
        }
    }
}

/// Things listed in the Scene list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneItem {
    Terrain,
    SunAndAir,
}

impl SceneItem {
    pub const ALL: [SceneItem; 2] = [Self::Terrain, Self::SunAndAir];

    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "Terrain",
            Self::SunAndAir => "Sun and air",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Terrain => "The ground. Pick it to see its size and export it.",
            Self::SunAndAir => "Sun position and haze. Pick it to change them.",
        }
    }
}

/// Sun and air. Later milestones grow this into the weather system.
#[derive(Clone, Copy, Debug)]
pub struct Environment {
    /// Degrees above the horizon.
    pub sun_height: f32,
    /// Compass direction of the sun, in degrees.
    pub sun_turn: f32,
    /// 0 = clear air, 1 = thick haze.
    pub haze: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            sun_height: 40.0,
            sun_turn: 135.0,
            haze: 0.25,
        }
    }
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
    pub env: Environment,
    pub mode: Mode,
    pub selected: SceneItem,
    pub guide: Option<RunningGuide>,
    pub layout_state: LayoutState,
    pub settings_open: bool,
    pub notices_open: bool,
    /// Messages that did not need to interrupt, oldest first.
    pub notices: Vec<String>,
    /// The note from the last session, shown on the "where you left off" card.
    pub left_off_saved: LeftOff,
    pub left_off_open: bool,
    pub new_size: usize,
    /// Last thing that happened, shown in the bottom bar until replaced.
    pub message: String,
    pub renderer: Option<ViewportRenderer>,
    pub texture: Option<egui::TextureId>,
    /// The material library and the Materials mode editor.
    pub materials: MaterialsState,
    /// Where the brush would land, if the mouse is over the terrain.
    pub hover_hit: Option<Vec3>,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = load(cc, eframe::APP_KEY);
        let left_off_saved: LeftOff = load(cc, LEFT_OFF_KEY);
        let layout_state: LayoutState = load(cc, LAYOUT_KEY);
        let left_off_open = settings.show_left_off && left_off_saved.has_content();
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
            env: Environment::default(),
            mode: Mode::default(),
            selected: SceneItem::Terrain,
            guide: None,
            layout_state,
            settings_open: false,
            notices_open: false,
            notices: Vec::new(),
            left_off_saved,
            left_off_open,
            new_size: 257,
            message: "Ready. Hold the right mouse button and use W A S D to fly around.".into(),
            renderer: None,
            texture: None,
            materials: MaterialsState::load(
                std::env::current_dir()
                    .unwrap_or_default()
                    .join("materials"),
            ),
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

    /// Change mode. Only the Tool shelf and Inspector contents change.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if !mode.tools().contains(&self.tool) {
            self.tool = Tool::Look;
        }
    }

    pub fn start_guide(&mut self, def: &GuideDef) {
        self.guide = Some(RunningGuide::start(def));
        self.message = format!(
            "Started the guide: {}. Its steps are in the Guide panel.",
            def.title
        );
    }

    pub fn frame_terrain(&mut self) {
        frame_camera(&mut self.camera, &self.terrain);
        self.message = "Moved the camera to show the whole terrain.".into();
    }

    /// The note written when TerraForge closes.
    fn left_off_now(&self) -> LeftOff {
        LeftOff {
            mode: self.mode,
            guide: self.guide.clone(),
            recent: self
                .history
                .recent()
                .take(left_off::RECENT_COUNT)
                .map(String::from)
                .collect(),
            note: self.left_off_saved.note.clone(),
        }
    }

    pub fn undo(&mut self) {
        self.clear_unfinished();
        self.flush_material_edits();
        let parts = Parts {
            heights: &mut self.terrain,
            paint: &mut self.paint,
            materials: &mut self.materials.library,
        };
        match self.history.undo(parts) {
            Some(label) => {
                self.materials.after_undo();
                self.terrain_changed_shape();
                self.message = format!("Undid: {label}.");
            }
            None => self.message = "Nothing to undo.".into(),
        }
    }

    pub fn redo(&mut self) {
        self.clear_unfinished();
        self.flush_material_edits();
        let parts = Parts {
            heights: &mut self.terrain,
            paint: &mut self.paint,
            materials: &mut self.materials.library,
        };
        match self.history.redo(parts) {
            Some(label) => {
                self.materials.after_undo();
                self.terrain_changed_shape();
                self.message = format!("Redid: {label}.");
            }
            None => self.message = "Nothing to redo.".into(),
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

        if self.mode == Mode::Materials {
            // Pictures go to the material; the terrain keys below do not apply.
            self.material_dropped_files(ctx);
            return;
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
                if self.mode.tools().contains(&Tool::Sculpt) {
                    self.tool = Tool::Sculpt;
                } else {
                    self.message = "Sculpt ground is in Terrain mode.".into();
                }
            }
            if i.key_pressed(Key::Num3) {
                if self.mode.tools().contains(&Tool::Paint) {
                    self.tool = Tool::Paint;
                } else {
                    self.message = "Paint ground is in Paint and Scatter mode.".into();
                }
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
            self.frame_terrain();
        }
    }

    pub fn sun_section(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Sun and air").strong());
        labeled(
            ui,
            "Sun height (°)",
            egui::Slider::new(&mut self.env.sun_height, 2.0..=90.0),
        )
        .on_hover_text("Low sun gives long shadows and warm light. 90 is straight overhead.");
        labeled(
            ui,
            "Sun direction (°)",
            egui::Slider::new(&mut self.env.sun_turn, 0.0..=360.0),
        );
        labeled(ui, "Haze", egui::Slider::new(&mut self.env.haze, 0.0..=1.0))
            .on_hover_text("How much far-away land fades into the sky colour.");
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.applied_settings.as_ref() != Some(&self.settings) {
            theme::apply(ui.ctx(), &self.settings);
            self.applied_settings = Some(self.settings.clone());
        }
        self.handle_shortcuts(ui.ctx());

        self.layout(ui, frame);
        self.commit_material_edits(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
        eframe::set_value(storage, LEFT_OFF_KEY, &self.left_off_now());
        eframe::set_value(storage, LAYOUT_KEY, &self.layout_state);
    }
}

/// A saved value, or the default when there is none or it cannot be read.
fn load<T: serde::de::DeserializeOwned + Default>(
    cc: &eframe::CreationContext<'_>,
    key: &str,
) -> T {
    cc.storage
        .and_then(|s| eframe::get_value(s, key))
        .unwrap_or_default()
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
