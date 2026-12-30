//! The Library drawer of placeable objects and the scatter brush that paints
//! them onto the terrain. The brush logic lives in `tf_scatter` and the
//! objects in `tf_assets`; this file is the editor side: panels, mouse
//! input, previews and sending objects to the renderer.

use crate::app::{EditorApp, Tool};
use crate::help::Note;
use crate::history::Snapshot;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText, Sense};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tf_assets::{AssetId, Category, Library};
use tf_core::glam::Vec2;
use tf_render::{InstanceData, ViewportRenderer, wgpu};
use tf_scatter::{Instance, ObjectMode, Placements, Pool, ScatterBrush, SizeMode};

/// Folder (next to where TerraForge starts) whose `.glb` files are loaded on start.
pub const MODELS_DIR: &str = "models";
const THUMB_PIXELS: usize = 128;
const TILE: egui::Vec2 = egui::vec2(74.0, 90.0);
/// Preview colours, linear RGB plus opacity. Accent blue for "will be placed",
/// warning amber for "will be removed". The status bar says the same in words.
const PLACE_TINT: [f32; 4] = [0.16, 0.39, 0.72, 0.5];
const ERASE_TINT: [f32; 4] = [0.75, 0.49, 0.14, 0.6];

/// Which objects the eraser removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraseFilter {
    Any,
    /// Only the objects the scatter brush is set to place.
    ThisBrush,
}

/// What the next click would do. Worked out every frame for the preview.
#[derive(Clone, Debug, Default)]
pub enum Preview {
    #[default]
    None,
    Place(Vec<Instance>),
    /// Indexes into the placements.
    Erase(Vec<usize>),
}

/// A scatter or erase stroke in progress: from mouse press to release.
pub struct ScatterStroke {
    before: Placements,
    erase: bool,
    last_dab: Option<Vec2>,
    added: Vec<Instance>,
    removed: Vec<Instance>,
}

pub struct Scatter {
    pub library: Library,
    pub placements: Placements,
    pub brush: ScatterBrush,
    pub object_mode: ObjectMode,
    /// Objects highlighted in the drawer, in the order they were picked.
    /// The last one is the one "One object" places.
    pub highlighted: Vec<AssetId>,
    pub pools: Vec<Pool>,
    pub active_pool: usize,
    pub erase_filter: EraseFilter,
    /// Seed for the next dab. The preview uses it too, so it matches the click.
    pub seed: u64,
    pub stroke: Option<ScatterStroke>,
    pub preview: Preview,
    /// Placements changed: the renderer needs them again.
    pub objects_dirty: bool,
    /// Objects the Timeline shows somewhere else (Animate mode and render
    /// out). Only the view uses these; the placements stay as they are.
    pub timeline_moves: Vec<Instance>,
    /// Objects hidden with their eye or their group's: left out of the 3D
    /// view while editing (not of Play or exports). Kept in step by `EditorApp::sync_group_hiding`.
    pub hidden_by_groups: std::collections::BTreeSet<u64>,
    /// While playing: where moving copies are now, by id. Not saved.
    pub play_poses: Option<HashMap<u64, (tf_play::Pose, f32)>>,
    /// While playing: copies game rules made, as (the placed object copied,
    /// where it is, size, Set colour's tint or none). Not saved.
    pub play_copies: Vec<(u64, tf_play::Pose, f32, Option<[f32; 3]>)>,
    /// While playing: Set colour's tints on placed objects, by id. Not saved.
    pub play_tints: HashMap<u64, [f32; 3]>,
    /// Object meshes the renderer has not received yet.
    pending_meshes: Vec<AssetId>,
    thumbnails: HashMap<AssetId, egui::TextureHandle>,
}

impl Scatter {
    /// Built-in objects, plus every `.glb` / `.gltf` in the models folder.
    /// Returns the drawer and a line for the status bar if any model failed.
    pub fn new() -> (Self, Option<String>) {
        let library = Library::with_builtins();
        let pine = library.by_key("builtin:pine_tree").map(|a| a.id);
        let pools = starter_pools(&library);
        let mut scatter = Self {
            pending_meshes: library.iter().map(|a| a.id).collect(),
            library,
            placements: Placements::default(),
            hidden_by_groups: Default::default(),
            brush: ScatterBrush::default(),
            object_mode: ObjectMode::One,
            highlighted: pine.into_iter().collect(),
            pools,
            active_pool: 0,
            erase_filter: EraseFilter::Any,
            seed: 1,
            stroke: None,
            preview: Preview::None,
            objects_dirty: true,
            timeline_moves: Vec::new(),
            play_poses: None,
            play_copies: Vec::new(),
            play_tints: HashMap::new(),
            thumbnails: HashMap::new(),
        };
        let problem = scatter.load_models_folder();
        (scatter, problem)
    }

