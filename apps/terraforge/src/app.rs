use crate::characters::CharacterState;
use crate::effects::EffectsState;
use crate::guide::RunningGuide;
use crate::history::{Changed, History, SceneParts, Snapshot};
use crate::layout::{LayoutState, Mode};
use crate::left_off::{self, LeftOff};
use crate::library_ui::LibraryState;
use crate::materials::MaterialsState;
use crate::plants_ui::{self, PlantBrush};
use crate::scatter::Scatter;
use crate::select_tool::SelectTool;
use crate::settings::Settings;
use crate::terrain_tools::{Preview, TerrainToolState};
use crate::textures::TexturesState;
use crate::theme;
use crate::timeline::TimelineState;
use eframe::egui;
use tf_core::FlyCamera;
use tf_core::glam::Vec3;
use tf_foliage::{FoliageCache, FoliageMap, StrokeRecord};
use tf_look::{LookPreset, LookSettings};
use tf_render::ViewportRenderer;
use tf_select::{Clipboard, Selection};
use tf_terrain::{Brush, Heightmap, PaintBrush, PaintLayers};
use tf_weather::WeatherSettings;

/// Point counts offered for new terrains. Unity needs 2^n + 1.
pub const TERRAIN_SIZES: [usize; 6] = [129, 257, 513, 1025, 2049, 4097];
pub const HILL_HEIGHT: f32 = 30.0;

const LEFT_OFF_KEY: &str = "where_you_left_off";
const LAYOUT_KEY: &str = "layout";
const UNITY_PROJECT_KEY: &str = "unity_project";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Look,
    Sculpt,
    Paint,
    /// Paint objects from the Library onto the ground.
    Scatter,
    /// Remove painted objects.
    Erase,
    /// Paint grass, flowers, bushes and trees that react to the weather.
    Plants,
    /// Fill the ground with plants, objects and paint by biome rules.
    Biomes,
    /// Drag the joint markers before the skeleton is made.
    Markers,
    /// Click the model to add joint markers, for any creature shape.
    AddJoints,
    /// Click and drag bones to pose a character.
    Pose,
    /// Drag a box to pick things and ground, then copy and paste them.
    Select,
    /// Tidy Library models, make their detail levels and send them to Unity.
    Prepare,
    /// Click low ground to fill it with water.
    Lake,
    /// Click along the ground to draw a river.
    River,
    /// Click water to test ripples.
    Ripple,
    /// Build the ground from linked steps (noise, shapes, erosion...).
    TerrainGraph,
    /// Model mode: drag picked models or parts.
    Move,
    /// Model mode: turn picked models or parts.
    Turn,
    /// Model mode: resize picked models or parts.
    Resize,
    /// Move, turn and resize handles together, as Unity's T.
    Transform,
    /// Model mode: cut new edges across faces.
    Knife,
    /// Model mode: paint colour, roughness, metal, height and glow on a model.
    PaintTexture,
    /// Save item icons, card art, sprite sheets and store images.
    RenderImages,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Look => "Look around",
            Self::Sculpt => "Sculpt ground",
            Self::Paint => "Paint ground",
            Self::Markers => "Move joint markers",
            Self::AddJoints => "Add joints",
            Self::Pose => "Pose bones",
            Self::Scatter => "Scatter objects",
            Self::Erase => "Erase objects",
            Self::Plants => "Paint plants",
            Self::Biomes => "Biomes",
            Self::Select => "Select",
            Self::Prepare => "Prepare models",
            Self::Lake => "Add a lake",
            Self::River => "Draw a river",
            Self::Ripple => "Test ripples",
            Self::TerrainGraph => "Terrain graph",
            Self::Move => "Move",
            Self::Turn => "Turn",
            Self::Resize => "Resize",
            Self::Transform => "Move, turn and resize",
            Self::Knife => "Knife",
            Self::PaintTexture => "Paint texture",
            Self::RenderImages => "Render images",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Look => "Only moves the camera. Nothing in the scene changes.",
            Self::Sculpt => "Shape the terrain with the left mouse button.",
            Self::Paint => {
                "Paint grass, dirt, rock or sand onto the terrain with the left mouse button."
            }
            Self::Markers => "Drag the dots that mark where the character's joints are.",
            Self::AddJoints => {
                "Click a dot to pick it, then click the model to add a joint joined to it. Delete removes the picked joint."
            }
            Self::Pose => {
                "Click a bone to pick it and show its handles. Drag a hand or foot to make it reach."
            }
            Self::Scatter => "Paint Library objects onto the ground with the left mouse button.",
            Self::Erase => "Remove placed objects under the circle with the left mouse button.",
            Self::Plants => {
                "Paint grass, flowers, bushes and trees. They sway in wind and get wet or snowy."
            }
            Self::Biomes => {
                "Fill the ground with plants, objects and paint by rules about height, slope and water."
            }
            Self::Select => "Drag a box to pick things and ground, then copy and paste them.",
            Self::Prepare => {
                "Sort Library models, make their detail levels, tidy their meshes and send them to Unity."
            }
            Self::Lake => "Click low ground. Water fills it up to a level you choose.",
            Self::River => {
                "Drag along the ground, or click point by point. The river flows from start to end."
            }
            Self::Ripple => {
                "Click water to see ripples. Shift+click throws a skipping stone. Nothing is saved."
            }
            Self::TerrainGraph => {
                "Build the ground from linked steps: noise, shapes, erosion, terraces and masks, with a picture of each step."
            }
            Self::Move => {
                "Drag an arrow, a square or the middle to move what is picked, or drag anywhere. Key: W"
            }
            Self::Turn => {
                "Drag a ring to turn what is picked, or inside the rings to turn it freely. Key: E"
            }
            Self::Resize => {
                "Drag a box to make what is picked bigger or smaller, or drag anywhere. Key: R"
            }
            Self::Transform => "Move, turn and resize handles all at once. Key: T",
            Self::Knife => "Click points on edges to draw a cut, then press Enter. Key: K",
            Self::PaintTexture => {
                "Paint colour, roughness, metal, height and glow straight onto the picked model, in layers. Key: 7"
            }
            Self::RenderImages => {
                "Save item icons, card art, sprite sheets and store images as PNG files. The scene is not changed."
            }
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Look => "1",
            Self::Sculpt | Self::Markers | Self::Select => "2",
            Self::Paint | Self::Pose | Self::Lake | Self::Move | Self::Prepare => "3",
            Self::Scatter | Self::River | Self::Turn | Self::RenderImages | Self::AddJoints => "4",
            Self::Erase | Self::Ripple | Self::Resize => "5",
            Self::Plants | Self::Knife | Self::TerrainGraph => "6",
            Self::Transform => "T",
            Self::PaintTexture | Self::Biomes => "7",
        }
    }
}