    pub fn models_dir() -> PathBuf {
        std::env::current_dir().unwrap_or_default().join(MODELS_DIR)
    }

    /// Load every model in the models folder. Returns a message if any failed.
    pub fn load_models_folder(&mut self) -> Option<String> {
        let entries = std::fs::read_dir(Self::models_dir()).ok()?;
        let mut failed = Vec::new();
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| is_model(p))
            .collect();
        paths.sort();
        for path in paths {
            if let Err(e) = self.import(&path) {
                failed.push(e);
            }
        }
        (!failed.is_empty()).then(|| failed.join(" "))
    }

    /// Add one model file to "My models".
    pub fn import(&mut self, path: &Path) -> Result<AssetId, String> {
        let id = self.library.import_file(path).map_err(|e| {
            format!(
                "Could not add {}: {e}.",
                path.file_name().unwrap_or_default().to_string_lossy()
            )
        })?;
        self.pending_meshes.push(id);
        self.thumbnails.remove(&id);
        Ok(id)
    }

    /// An object's mesh changed (clean-up applied or taken off): send it to
    /// the 3D view again and make a new picture.
    pub fn mesh_changed(&mut self, id: AssetId) {
        self.pending_meshes.push(id);
        self.thumbnails.remove(&id);
        self.objects_dirty = true;
    }

    /// The object "One object" places: the last one picked.
    pub fn current(&self) -> Option<AssetId> {
        self.highlighted.last().copied()
    }

    /// (object, weight) pairs for the brush, from the object setting.
    pub fn choices(&self) -> Vec<(u32, f32)> {
        match self.object_mode {
            ObjectMode::One => self.current().map(|id| (id.0, 1.0)).into_iter().collect(),
            ObjectMode::Random => self.highlighted.iter().map(|id| (id.0, 1.0)).collect(),
            ObjectMode::Pool => self
                .pools
                .get(self.active_pool)
                .map(Pool::choices)
                .unwrap_or_default(),
        }
    }

    /// One line saying what the brush will place, so nothing has to be remembered.
    pub fn choice_summary(&self) -> String {
        let names = |ids: &mut dyn Iterator<Item = u32>| {
            ids.map(|id| self.library.name(AssetId(id)).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self.object_mode {
            ObjectMode::One => match self.current() {
                Some(id) => format!("Places: {}.", self.library.name(id)),
                None => "Pick an object in the Library below.".into(),
            },
            ObjectMode::Random => match self.highlighted.len() {
                0 => "Highlight objects in the Library below (Ctrl+click adds more).".into(),
                1 => format!(
                    "Places: {}. Ctrl+click more objects in the Library to mix them.",
                    self.library.name(self.highlighted[0])
                ),
                _ => format!(
                    "Places one of: {}, each equally likely.",
                    names(&mut self.highlighted.iter().map(|id| id.0))
                ),
            },
            ObjectMode::Pool => match self.pools.get(self.active_pool) {
                Some(pool) if pool.choices().iter().any(|(_, w)| *w > 0.0) => {
                    let parts: Vec<String> = pool
                        .entries
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            format!(
                                "{} {:.0}%",
                                self.library.name(AssetId(e.object)),
                                pool.percent(i)
                            )
                        })
                        .collect();
                    format!("Places from \"{}\": {}.", pool.name, parts.join(", "))
                }
                Some(pool) => format!(
                    "The pool \"{}\" is empty. Add objects to it below.",
                    pool.name
                ),
                None => "Make a pool below.".into(),
            },
        }
    }

    /// "Pine tree 80, Bush 40" for history lines and messages.
    fn describe(&self, items: &[Instance]) -> String {
        let counts = Placements::counts(items);
        let mut parts: Vec<String> = counts
            .iter()
            .take(3)
            .map(|(o, n)| format!("{} {n}", self.library.name(AssetId(*o))))
            .collect();
        if counts.len() > 3 {
            parts.push("and others".into());
        }
        parts.join(", ")
    }

    /// The erase filter as a list for `Placements`, or None for any object.
    fn erase_only(&self) -> Option<Vec<u32>> {
        match self.erase_filter {
            EraseFilter::Any => None,
            EraseFilter::ThisBrush => Some(self.choices().into_iter().map(|(o, _)| o).collect()),
        }
    }

    /// The line the status bar shows for the scatter tools.
    pub fn status_line(&self) -> Option<String> {
        if self.stroke.is_some() {
            return None;
        }
        Some(match &self.preview {
            Preview::None => return None,
            Preview::Place(p) if p.is_empty() => {
                if self.choices().is_empty() {
                    "Nothing to place yet: pick an object in the Library.".into()
                } else {
                    "This spot is already full at this density. Raise Density or move the brush."
                        .into()
                }
            }
            Preview::Place(p) => format!(
                "Click to place {} object{} (shown in blue). You can undo this.",
                p.len(),
                plural(p.len())
            ),
            Preview::Erase(e) if e.is_empty() => "No objects to remove here.".into(),
            Preview::Erase(e) => format!(
                "Click to remove {} object{} (shown in amber). You can undo this.",
                e.len(),
                plural(e.len())
            ),
        })
    }

    fn thumbnail(&mut self, ctx: &egui::Context, id: AssetId) -> Option<egui::TextureId> {
        if let Some(t) = self.thumbnails.get(&id) {
            return Some(t.id());
        }
        let asset = self.library.get(id)?;
        let thumb = tf_assets::render_thumbnail(&asset.mesh, THUMB_PIXELS);
        let image = egui::ColorImage::from_rgba_unmultiplied([thumb.size, thumb.size], &thumb.rgba);
        let handle = ctx.load_texture(
            format!("thumb {}", asset.key),
            image,
            egui::TextureOptions::LINEAR,
        );
        let tex = handle.id();
        self.thumbnails.insert(id, handle);
        Some(tex)
    }

    /// Send object meshes, placed objects and preview ghosts to the renderer.
    /// `terrain_moved`: the ground changed shape this frame, so objects must follow.
    pub fn upload(
        &mut self,
        renderer: &mut ViewportRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain: &tf_terrain::Heightmap,
        terrain_moved: bool,
    ) {
        let s = self;
        for id in std::mem::take(&mut s.pending_meshes) {
            if let Some(asset) = s.library.get(id) {
                renderer.set_object_mesh(device, id.0, &asset.mesh);
            }
        }
        if s.objects_dirty || (terrain_moved && !s.placements.is_empty()) {
            s.objects_dirty = false;
            let moves = &s.timeline_moves;
            let hidden = &s.hidden_by_groups;
            let playing = s.play_poses.is_some();
            let shown = s
                .placements
                .iter()
                .filter(|i| playing || !hidden.contains(&i.id))
                .map(|i| moves.iter().find(|m| m.id == i.id).unwrap_or(i));
            let batches = match &s.play_poses {
                Some(poses) => play_batch(shown, terrain, poses, &s.play_copies, &s.play_tints),
                None => batch(shown, terrain, [0.0; 4]),
            };
            renderer.set_objects(device, queue, &batches);
        }
        let ghosts = match &s.preview {
            Preview::None => Vec::new(),
            Preview::Place(p) => batch(p.iter(), terrain, PLACE_TINT),
            Preview::Erase(idx) => {
                let all = s.placements.as_slice();
                batch(idx.iter().filter_map(|&i| all.get(i)), terrain, ERASE_TINT)
            }
        };
        renderer.set_ghosts(device, queue, &ghosts);
    }
}

impl EditorApp {
    /// Settings for the Scatter objects and Erase objects tools.
    pub fn scatter_options(&mut self, ui: &mut egui::Ui) {
        let erase_tool = self.tool == Tool::Erase;
        let s = &mut self.scatter;

        // What you need right now: the brush.
        ui_kit::heading(ui, Kind::Shape, "Brush");
        labeled(
            ui,
            "Brush size (m)",
            egui::Slider::new(&mut s.brush.radius, 1.0..=128.0)
                .logarithmic(true)
                .suffix(" m"),
        )
        .note("Brush size\nDistance from the centre of the circle to its edge. Keys: [ and ]");
        if erase_tool {
            ui.label(RichText::new("Erase which objects").strong());
            ui.selectable_value(&mut s.erase_filter, EraseFilter::Any, "Any object")
                .note("Any object\nRemoves every object under the circle.");
            ui.selectable_value(
                &mut s.erase_filter,
                EraseFilter::ThisBrush,
                "Only what the scatter brush places",
            )
            .note(format!(
                "Only what the scatter brush places\nRemoves only the objects set in the Scatter objects tool. Now: {}",
                s.choice_summary()
            ));
            ui.label(RichText::new("Hold Shift to paint objects instead.").small());
            return;
        }
        labeled(
            ui,
            "Density (per 100 m²)",
            egui::Slider::new(&mut s.brush.density, 0.1..=200.0).logarithmic(true),
        )
        .note("Density\nHow many objects to aim for in each 10 by 10 m patch. Going over a spot again never adds more than this.");
        labeled(
            ui,
            "Space between (m)",
            egui::Slider::new(&mut s.brush.spacing, 0.0..=30.0).suffix(" m"),
        )
        .note(
            "Space between\nThe closest two objects from this brush can stand, centre to centre.",
        );
        ui.label(RichText::new("Hold Shift to erase instead.").small());
        ui.add_space(6.0);

        let sections = Sections::new("scatter").first_open("object");
        let summary = s.choice_summary();
        sections.show(ui, "object", Kind::Parts, "Which object", summary, |ui| {
            ui.label(RichText::new("Which Library object each placement uses.").weak());
            ui.horizontal_wrapped(|ui| {
                for mode in ObjectMode::ALL {
                    let label = match mode {
                        ObjectMode::One => "One",
                        ObjectMode::Random => "Random",
                        ObjectMode::Pool => "From a pool",
                    };
                    ui.selectable_value(&mut s.object_mode, mode, label)
                        .note(format!("{}\n{}", mode.label(), mode.help()));
                }
            });
            ui.label(RichText::new(s.choice_summary()).italics());
            if s.object_mode == ObjectMode::Pool {
                pool_editor(ui, s, &mut self.history, &mut self.message);
            }
        });

        let (lo, hi) = s.brush.size.span();
        let summary = if lo == hi {
            format!("{lo:.2}× its own size")
        } else {
            format!("{lo:.2}× to {hi:.2}× its own size")
        };
        sections.show(ui, "size", Kind::Shape, "Size", summary, |ui| {
            ui.label(
                RichText::new(
                    "How big each object is, as a multiple of its own size: 1 is as made, 2 is twice as big.",
                )
                .weak(),
            );
            ui.horizontal_wrapped(|ui| {
                for mode in SizeMode::ALL {
                    let label = match mode {
                        SizeMode::Fixed => "Fixed",
                        SizeMode::Random => "Random",
                        SizeMode::ClampedRandom => "Clamped random",
                    };
                    ui.selectable_value(&mut s.brush.size.mode, mode, label)
                        .note(format!("{}\n{}", mode.label(), mode.help()));
                }
            });
            ui.label(RichText::new(s.brush.size.mode.help()).italics());
            let size = &mut s.brush.size;
            match size.mode {
                SizeMode::Fixed => {
                    labeled(ui, "Size (× its own size)", times(&mut size.fixed));
                }
                SizeMode::Random => {
                    labeled(ui, "Smallest (× its own size)", times(&mut size.smallest));
                    labeled(ui, "Largest (× its own size)", times(&mut size.largest));
                }
                SizeMode::ClampedRandom => {
                    labeled(ui, "Usual size (× its own size)", times(&mut size.usual))
                        .note("Usual size\nMost objects are close to this size.");
                    let mut pct = size.variation * 100.0;
                    labeled(ui, "Variation (%)", egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %"))
                        .note("Variation\nHow far sizes usually spread from the usual size. 20% means most are within a fifth of it.");
                    size.variation = pct / 100.0;
                    labeled(ui, "Smallest (× its own size)", times(&mut size.smallest))
                        .note("Smallest\nNo object is made smaller than this.");
                    labeled(ui, "Largest (× its own size)", times(&mut size.largest))
                        .note("Largest\nNo object is made bigger than this.");
                }
            }
            if let Some(id) = s.current().filter(|_| s.object_mode == ObjectMode::One) {
                let h = s.library.get(id).map_or(0.0, |a| a.mesh.height());
                let (lo, hi) = s.brush.size.span();
                let text = if lo == hi {
                    format!("{} will be about {:.1} m high.", s.library.name(id), h * lo)
                } else {
                    format!(
                        "{} will be {:.1} to {:.1} m high.",
                        s.library.name(id),
                        h * lo,
                        h * hi
                    )
                };
                ui.label(RichText::new(text).weak());
            }
        });

        let b = &s.brush;
        let mut summary = format!(
            "Lean {:.0} %, up to {:.0}°",
            b.follow_slope * 100.0,
            b.max_slope
        );
        if b.random_turn {
            summary = format!("Random turn, {}", summary.to_lowercase());
        }
        sections.show(ui, "sit", Kind::More, "How they sit on the ground", summary, |ui| {
                ui.checkbox(&mut s.brush.random_turn, "Random turn")
                    .note("Random turn\nTurns each object to face a random direction, so copies look less alike.");
                let mut lean = s.brush.follow_slope * 100.0;
                labeled(ui, "Lean with slope (%)", egui::Slider::new(&mut lean, 0.0..=100.0).suffix(" %"))
                    .note("Lean with slope\n0% stands straight up (trees). 100% sits square to the ground (rocks).");
                s.brush.follow_slope = lean / 100.0;
                labeled(
                    ui,
                    "Steepest ground (°)",
                    egui::Slider::new(&mut s.brush.max_slope, 0.0..=90.0).suffix("°"),
                )
                .note("Steepest ground\nNothing is placed on ground steeper than this. 90° places everywhere.");
                labeled(
                    ui,
                    "Sink into ground (m)",
                    egui::Slider::new(&mut s.brush.sink, -1.0..=3.0).suffix(" m"),
                )
                .note("Sink into ground\nPushes each object down by this much, so it doesn't float on slopes.");
        });
    }

    /// The Library drawer: every placeable object as a picture with its name.
    pub fn library_drawer(&mut self, ui: &mut egui::Ui) {
        self.drawer_tabs(ui);
        if self.prefabs.open {
            return self.prefab_drawer(ui);
        }
        self.sync_library_meshes();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Library").strong()).note(
                "Library\nObjects you can paint into the scene with the Scatter objects tool, or drag onto the ground. Right-click one for more.",
            );
            ui.label(RichText::new(format!("{} objects", self.scatter.library.len())).weak());
        });
        self.library_filter_bar(ui);
        ui.separator();

        let filter = self.lib.filter.category;
        let ids = self.library_shown();
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt("library_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for id in &ids {
                        if let Some(add) = self.object_tile(ui, *id) {
                            clicked = Some((*id, add));
                        }
                    }
                });
                if ids.is_empty() {
                    ui.label(RichText::new("Nothing matches. Press Clear above to see every object.").weak());
                }
                if filter.is_none_or(|c| c == Category::MyModels) {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "Add your own: drag .glb or .gltf files onto this window, or put them in the folder {} and click below.",
                            Scatter::models_dir().display()
                        ))
                        .weak()
                        .small(),
                    );
                    if ui
                        .button("Load the models folder again")
                        .note("Load the models folder again\nAdds new files from the models folder and refreshes changed ones.")
                        .clicked()
                    {
                        let before = self.scatter.library.len();
                        let problem = self.scatter.load_models_folder();
                        let added = self.scatter.library.len() - before;
                        self.message = problem.unwrap_or_else(|| {
                            format!("Models folder loaded: {added} new object{}.", plural(added))
                        });
                    }
                }
            });

        if let Some((id, add)) = clicked {
            self.pick_object(id, add);
        }
    }

    /// One drawer tile. Returns Some(add) when clicked; add is true for Ctrl+click.
    fn object_tile(&mut self, ui: &mut egui::Ui, id: AssetId) -> Option<bool> {
        let tex = self.scatter.thumbnail(ui.ctx(), id);
        let asset = self.scatter.library.get(id)?;
        let selected = self.scatter.highlighted.contains(&id);
        let current = self.scatter.current() == Some(id);
        let favourite = self
            .lib
            .catalog
            .get(&asset.key)
            .is_some_and(|i| i.favourite);
        let (rect, response) = ui.allocate_exact_size(TILE, Sense::click_and_drag());
        // Drag a tile onto the ground to place one.
        response.dnd_set_drag_payload(id);
        if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, selected, &asset.name)
        });
        let visuals = ui.visuals();
        let (fill, stroke) = if selected {
            (visuals.selection.bg_fill, visuals.selection.stroke)
        } else if response.hovered() {
            (
                visuals.widgets.hovered.weak_bg_fill,
                visuals.widgets.hovered.bg_stroke,
            )
        } else {
            (
                visuals.widgets.inactive.weak_bg_fill,
                visuals.widgets.noninteractive.bg_stroke,
            )
        };
        let painter = ui.painter();
        painter.rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
        let image_rect = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.min.y + 33.0),
            egui::vec2(58.0, 58.0),
        );
        if let Some(tex) = tex {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(tex, image_rect, uv, egui::Color32::WHITE);
        }
        let text_color = if selected {
            visuals.selection.stroke.color
        } else {
            visuals.text_color()
        };
        let galley = painter.layout(
            asset.name.clone(),
            egui::FontId::proportional(12.0),
            text_color,
            TILE.x - 6.0,
        );
        let text_pos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.max.y - 26.0);
        painter.galley(text_pos, galley, text_color);
        // A small corner mark on the object "One object" places, so the state
        // is visible and does not rely on colour alone.
        if favourite {
            painter.text(
                egui::pos2(rect.max.x - 5.0, rect.min.y + 3.0),
                egui::Align2::RIGHT_TOP,
                "fav",
                egui::FontId::proportional(12.0),
                text_color,
            );
        }
        if current && self.scatter.highlighted.len() > 1 {
            painter.text(
                rect.min + egui::vec2(5.0, 3.0),
                egui::Align2::LEFT_TOP,
                "last",
                egui::FontId::proportional(10.0),
                text_color,
            );
        }
        let desc = asset.description.clone();
        let name = asset.name.clone();
        let mut sorted = String::new();
        if let Some(info) = self.lib.catalog.get(&asset.key) {
            if favourite {
                sorted.push_str("Favourite. ");
            }
            if !info.folder.is_empty() {
                sorted.push_str(&format!("Folder: {}. ", info.folder));
            }
            if !info.tags.is_empty() {
                sorted.push_str(&format!("Tags: {}. ", info.tags.join(", ")));
            }
            if !sorted.is_empty() {
                sorted.insert(0, '\n');
            }
        }
        let response = response.note(format!(
            "{name}\n{desc}{sorted}\nClick: use only this. Ctrl+click: add it to the highlighted set, or take it out. Drag it onto the ground to place one. Right-click for more."
        ));
        response.context_menu(|ui| self.library_tile_menu(ui, id));
        response
            .clicked()
            .then(|| ui.input(|i| i.modifiers.command || i.modifiers.ctrl))
    }

    /// Click (or Ctrl+click) on a drawer tile.
    pub fn pick_object(&mut self, id: AssetId, add: bool) {
        let s = &mut self.scatter;
        let name = s.library.name(id).to_string();
        if add {
            if let Some(i) = s.highlighted.iter().position(|h| *h == id) {
                s.highlighted.remove(i);
                self.message = format!("Took {name} out of the highlighted objects.");
            } else {
                s.highlighted.push(id);
                self.message =
                    format!("Added {name}. {} objects highlighted.", s.highlighted.len());
            }
        } else {
            s.highlighted = vec![id];
            self.message = format!("Picked {name}.");
        }
        if self.tool == Tool::RenderImages {
            // The Render images tool pictures the highlighted objects.
            return;
        }
        // Prepare models shows the picked object; the scatter tools place it.
        if !matches!(self.tool, Tool::Scatter | Tool::Erase | Tool::Prepare) {
            self.tool = Tool::Scatter;
            self.message
                .push_str(" Switched to Scatter objects: paint with the left mouse button.");
        }
    }

    /// Load dropped .glb or .gltf files into "My models". A copy of
    /// each .glb goes into the models folder so it is there next time.
    pub fn add_dropped_models(&mut self, dropped: Vec<PathBuf>) {
        if dropped.is_empty() {
            return;
        }
        let mut added = Vec::new();
        let mut problems = Vec::new();
        for path in dropped {
            if !is_model(&path) {
                problems.push(format!(
                    "{} is not a .glb or .gltf file.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
                continue;
            }
            let keep = copy_into_models_dir(&path);
            match self.scatter.import(keep.as_deref().unwrap_or(&path)) {
                Ok(id) => added.push(id),
                Err(e) => problems.push(e),
            }
        }
        if let Some(&last) = added.last() {
            self.lib.filter = tf_assets::LibraryFilter {
                category: Some(Category::MyModels),
                ..Default::default()
            };
            self.pick_object(last, false);
        }
        let names: Vec<String> = added
            .iter()
            .map(|id| self.scatter.library.name(*id).to_string())
            .collect();
        let mut msg = String::new();
        if !names.is_empty() {
            msg = format!("Added to My models: {}. ", names.join(", "));
        }
        msg.push_str(&problems.join(" "));
        self.message = msg.trim().to_string();
    }

    /// Mouse input for the scatter tools. Runs every frame the 3D view is shown,
    /// after `hover_hit` is set.
    pub fn scatter_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        // While a terrain preview waits for Apply or Cancel, objects stay as they are.
        let on = matches!(self.tool, Tool::Scatter | Tool::Erase) && self.preview.is_none();
        let painting = on
            && response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down() && !i.pointer.secondary_down());
        if !painting {
            self.finish_scatter_stroke();
            self.update_scatter_preview(ui);
            return;
        }
        self.scatter.preview = Preview::None;
        let Some(hit) = self.hover_hit else { return };
        let center = Vec2::new(hit.x, hit.z);
        let erase = (self.tool == Tool::Erase) != ui.input(|i| i.modifiers.shift);
        self.scatter_dab(center, erase);
        ui.ctx().request_repaint();
    }

    /// One dab of a scatter or erase stroke at world (x, z) `center`; the
    /// stroke starts with the first dab and ends at `finish_scatter_stroke`.
    pub(crate) fn scatter_dab(&mut self, center: Vec2, erase: bool) {
        let s = &mut self.scatter;
        let choices = s.choices();
        let only = s.erase_only();
        let stroke = s.stroke.get_or_insert_with(|| ScatterStroke {
            before: s.placements.clone(),
            erase,
            last_dab: None,
            added: Vec::new(),
            removed: Vec::new(),
        });
        if stroke.erase {
            let removed = s
                .placements
                .remove_within(center, s.brush.radius, only.as_deref());
            if !removed.is_empty() {
                stroke.removed.extend(removed);
                s.objects_dirty = true;
            }
        } else if stroke
            .last_dab
            .is_none_or(|last| last.distance(center) >= s.brush.dab_step())
        {
            let new = s
                .brush
                .plan(&self.terrain, center, &s.placements, &choices, s.seed);
            s.seed = tf_core::Rng::new(s.seed).next_u64();
            stroke.last_dab = Some(center);
            if !new.is_empty() {
                stroke.added.extend_from_slice(&new);
                s.placements.extend(new);
                s.objects_dirty = true;
            }
        }
    }

    fn update_scatter_preview(&mut self, ui: &egui::Ui) {
        let s = &mut self.scatter;
        let hit = self
            .hover_hit
            .filter(|_| matches!(self.tool, Tool::Scatter | Tool::Erase));
        let Some(hit) = hit else {
            s.preview = Preview::None;
            return;
        };
        let center = Vec2::new(hit.x, hit.z);
        let erase = (self.tool == Tool::Erase) != ui.input(|i| i.modifiers.shift);
        s.preview = if erase {
            let only = s.erase_only();
            Preview::Erase(
                s.placements
                    .indices_within(center, s.brush.radius, only.as_deref()),
            )
        } else {
            Preview::Place(
                s.brush
                    .plan(&self.terrain, center, &s.placements, &s.choices(), s.seed),
            )
        };
    }

    pub(crate) fn finish_scatter_stroke(&mut self) {
        let Some(stroke) = self.scatter.stroke.take() else {
            return;
        };
        if stroke.erase {
            if stroke.removed.is_empty() {
                self.message = "No objects were under the brush, so nothing was removed.".into();
                return;
            }
            let label = format!(
                "Erased {} object{} ({})",
                stroke.removed.len(),
                plural(stroke.removed.len()),
                self.scatter.describe(&stroke.removed)
            );
            self.message = format!("{label}. Ctrl+Z undoes it.");
            self.history.push(label, Snapshot::objects(stroke.before));
        } else {
            if stroke.added.is_empty() {
                self.message = if self.scatter.choices().is_empty() {
                    "Nothing placed: pick an object in the Library first.".into()
                } else {
                    "Nothing placed: this area is already full at this density, or too steep."
                        .into()
                };
                return;
            }
            let label = format!(
                "Scattered {} object{} ({})",
                stroke.added.len(),
                plural(stroke.added.len()),
                self.scatter.describe(&stroke.added)
            );
            self.message = format!("{label}. Ctrl+Z undoes it.");
            self.history.push(label, Snapshot::objects(stroke.before));
        }
    }
}