/// Things listed in the Scene list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneItem {
    Terrain,
    SkyAndWeather,
    Look,
    /// A lake or river, by its id. Listed after the fixed items.
    Water(u64),
}

impl SceneItem {
    pub const ALL: [SceneItem; 3] = [Self::Terrain, Self::SkyAndWeather, Self::Look];

    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "Terrain",
            Self::SkyAndWeather => "Sky and weather",
            Self::Look => "Look",
            Self::Water(_) => "Water",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Terrain => "The ground. Pick it to see its size and export it.",
            Self::SkyAndWeather => "Sun, sky, fog, rain and snow. Pick it to change them.",
            Self::Look => {
                "A painted or drawn style for the whole scene, such as Ink on paper. Pick it to change it."
            }
            Self::Water(_) => "A lake or river. Pick it to change its look.",
        }
    }
}

/// A plant stroke in progress: from mouse press to release.
pub struct PlantStroke {
    pub record: StrokeRecord,
    pub remove: bool,
    pub mix_name: &'static str,
}

/// A sculpt or paint stroke in progress: from mouse press to release.
pub struct Stroke {
    /// Heights and paint of the chunks the stroke has touched, as they were.
    pub patch: tf_terrain::TerrainPatch,
    pub flatten_to: f32,
    pub label: String,
    pub changed: bool,
}