/// The pool picker and editor, shown when "From a pool" is chosen.
/// Every change to a pool goes into the undo history.
fn pool_editor(
    ui: &mut egui::Ui,
    s: &mut Scatter,
    history: &mut crate::history::History,
    message: &mut String,
) {
    let before = s.pools.clone();
    let mut changed: Option<String> = None;

    ui.horizontal(|ui| {
        let current = s
            .pools
            .get(s.active_pool)
            .map_or("(none)".to_string(), |p| p.name.clone());
        egui::ComboBox::from_id_salt("pool_pick")
            .selected_text(current)
            .width(150.0)
            .show_ui(ui, |ui| {
                for (i, p) in s.pools.iter().enumerate() {
                    ui.selectable_value(&mut s.active_pool, i, &p.name);
                }
            })
            .response
            .note("Pool\nA saved list of objects with a chance for each.");
        if ui
            .button("New pool")
            .note("New pool\nMakes an empty pool. You can undo this.")
            .clicked()
        {
            let name = format!("Pool {}", s.pools.len() + 1);
            s.pools.push(Pool::new(name.clone()));
            s.active_pool = s.pools.len() - 1;
            changed = Some(format!("Made pool \"{name}\""));
        }
    });

    let Some(pool) = s.pools.get_mut(s.active_pool) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Name");
        let r = ui.add(egui::TextEdit::singleline(&mut pool.name).desired_width(150.0));
        if r.lost_focus()
            && before
                .get(s.active_pool)
                .is_some_and(|b| b.name != pool.name)
        {
            changed = Some(format!("Renamed pool to \"{}\"", pool.name));
        }
    });

    let mut remove = None;
    let mut slider_released = false;
    let percents: Vec<f32> = (0..pool.entries.len()).map(|i| pool.percent(i)).collect();
    egui::Grid::new("pool_entries").num_columns(3).show(ui, |ui| {
        // Narrow enough that the percent and Remove stay visible in the side panel.
        ui.spacing_mut().slider_width = 56.0;
        for (i, entry) in pool.entries.iter_mut().enumerate() {
            let name = s.library.name(AssetId(entry.object)).to_string();
            ui.label(&name);
            let r = ui
                .add(egui::Slider::new(&mut entry.chance, 0.0..=100.0).show_value(false))
                .note(format!(
                    "Chance\n{name} is picked for {:.0}% of placements. Chances are shared out, so they don't need to add up to 100.",
                    percents[i]
                ));
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                slider_released = true;
            }
            ui.horizontal(|ui| {
                ui.label(format!("{:>3.0}%", percents[i]));
                if ui
                    .small_button("Remove")
                    .note(format!("Remove\nTakes {name} out of this pool. You can undo this."))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            ui.end_row();
        }
    });
    if pool.entries.is_empty() {
        ui.label(RichText::new("This pool is empty.").weak());
    }
    if let Some(i) = remove {
        let gone = pool.entries.remove(i);
        changed = Some(format!(
            "Took {} out of pool \"{}\"",
            s.library.name(AssetId(gone.object)),
            pool.name
        ));
    }
    if slider_released && changed.is_none() {
        changed = Some(format!("Changed chances in pool \"{}\"", pool.name));
    }

    let add_label = match s.highlighted.len() {
        0 => None,
        1 => Some(format!("Add {}", s.library.name(s.highlighted[0]))),
        n => Some(format!("Add the {n} highlighted objects")),
    };
    match add_label {
        Some(label) => {
            if ui
                .button(&label)
                .note("Add to pool\nAdds the objects highlighted in the Library, each with a chance of 50. You can undo this.")
                .clicked()
            {
                let mut n = 0;
                for id in s.highlighted.clone() {
                    if pool.add(id.0, 50.0) {
                        n += 1;
                    }
                }
                if n == 0 {
                    *message = "Those objects are already in the pool.".into();
                } else {
                    changed = Some(format!("Added {n} object{} to pool \"{}\"", plural(n), pool.name));
                }
            }
        }
        None => {
            ui.label(RichText::new("Pick objects in the Library to add them here.").weak());
        }
    }

    if let Some(label) = changed {
        *message = format!("{label}. Ctrl+Z undoes it.");
        history.push(label, Snapshot::pools(before));
    }
}

/// Group objects by mesh and turn each into a GPU instance.
fn batch<'a>(
    items: impl Iterator<Item = &'a Instance>,
    ground: &tf_terrain::Heightmap,
    tint: [f32; 4],
) -> Vec<(u32, Vec<InstanceData>)> {
    let mut groups: HashMap<u32, Vec<InstanceData>> = HashMap::new();
    for i in items {
        groups
            .entry(i.object)
            .or_default()
            .push(InstanceData::new(i.transform(ground), tint));
    }
    let mut out: Vec<_> = groups.into_iter().collect();
    out.sort_by_key(|(k, _)| *k);
    out
}

/// Like [`batch`], with moving copies where play has them.
fn play_batch<'a>(
    items: impl Iterator<Item = &'a Instance>,
    ground: &tf_terrain::Heightmap,
    poses: &HashMap<u64, (tf_play::Pose, f32)>,
    copies: &[(u64, tf_play::Pose, f32, Option<[f32; 3]>)],
    tints: &HashMap<u64, [f32; 3]>,
) -> Vec<(u32, Vec<InstanceData>)> {
    // A solid object's tint multiplies its colours when its alpha is above 0.
    let tint = |c: Option<&[f32; 3]>| c.map_or([0.0; 4], |c| [c[0], c[1], c[2], 1.0]);
    let mut groups: HashMap<u32, Vec<InstanceData>> = HashMap::new();
    // Which object each placed copy is, for the copies made from it.
    let mut object_of: HashMap<u64, u32> = HashMap::new();
    for i in items {
        if !copies.is_empty() {
            object_of.insert(i.id, i.object);
        }
        let t = match poses.get(&i.id) {
            Some((pose, scale)) => crate::play::play_transform(pose, *scale),
            None => i.transform(ground),
        };
        groups
            .entry(i.object)
            .or_default()
            .push(InstanceData::new(t, tint(tints.get(&i.id))));
    }
    for (original, pose, scale, colour) in copies {
        if let Some(&object) = object_of.get(original) {
            groups.entry(object).or_default().push(InstanceData::new(
                crate::play::play_transform(pose, *scale),
                tint(colour.as_ref()),
            ));
        }
    }
    let mut out: Vec<_> = groups.into_iter().collect();
    out.sort_by_key(|(k, _)| *k);
    out
}