pub struct EditorApp {
    pub settings: Settings,
    pub applied_settings: Option<Settings>,
    /// The theme file (`theme.json`), read again whenever it is saved.
    pub theme_watch: theme::ThemeWatch,
    pub camera: FlyCamera,
    pub terrain: Heightmap,
    /// Which ground material covers each point. Always the same size as `terrain`.
    pub paint: PaintLayers,
    /// Which terrain chunks the GPU holds and which must be sent again.
    pub terrain_view: crate::terrain_view::TerrainView,
    pub history: History,
    /// Characters and Rigging mode.
    pub chars: CharacterState,
    /// Animate mode: the sequence, the play head and render out.
    pub tl: TimelineState,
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
    pub(crate) weather_committed: WeatherSettings,
    /// Seconds of weather animation. Stops while weather is held still.
    pub weather_clock: f32,
    /// The whole-scene style (Ink on paper, Soft toon...).
    pub look: LookSettings,
    /// Performance budgets (saved with the scene) and the profiler.
    pub perf: crate::performance_ui::PerformanceState,
    /// Build your game: the Build tab's settings and a build under way.
    pub build: crate::build_game::BuildState,
    /// Set when this program runs a built game instead of the editor.
    pub game: Option<crate::game_mode::GameMode>,
    /// Look as last recorded in the history, to spot new changes.
    pub(crate) look_committed: LookSettings,
    /// A ready-made look under the mouse, shown in the view before it is used.
    pub look_hover: Option<LookPreset>,
    /// Show the scene without the look, to compare. Changes only the view.
    pub look_before: bool,
    pub mode: Mode,
    pub selected: SceneItem,
    pub guide: Option<RunningGuide>,
    /// The guide list and "What do you want to make?" in the Guide tab.
    pub guides: crate::guide::GuideState,
    /// The guide step and spot the outline was last worked out for, so a
    /// new one scrolls its control into view once.
    pub spot_step: Option<String>,
    /// What the outline was drawn around last frame, and where (for tests).
    pub spot_seen: Option<(crate::guide::Spot, eframe::egui::Rect)>,
    pub layout_state: LayoutState,
    pub settings_open: bool,
    pub notices_open: bool,
    /// Messages that did not need to interrupt, oldest first.
    pub notices: Vec<String>,
    /// Checking for, downloading and installing a newer TerraForge.
    pub updater: crate::updater::Updater,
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
    /// The texture library and the Textures page of Materials mode.
    pub textures: TexturesState,
    /// Where the brush would land, if the mouse is over the terrain.
    pub hover_hit: Option<Vec3>,
    /// The Library drawer, placed objects and the scatter brush.
    pub scatter: Scatter,
    /// How thickly each plant kind grows where. Grows with the terrain, never shrinks.
    pub foliage: FoliageMap,
    /// Plants worked out from `foliage`, rebuilt tile by tile.
    pub foliage_cache: FoliageCache,
    pub plant_brush: PlantBrush,
    pub plant_stroke: Option<PlantStroke>,
    /// What the plant brush would do under the mouse, while not painting.
    pub plant_preview: Option<tf_foliage::Preview>,
    /// The plant preview must be sent to the GPU again.
    pub plant_preview_dirty: bool,
    /// The preview shows plants that would be removed (Shift held).
    pub plant_preview_removes: bool,
    /// What is selected: things and an area of ground.
    pub selection: Selection,
    /// What Copy took, ready to paste.
    pub clipboard: Option<Clipboard>,
    pub select: SelectTool,
    /// Library folders, tags, detail levels and sending to Unity.
    pub lib: LibraryState,
    /// Effects mode: the particle effect being made and its stage.
    pub fx: EffectsState,
    /// Lakes, rivers and ripples.
    pub water: crate::water_ui::WaterState,
    /// Model mode: models, edit tools and their previews.
    pub models: crate::modeling::ModelState,
    /// The move, turn and resize handles: World or Local, and the hovered handle. Not saved.
    pub gizmo: crate::gizmo::GizmoState,
    /// Texture painting on models: layers, brushes and finished pictures.
    pub texpaint: crate::texture_paint::PaintState,
    /// The Render images tool: icons, sprite sheets and stills.
    pub art: crate::render_art::ArtState,
    /// The scene file, its save state and autosave.
    pub project: crate::project::ProjectState,
    /// The Glossary, the Keyboard shortcuts list and Focus mode.
    pub help: crate::help::HelpState,
    /// Physics settings for objects and models.
    pub physics: crate::physics_ui::PhysicsState,
    /// Play mode: the running game while playing (play.rs). Not saved.
    pub play: crate::play::PlayState,
    /// Game rules: behaviours on things and the scene (logic_ui.rs).
    pub logic: crate::logic_ui::LogicState,
    /// The game's screens: menus, HUD and settings (game_ui/).
    pub game_ui: crate::game_ui::GameUiState,
    /// C# scripts: their build, mistakes and whether they may run (csharp_ui.rs).
    pub scripts: crate::csharp_ui::ScriptsState,
    /// Biome rules: biomes, what they made, and their preview.
    pub biomes: crate::biomes_ui::BiomeState,
    /// Placed sounds, weather sound, the sound maker and the sound card.
    pub sound: crate::sound::SoundState,
    /// The prefab drawer and the prefabs folder (prefabs.rs).
    pub prefabs: crate::prefabs::PrefabsState,
    /// The MCP connector's link to this window (Settings > AI agents).
    pub live: crate::mcp::live::Live,
    /// The Terrain graph: its steps, their pictures and a running build.
    pub terrain_graph: crate::terrain_graph_ui::TerrainGraphState,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut settings: Settings = load(cc, eframe::APP_KEY);
        // After an update, a notice points to Help > What's new.
        let had_settings = cc
            .storage
            .is_some_and(|s| s.get_string(eframe::APP_KEY).is_some());
        let released: Vec<&str> = crate::release_notes::RELEASED_FILES
            .iter()
            .map(|(v, _)| *v)
            .collect();
        let notes = crate::release_notes::at_start(
            had_settings,
            settings.notes_seen.as_deref(),
            crate::updater::CURRENT_VERSION,
            &released,
        );
        settings.notes_seen = Some(notes.seen);
        let left_off_saved: LeftOff = load(cc, LEFT_OFF_KEY);
        let layout_state: LayoutState = load(cc, LAYOUT_KEY);
        let work_dir = std::env::current_dir().unwrap_or_default();
        let unity_project = load(cc, UNITY_PROJECT_KEY);
        let mut app = Self::start(
            work_dir,
            settings,
            left_off_saved,
            layout_state,
            unity_project,
        );
        // The new scene's player moves by boxes, so the code can be read.
        tf_logic::player_code::add_to(&mut app.logic.behaviours);
        app.logic.after_load();
        // Open looking at the whole scene: no tool that changes the ground on the first click.
        app.mode = Mode::Scene;
        app.tool = Tool::Look;
        // A new install starts with "What do you want to make?".
        app.guides.picker_open = !had_settings;
        if let Some(from) = notes.updated_from {
            app.notices.push(format!(
                "TerraForge was updated to {}. Help > What's new shows what changed.",
                crate::updater::CURRENT_VERSION
            ));
            app.help.updated_from = Some(from);
        }
        // Debug builds are for working on TerraForge itself, so they only
        // check when asked (Help > Check for updates).
        if app.settings.check_updates_on_start && !cfg!(debug_assertions) {
            app.updater.check(&cc.egui_ctx, true);
        }
        // A scene or model file given on the command line (or by "Open
        // with" on Windows) is opened straight away.
        if let Some(path) = std::env::args_os().nth(1) {
            let path = std::path::PathBuf::from(path);
            app.left_off_open = false;
            if crate::project::is_scene_file(&path) {
                app.open_scene(&path);
            } else {
                app.import_model(&path);
            }
        }
        app
    }

    /// The editor with a new scene. `work_dir` holds the materials,
    /// textures, models and autosave folders.
    pub fn start(
        work_dir: std::path::PathBuf,
        settings: Settings,
        left_off_saved: LeftOff,
        layout_state: LayoutState,
        unity_project: Option<std::path::PathBuf>,
    ) -> Self {
        let left_off_open = settings.show_left_off && left_off_saved.has_content();
        let terrain = hilly_terrain(257);
        let mut paint = PaintLayers::for_heightmap(&terrain);
        paint.auto_paint(&terrain);
        let mut camera = FlyCamera::default();
        frame_camera(&mut camera, &terrain);
        let (scatter, model_problem) = Scatter::new();
        let (lib, catalog_problem) = LibraryState::load(unity_project);
        let model_problem = model_problem.or(catalog_problem);
        Self {
            settings,
            applied_settings: None,
            theme_watch: theme::ThemeWatch::new(&work_dir),
            camera,
            terrain_view: crate::terrain_view::TerrainView::new(terrain.width(), terrain.depth()),
            terrain,
            paint,
            history: History::default(),
            chars: CharacterState::default(),
            tl: TimelineState::default(),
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
            look: LookSettings::default(),
            perf: Default::default(),
            build: Default::default(),
            game: None,
            look_committed: LookSettings::default(),
            look_hover: None,
            look_before: false,
            mode: Mode::default(),
            selected: SceneItem::Terrain,
            guide: None,
            guides: Default::default(),
            spot_step: None,
            spot_seen: None,
            layout_state,
            settings_open: false,
            notices_open: false,
            notices: Vec::new(),
            updater: Default::default(),
            left_off_saved,
            left_off_open,
            new_size: 257,
            message: model_problem.unwrap_or_else(|| {
                "Ready. Hold the right mouse button and use W A S D to fly around.".into()
            }),
            renderer: None,
            texture: None,
            materials: MaterialsState::load(work_dir.join("materials")),
            textures: TexturesState::load(work_dir.join("textures")),
            hover_hit: None,
            scatter,
            foliage: FoliageMap::default(),
            foliage_cache: FoliageCache::default(),
            plant_brush: PlantBrush::default(),
            plant_stroke: None,
            plant_preview: None,
            plant_preview_dirty: false,
            plant_preview_removes: false,
            selection: Selection::default(),
            clipboard: None,
            select: SelectTool::default(),
            lib,
            fx: EffectsState::default(),
            water: Default::default(),
            models: Default::default(),
            gizmo: Default::default(),
            texpaint: Default::default(),
            art: Default::default(),
            biomes: crate::biomes_ui::BiomeState::new(work_dir.join("biomes")),
            sound: crate::sound::SoundState::new(&work_dir),
            prefabs: crate::prefabs::PrefabsState::load(work_dir.join("prefabs")),
            project: crate::project::ProjectState::new(work_dir),
            live: Default::default(),
            help: Default::default(),
            physics: Default::default(),
            play: Default::default(),
            logic: Default::default(),
            game_ui: Default::default(),
            scripts: Default::default(),
            terrain_graph: Default::default(),
        }
    }

    /// Send the whole terrain again, as shown (the preview, if any).
    pub fn terrain_changed_shape(&mut self) {
        let (h, _) = crate::terrain_tools::shown(&self.terrain, &self.paint, &self.preview);
        self.terrain_view.mark_all(h.width(), h.depth());
        // Plants follow the ground. The plant map only grows, so plants
        // outside a smaller terrain come back when it is undone.
        self.foliage.ensure_covers(self.terrain.size());
        self.foliage_cache.mark_all();
    }

    /// Before undo or redo: drop any preview or half-built ramp, so the
    /// history only ever swaps the real terrain.
    pub(crate) fn clear_unfinished(&mut self) {
        self.ramp_start = None;
        self.end_plant_stroke();
        if self.preview.is_some() {
            self.cancel_preview();
        }
        self.fx.preview = None;
        self.cancel_model_op();
        self.finish_model_drag();
        self.models.knife.clear();
    }

    /// Change mode. Only the Tool shelf and Inspector contents change.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        // The opening "Ready. ... fly around" hint only fits modes with a 3D view.
        if self.message.starts_with("Ready.") {
            self.message = format!("{}: {}", mode.label(), mode.help());
        }
        if !mode.tools().contains(&self.tool) {
            // Paint and Scatter opens ready to paint, since its Inspector
            // shows the paint brush; other modes start by looking around.
            self.tool = if mode == Mode::PaintScatter {
                Tool::Paint
            } else {
                Tool::Look
            };
        }
    }

    pub fn frame_terrain(&mut self) {
        frame_camera(&mut self.camera, &self.terrain);
        self.message = "Moved the camera to show the whole terrain.".into();
    }

    /// The note written when TerraForge closes.
    pub(crate) fn left_off_now(&self) -> LeftOff {
        LeftOff {
            mode: self.mode,
            // A Show me how walk is about the scene open now, so it isn't kept.
            guide: self.guide.clone().filter(|g| g.fix.is_none()),
            recent: self
                .history
                .recent()
                .take(left_off::RECENT_COUNT)
                .map(String::from)
                .collect(),
            note: self.left_off_saved.note.clone(),
            scene: self.project.path.clone(),
            unsaved: self
                .has_unsaved_changes()
                .then(|| self.project.autosave_path()),
        }
    }

    pub fn undo(&mut self) {
        self.clear_unfinished();
        self.history_step(true);
    }

    pub fn redo(&mut self) {
        self.clear_unfinished();
        self.history_step(false);
    }

    /// One undo (`back`) or redo step over every part of the project.
    fn history_step(&mut self, back: bool) {
        // Play runs on a copy taken when it started; undoing under it would
        // leave the Inspector and the running game disagreeing.
        if self.playing() {
            self.message = format!(
                "Stop play first (F5 or Esc): {} changes the scene, and play runs on a copy of it.",
                if back { "Undo" } else { "Redo" }
            );
            return;
        }
        // Typing or a drag still under way becomes its own step first.
        self.flush_material_edits();
        self.flush_logic_edits();
        self.flush_terrain_graph_edits();
        self.flush_texture_edits();
        self.flush_paint_edits();
        self.end_row_edit();
        self.flush_model_edits();
        let mut doc = std::mem::take(&mut self.chars.doc);
        let mut view = self.chars.view();
        let parts = SceneParts {
            heights: &mut self.terrain,
            paint: &mut self.paint,
            objects: &mut self.scatter.placements,
            pools: &mut self.scatter.pools,
            characters: &mut doc,
            character_view: &mut view,
            weather: &mut self.weather,
            look: &mut self.look,
            budgets: &mut self.perf.budgets,
            build: &mut self.build.settings,
            player: &mut self.play.player,
            plants: &mut self.foliage,
            plant_tiles: &mut self.foliage_cache,
            materials: &mut self.materials.library,
            library: &mut self.lib.catalog,
            textures: &mut self.textures.library,
            material_uses: &mut self.materials.uses.map,
            selection: &mut self.selection,
            clipboard: &mut self.clipboard,
            effect: &mut self.fx.effect,
            timeline: &mut self.tl.seq,
            water: &mut self.water.doc,
            models: &mut self.models.doc,
            painting: &mut self.texpaint.doc,
            physics: &mut self.physics.by_key,
            logic: &mut self.logic.behaviours,
            controls: &mut self.logic.controls,
            layers: &mut self.logic.layers,
            ui: &mut self.game_ui.doc,
            biomes: &mut self.biomes,
            sound: &mut self.sound.doc,
            terrain_graph: &mut self.terrain_graph.doc,
        };
        let done = if back {
            self.history.undo(parts)
        } else {
            self.history.redo(parts)
        };
        let Some((label, changed)) = done else {
            self.chars.doc = doc;
            self.message = if back {
                "Nothing to undo."
            } else {
                "Nothing to redo."
            }
            .into();
            return;
        };
        if changed.character_view {
            self.chars.set_view(view);
        }
        if changed.characters {
            self.restore_characters(doc);
        } else {
            self.chars.doc = doc;
        }
        self.after_history_step(changed);
        let verb = if back { "Undid" } else { "Redid" };
        self.message = format!("{verb}: {label}.");
    }

    /// The terrain changed only in `area` (`paint`: its paint did): send
    /// those chunks again and refresh the plants there.
    pub(crate) fn terrain_changed_in(&mut self, area: crate::terrain_tools::Area, paint: bool) {
        self.terrain_view.mark_area(area, paint);
        let (x0, z0, x1, z1) = area;
        let step = self.terrain.spacing();
        let lo = tf_core::glam::Vec2::new(x0 as f32, z0 as f32) * step;
        let hi = tf_core::glam::Vec2::new(x1 as f32, z1 as f32) * step;
        self.foliage_cache.mark_rect(lo - step, hi + step);
    }

    pub(crate) fn after_history_step(&mut self, changed: Changed) {
        if changed.paint {
            // Undoing Copy layer takes away the layer the brush paints with.
            self.keep_paint_layer_in_range();
        }
        if changed.heights || changed.paint {
            match changed.terrain_area {
                Some(a) => self.terrain_changed_in(a, changed.paint),
                None => self.terrain_changed_shape(),
            }
        }
        if changed.heights || changed.objects {
            // Objects sit on the ground, so new heights move them too.
            self.scatter.objects_dirty = true;
        }
        if changed.pools {
            let n = self.scatter.pools.len();
            self.scatter.active_pool = self.scatter.active_pool.min(n.saturating_sub(1));
        }
        if changed.models {
            self.models.reset_after_history();
            // Bone picks are undone with the models (decision Q1).
            self.chars.selected_bone = self.models.doc.picked_bone;
        }
        if changed.clipboard && self.clipboard.is_none() {
            self.select.pasting = false;
        }
        if changed.effect {
            self.effect_restored();
        }
        // Weather is already in the history, so don't record it a second time.
        self.weather_committed = self.weather;
        self.look_committed = self.look.clone();
        if changed.budgets {
            self.perf.after_undo();
        }
        if changed.build {
            self.build.after_undo();
        }
        if changed.look {
            self.look_before = false;
        }
        if changed.logic {
            self.logic.after_undo();
        }
        if changed.terrain_graph {
            self.terrain_graph.after_undo();
        }
        if changed.ui {
            self.game_ui.after_undo();
        }
        if changed.materials {
            self.materials.after_undo();
        }
        if changed.library {
            self.lib.after_undo();
        }
        if changed.textures {
            self.textures.after_undo();
        }
        if changed.painting {
            self.texpaint.after_history();
        }
        if changed.materials || changed.textures {
            self.texpaint.library_changed();
        }
        if changed.timeline {
            self.timeline_restored();
        }
        if changed.material_uses
            && let Err(e) = self.materials.uses.after_undo()
        {
            self.notices.push(e);
        }
        if changed.water || changed.heights {
            // Lakes refill over new ground.
            self.water.after_history_step();
        }
        if changed.biomes {
            self.biomes.after_history_step();
        }
        if let SceneItem::Water(id) = self.selected
            && self.water.doc.get(id).is_none()
        {
            self.selected = SceneItem::Terrain;
        }
        if changed.sound {
            self.sound.after_history_step();
            // Not a Model mode edit, so keep the model doc's record in step.
            let doc = &self.sound.doc;
            self.models
                .doc
                .picked_sounds
                .retain(|id| doc.source(*id).is_some());
            self.models
                .committed
                .picked_sounds
                .retain(|id| doc.source(*id).is_some());
        }
    }

    /// Save every plant for Unity: meshes, places and sway numbers.
    pub fn export_plants(&mut self) {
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
            Err(e) => {
                let text = format!("Could not save {}: {e}", path.display());
                self.notices.push(text.clone());
                text
            }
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
        self.history.push(label, Snapshot::plants(diff));
    }

    /// Write the weather to `exports/weather.json`.
    pub fn export_weather(&mut self) {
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
    pub fn load_weather(&mut self, path: &std::path::Path) {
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

    /// Record a look change in the history once the mouse is let go, so one
    /// slider drag is one undo step.
    fn commit_look_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(label) = self.look.describe_change(&self.look_committed) {
            let before = std::mem::replace(&mut self.look_committed, self.look.clone());
            self.history.push(label.clone(), Snapshot::look(before));
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// The look the view draws this frame: Before shows none, a hovered
    /// ready-made look shows as a preview.
    pub fn shown_look(&self) -> LookSettings {
        if let Some(p) = self.look_hover {
            return p.settings();
        }
        if self.look_before {
            return LookPreset::Natural.settings();
        }
        self.look.clone()
    }

    /// Write the look to `exports/look.json`.
    pub fn export_look(&mut self) {
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let path = dir.join("look.json");
        let text = tf_look::look_json(&self.look);
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text));
        self.message = match result {
            Ok(()) => format!(
                "Saved {}. In Unity, add a TerraForge Look to the scene and load it there.",
                path.display()
            ),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// Replace the look with a `look.json` file, as one undo step.
    pub fn load_look(&mut self, path: &std::path::Path) {
        let loaded = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| tf_look::from_look_json(&t));
        match loaded {
            Ok(l) => {
                self.history
                    .push("Loaded a look", Snapshot::look(self.look.clone()));
                self.look = l.clone();
                self.look_committed = l;
                self.message = "Loaded the look. Ctrl+Z undoes it.".into();
            }
            Err(e) => self.message = format!("Could not read {}: {e}", path.display()),
        }
    }

    pub fn look_section(&mut self, ui: &mut egui::Ui) {
        let out = crate::look_ui::look_panel(ui, &mut self.look, &mut self.look_before);
        self.look_hover = out.hovered;
    }

    /// Model files dropped onto the window. (Heightmap files are picked up
    /// in handle_shortcuts.) In Model mode each is brought in there. In
    /// Characters mode, or for .fbx and .obj, the model becomes the
    /// character; otherwise .glb and .gltf files go into the Library's
    /// "My models".
    fn handle_dropped_models(&mut self, ctx: &egui::Context) {
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        tf_anim::import::EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())
                    })
                })
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        if self.mode == Mode::Model {
            // Each file is brought in on its own, in drop order (P12).
            for path in &dropped {
                self.bring_in_model(path, false);
            }
            return;
        }
        let (library, characters): (Vec<_>, Vec<_>) = dropped
            .into_iter()
            .partition(|p| self.mode != Mode::Characters && crate::scatter::is_model(p));
        if let Some(path) = characters.first() {
            self.import_model(path);
        }
        if !library.is_empty() {
            self.add_dropped_models(library);
        }
    }

    /// The node material the character uses, if any.
    pub fn character_material(&self, ch: &tf_anim::Character) -> Option<tf_material::Material> {
        self.materials
            .uses
            .material_for(
                &self.materials.library,
                &crate::material_uses::character_key(&ch.name),
            )
            .map(|e| e.material.clone())
    }

    /// Write the character as a .glb file that Unity can read.
    pub fn export_character(&mut self) {
        let Some(ch) = self.chars.doc.character.clone() else {
            self.message = "There is no character to export yet.".into();
            return;
        };
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let pose = self.chars.doc.pose.as_ref();
        let material = self.character_material(&ch);
        let (bytes, material_problems) =
            character_glb(&ch, pose, material.as_ref(), &dir.join("materials"));
        let file: String = ch
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("{file}.glb"));
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &bytes));
        self.message = match result {
            Ok(()) => {
                let mut text = format!(
                    "Saved {}. In Unity, add the glTFast package, then drag the file into Assets.",
                    path.display()
                );
                if let Some(m) = &material {
                    text.push_str(&format!(
                        " Its material {} is in exports/materials/{}: drag that folder in too and put it on the model.",
                        m.name,
                        tf_material::material::file_stem(&m.name)
                    ));
                }
                self.notices.extend(material_problems);
                text
            }
            Err(e) => {
                let text = format!("Could not save {}: {e}", path.display());
                self.notices.push(text.clone());
                text
            }
        };
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        // While playing only play's own keys work, so nothing is edited.
        if self.play_shortcuts(ctx) {
            return;
        }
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
        // Scene files. These work even while typing in a field.
        let save_as = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        let open = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        let new = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
        let (sa, s, o, n) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&save_as),
                i.consume_shortcut(&save),
                i.consume_shortcut(&open),
                i.consume_shortcut(&new),
            )
        });
        if sa {
            self.save_scene_as();
        } else if s {
            self.save_scene();
        }
        if o {
            self.open_scene_dialog();
        }
        if n {
            self.new_scene();
        }
        // Sound in the editor on or off.
        let sound_key = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::M);
        if ctx.input_mut(|i| i.consume_shortcut(&sound_key)) {
            self.toggle_editor_sound();
        }
        // F1 Glossary, F11 Focus mode, Ctrl+/ Keyboard shortcuts (help/mod.rs).
        self.help_shortcuts(ctx);
        if self.mode == Mode::Model {
            self.model_shortcuts(ctx);
        } else if self.mode == Mode::Logic {
            self.logic_shortcuts(ctx);
        } else if self.terrain_graph_shown() {
            // Copy, paste and delete of Terrain graph steps.
            self.terrain_graph_shortcuts(ctx);
        } else if self.mode == Mode::GameUi {
            self.game_ui_shortcuts(ctx);
        } else if self.mode == Mode::Characters && self.clip_shortcuts(ctx) {
            // Copy, paste and delete of clip keys.
        } else if self.mode != Mode::Materials {
            // Copy and paste of scene things; the material graph has its own keys.
            self.select_shortcuts(ctx);
        } else {
            // Copy and paste of nodes, materials and textures.
            self.graph_shortcuts(ctx);
        }

        if self.mode == Mode::Materials {
            // Pictures go to the material; the terrain keys below do not apply.
            if self.textures.open {
                self.texture_dropped_files(ctx);
            } else {
                self.material_dropped_files(ctx);
            }
            return;
        }
        if let Some(path) = crate::terrain_tools::dropped_heightmap(ctx) {
            self.import_heightmap_file(&path);
        }
        // Enter applies a preview; Esc cancels it or a half-built ramp.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.ramp_start.is_some() {
                self.cancel_ramp();
            } else if self.chars.preview.is_some() {
                self.cancel_character_preview();
            } else if self.fx.preview.is_some() {
                self.cancel_effect_preview();
            } else {
                self.cancel_preview();
            }
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if self.preview.as_ref().is_some_and(|p| !p.from_ramp) {
                self.apply_preview();
            } else if self.chars.preview.is_some() {
                self.apply_character_preview();
            } else if self.fx.preview.is_some() {
                self.apply_effect_preview(false);
            }
        }

        if ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.secondary_down()) {
            return; // typing in a field, or flying with WASD
        }
        ctx.input(|i| {
            if i.key_pressed(Key::Num1) {
                self.tool = Tool::Look;
            }
            for (key, name) in [
                (Key::Num2, "2"),
                (Key::Num3, "3"),
                (Key::Num4, "4"),
                (Key::Num5, "5"),
                (Key::Num6, "6"),
                (Key::Num7, "7"),
            ] {
                if !i.key_pressed(key) {
                    continue;
                }
                if let Some(tool) = self.mode.tool_for_key(name) {
                    self.tool = tool;
                } else {
                    // Say where the tools on this key are.
                    let elsewhere: Vec<String> = Mode::ALL
                        .iter()
                        .flat_map(|m| m.tools().iter().map(move |t| (*m, *t)))
                        .filter(|(_, t)| t.key() == name)
                        .map(|(m, t)| format!("{} is in {} mode", t.label(), m.label()))
                        .collect();
                    self.message = format!("{}.", elsewhere.join(", and "));
                }
            }
            if self.tool == Tool::PaintTexture {
                let r = &mut self.texpaint.brush.radius;
                if i.key_pressed(Key::OpenBracket) {
                    *r = (*r / 1.2).max(0.002);
                }
                if i.key_pressed(Key::CloseBracket) {
                    *r = (*r * 1.2).min(5.0);
                }
                return;
            }
            let (radius, max) = match self.tool {
                Tool::Paint => (&mut self.paint_brush.radius, 128.0),
                Tool::Scatter | Tool::Erase => (&mut self.scatter.brush.radius, 128.0),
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
        if self.tool != Tool::Sculpt {
            self.cancel_ramp();
        }
        if self.mode == Mode::Model
            && ctx.input(|i| i.key_pressed(Key::F2))
            && let Some(crate::things::Thing::Model(id)) = self.active_thing()
            && let Some(m) = self.models.doc.list.get(id)
        {
            self.models.groups_view.renaming_model = Some((id, m.name.clone()));
        }
        if ctx.input(|i| i.key_pressed(Key::F)) {
            if self.mode == Mode::Effects {
                self.frame_effect();
            } else if self.mode == Mode::Model {
                // The player, an object or a sound: frame it; models as before.
                match self.active_thing() {
                    Some(t) if !matches!(t, crate::things::Thing::Model(_)) => self.frame_thing(t),
                    _ => self.frame_models(),
                }
            } else if self.mode == Mode::Characters && self.chars.doc.character.is_some() {
                self.frame_character();
            } else {
                self.frame_terrain();
            }
        }
        if self.mode == Mode::Characters
            && matches!(self.tool, Tool::Pose | Tool::Markers)
            && self.chars.drag.is_none()
            && ctx.input(|i| i.key_pressed(Key::X) && i.modifiers.is_none())
        {
            self.toggle_handle_space();
        }
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            match self.mode {
                Mode::Characters => self.toggle_playing(),
                Mode::Effects => self.toggle_effect_playing(),
                Mode::Sound => self.toggle_maker_playing(),
                _ => {}
            }
        }
        if self.mode == Mode::Animate {
            self.timeline_keys(ctx);
        }
    }

    /// Animate mode keys: Space plays, arrows step a frame, Home and End
    /// jump, K keys the camera, Delete removes what is picked, Q W E R T
    /// pick the tools as in Unity, X and Z swap where the handles point
    /// and sit.
    fn timeline_keys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let pressed = |k| ctx.input(|i| i.key_pressed(k));
        let plain = |k| ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none());
        // Esc, X, Y and Z belong to a running drag.
        if self.models.drag.is_none() {
            for (key, tool) in [
                (Key::Q, Tool::Select),
                (Key::W, Tool::Move),
                (Key::E, Tool::Turn),
                (Key::R, Tool::Resize),
                (Key::T, Tool::Transform),
            ] {
                if plain(key) {
                    self.tool = tool;
                }
            }
            if plain(Key::G) {
                self.message = crate::things::OLD_MOVE_KEY.into();
            }
            if plain(Key::X) {
                self.toggle_handle_space();
            }
            if plain(Key::Z) {
                self.toggle_handle_place();
            }
        }
        if pressed(Key::Space) {
            self.toggle_play();
        }
        if pressed(Key::ArrowLeft) {
            self.step_frames(-1);
        }
        if pressed(Key::ArrowRight) {
            self.step_frames(1);
        }
        if pressed(Key::Home) {
            self.seek(0.0);
        }
        if pressed(Key::End) {
            self.seek(self.tl.seq.length);
        }
        if pressed(Key::K) {
            match self.focus_camera() {
                Some(id) => self.key_camera(id),
                None => {
                    self.message =
                        "There is no camera track to key. Add one in the Inspector.".into()
                }
            }
        }
        if pressed(Key::Delete) && self.tl.picked.is_some() {
            self.remove_picked();
        }
    }

    pub fn weather_section(&mut self, ui: &mut egui::Ui) {
        crate::weather_ui::sky_and_weather_panel(ui, &mut self.weather);
        self.weather_sound_section(ui);
    }
}