pub fn is_model(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
}

/// Copy a dropped `.glb` into the models folder so it loads next time.
/// `.gltf` files often come with separate parts, so they are loaded where they are.
/// The pools a new scene starts with.
pub fn starter_pools(library: &Library) -> Vec<Pool> {
    let mut forest = Pool::new("Forest edge");
    for (key, chance) in [
        ("builtin:pine_tree", 50.0),
        ("builtin:leafy_tree", 30.0),
        ("builtin:bush", 20.0),
    ] {
        if let Some(a) = library.by_key(key) {
            forest.add(a.id.0, chance);
        }
    }
    vec![forest]
}

fn copy_into_models_dir(path: &Path) -> Option<PathBuf> {
    let is_glb = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("glb"));
    if !is_glb {
        return None;
    }
    let dir = Scatter::models_dir();
    let target = dir.join(path.file_name()?);
    if target == path {
        return Some(target);
    }
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::copy(path, &target).ok()?;
    Some(target)
}

/// A slider for a size multiple.
fn times(v: &mut f32) -> egui::Slider<'_> {
    egui::Slider::new(v, 0.1..=5.0)
        .logarithmic(true)
        .suffix(" ×")
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// A setting name on its own line, then its slider, so long names never get cut off.
fn labeled(ui: &mut egui::Ui, label: &str, slider: egui::Slider<'_>) -> egui::Response {
    let name = ui.label(label);
    // Screen readers name the slider by the label above it.
    ui.add(slider).labelled_by(name.id)
}