impl eframe::App for EditorApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if self.mode == Mode::Model && crate::modeling::take_tab(ctx, raw_input) {
            self.models.tab_pressed = true;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.game.is_some() {
            // A built game: only the game, never the editor.
            self.game_frame(ui, frame);
            return;
        }
        match self.theme_watch.poll() {
            Some(Ok(())) => self.applied_settings = None,
            Some(Err(problem)) => self.notices.push(problem),
            None => {}
        }
        if self.applied_settings.as_ref() != Some(&self.settings) {
            theme::apply(ui.ctx(), &self.settings, &self.theme_watch.file);
            self.applied_settings = Some(self.settings.clone());
        }
        // The Look panel sets this again while a look is under the mouse.
        self.look_hover = None;
        self.help.take_hovered_terms(ui.ctx());
        self.handle_shortcuts(ui.ctx());
        self.updater.poll(ui.ctx());
        if let Some(version) = self.updater.found_at_start.take() {
            self.notices.push(format!(
                "TerraForge {version} is ready to install: Settings > Updates."
            ));
        }
        self.handle_dropped_scene(ui.ctx());
        self.handle_dropped_prefabs(ui.ctx());
        self.handle_dropped_models(ui.ctx());

        self.poll_scripts(ui.ctx());
        self.live_link_frame(ui.ctx());
        // Boxes and buttons follow renamed screens, buttons and objects.
        self.follow_links();
        self.spot_begin(ui.ctx());
        self.layout(ui, frame);
        self.spot_paint(ui.ctx());
        self.trust_window(ui.ctx());
        self.commit_weather_change(ui.ctx());
        self.commit_look_change(ui.ctx());
        self.commit_effect_change(ui.ctx());
        self.commit_material_edits(ui.ctx());
        self.commit_logic_edits(ui.ctx());
        self.commit_terrain_graph_edits(ui.ctx());
        self.commit_game_ui_edits(ui.ctx());
        self.commit_library_change(ui.ctx());
        self.commit_texture_edits(ui.ctx());
        self.commit_water_change(ui.ctx());
        self.commit_model_edits(ui.ctx());
        self.commit_paint_edits(ui.ctx());
        self.commit_sound_change(ui.ctx());
        self.commit_build_change(ui.ctx());
        self.poll_build(ui.ctx());
        self.maker_live_preview(ui.ctx());
        self.sound_frame();
        self.guide_tick();
        self.autosave_tick(ui.ctx());
        self.update_title(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.game.is_some() {
            // A game keeps nothing of the editor's.
            return;
        }
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
        eframe::set_value(storage, LEFT_OFF_KEY, &self.left_off_now());
        eframe::set_value(storage, LAYOUT_KEY, &self.layout_state);
        eframe::set_value(storage, UNITY_PROJECT_KEY, &self.lib.unity_project);
    }

    /// Closing keeps unsaved changes in the autosave, and "Where you left
    /// off" offers to open them next time.
    fn on_exit(&mut self) {
        if self.game.is_some() {
            return;
        }
        self.flush_material_edits();
        self.flush_texture_edits();
        self.flush_paint_edits();
        self.autosave_now();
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

pub fn hilly_terrain(points: usize) -> Heightmap {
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
    let name = ui.label(label);
    // Screen readers name the slider by the label above it.
    ui.add(slider).labelled_by(name.id)
}

/// The character as a .glb file. With a node `material`, its points are cut
/// apart the same way the 3D view does, so each side of the box projection
/// gets texture positions of its own, the model's material is named after
/// it, and the material's Unity files go into `materials_dir`. Returns the
/// file and problems with the material that did not stop the export.
pub fn character_glb(
    ch: &tf_anim::Character,
    pose: Option<&tf_anim::Pose>,
    material: Option<&tf_material::Material>,
    materials_dir: &std::path::Path,
) -> (Vec<u8>, Vec<String>) {
    let Some(m) = material else {
        return (tf_anim::export::to_glb(ch, pose), Vec::new());
    };
    let rest: Vec<[f32; 3]> = ch.mesh.positions.iter().map(|p| p.to_array()).collect();
    let unwrap = tf_material::box_unwrap(&rest, &ch.mesh.indices);
    let cut = tf_anim::export::with_points_cut(ch, &unwrap.source, &unwrap.indices);
    let extras = tf_anim::export::GlbExtras {
        uvs: Some(&unwrap.uvs),
        material: Some((
            m.name.clone(),
            serde_json::json!({
                "terraforge_material": tf_material::material::file_stem(&m.name),
                "unity_shader": tf_material::urp::shader_name(m),
            }),
        )),
    };
    let problems = match tf_material::export::export_unity(m, materials_dir) {
        Ok(report) => report
            .problems
            .iter()
            .map(|p| format!("{}: {p}", m.name))
            .collect(),
        Err(e) => vec![format!("{}: {e}", m.name)],
    };
    (tf_anim::export::to_glb_with(&cut, pose, &extras), problems)
}
