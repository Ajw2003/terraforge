//! The editor side of the asset library: keeping models in order (folders,
//! tags, favourites, search), their detail levels and mesh clean-up,
//! dragging them into the scene, and sending them to a Unity project.
//!
//! What is kept about each model lives in a [`Catalog`] (`models/library.json`),
//! and every change to it is one step in the undo list. The mesh work itself
//! is in `tf_assets` (`lod`, `cleanup`, `unity_library`).

use crate::app::{EditorApp, Tool};
use crate::help::Note;
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::scatter::{Preview, Scatter};
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use tf_assets::cleanup::{self, count};
use tf_assets::unity_library::{self, SendItem, SendPlan};
use tf_assets::{
    Asset, AssetId, Catalog, CleanupReport, CleanupStep, LibraryFilter, LodLevel, LodPreset,
    LodSettings, MeshData,
};
use tf_core::glam::Vec2;
use tf_scatter::Instance;

/// Saved next to the models folder.
pub const CATALOG_FILE: &str = "library.json";
const BIG_PICTURE: usize = 176;
const LEVEL_PICTURE: usize = 84;
/// Amber, as in the scatter previews: "will be removed".
const REMOVE_COLOUR: [f32; 3] = [0.75, 0.49, 0.14];

/// Settings for the clean-up buttons. They only say what a step will do;
/// the step itself, once applied, is kept with the model.
#[derive(Clone, Copy, Debug)]
struct CleanupSettings {
    merge_mm: f32,
    loose_percent: f32,
    loose_triangles: u32,
    smooth_angle: f32,
    face_outward: bool,
}

impl Default for CleanupSettings {
    /// The same as the ready-made steps in tf_assets.
    fn default() -> Self {
        let mut s = Self {
            merge_mm: 0.0,
            loose_percent: 0.0,
            loose_triangles: 0,
            smooth_angle: 0.0,
            face_outward: true,
        };
        if let CleanupStep::MergeByDistance { distance } = CleanupStep::MERGE_DEFAULT {
            s.merge_mm = distance * 1000.0;
        }
        if let CleanupStep::RemoveLooseParts {
            max_size_percent,
            max_triangles,
        } = CleanupStep::LOOSE_DEFAULT
        {
            s.loose_percent = max_size_percent;
            s.loose_triangles = max_triangles;
        }
        if let CleanupStep::RecalculateNormals {
            smooth_angle,
            face_outward,
        } = CleanupStep::NORMALS_DEFAULT
        {
            s.smooth_angle = smooth_angle;
            s.face_outward = face_outward;
        }
        s
    }
}

/// Detail levels being made (on another thread) or made, for one model.
struct LodJob {
    key: String,
    revision: u32,
    settings: LodSettings,
    serial: u64,
    rx: Option<mpsc::Receiver<Vec<MeshData>>>,
    /// The levels shown, with the serial of the job that made them (pictures
    /// are kept by that serial).
    result: Option<(Vec<MeshData>, u64)>,
}

/// A clean-up step shown before it is applied.
struct CleanupPreview {
    key: String,
    revision: u32,
    step: CleanupStep,
    /// The model now, with what goes marked in amber.
    before: MeshData,
    after: MeshData,
    report: CleanupReport,
    serial: u64,
}

/// What a send will write, checked before anything is written.
struct SendCheck {
    keys: Vec<String>,
    catalog: Catalog,
    project: PathBuf,
    items: Vec<SendItem>,
    plan: SendPlan,
}

pub struct LibraryState {
    pub catalog: Catalog,
    /// The catalog as last recorded in the undo list.
    committed: Catalog,
    /// History line for the change waiting to be recorded.
    pending_label: Option<String>,
    pub filter: LibraryFilter,
    /// The Unity project picked for "Send to Unity".
    pub unity_project: Option<PathBuf>,
    show_edges: bool,
    new_tag: String,
    new_folder: String,
    cleanup_settings: CleanupSettings,
    pictures: HashMap<String, egui::TextureHandle>,
    lods: Option<LodJob>,
    cleanup_preview: Option<CleanupPreview>,
    send: Option<SendCheck>,
    serial: u64,
}

impl LibraryState {
    /// Read `models/library.json`. Returns a line for the status bar if it
    /// could not be read (the file is then kept as a copy, not overwritten).
    pub fn load(unity_project: Option<PathBuf>) -> (Self, Option<String>) {
        let path = catalog_path();
        let (catalog, problem) = match Catalog::load(&path) {
            Ok(c) => (c, None),
            Err(e) => {
                let copy = path.with_file_name("library (could not read).json");
                std::fs::copy(&path, &copy).ok();
                (
                    Catalog::default(),
                    Some(format!(
                        "Could not read {}: {e}. Started with empty folders and tags; the old file is kept as {}.",
                        path.display(),
                        copy.display()
                    )),
                )
            }
        };
        let state = Self {
            committed: catalog.clone(),
            catalog,
            pending_label: None,
            filter: LibraryFilter::default(),
            unity_project,
            show_edges: false,
            new_tag: String::new(),
            new_folder: String::new(),
            cleanup_settings: CleanupSettings::default(),
            pictures: HashMap::new(),
            lods: None,
            cleanup_preview: None,
            send: None,
            serial: 0,
        };
        (state, problem)
    }

    /// After undo or redo changed the catalog.
    pub fn after_undo(&mut self) {
        self.committed = self.catalog.clone();
        self.pending_label = None;
        self.cleanup_preview = None;
        self.send = None;
        self.save().ok();
    }

    fn save(&self) -> Result<(), String> {
        let path = catalog_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        self.catalog
            .save(&path)
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }

    /// Change what is kept about a model. `label` is the History line.
    fn change(&mut self, label: String, f: impl FnOnce(&mut Catalog)) {
        f(&mut self.catalog);
        self.pending_label = Some(label);
    }

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// A picture of a mesh, made once and kept under `name`.
    fn picture(
        &mut self,
        ctx: &egui::Context,
        name: String,
        mesh: &MeshData,
        size: usize,
        edges: bool,
    ) -> egui::TextureId {
        if self.pictures.len() > 96 {
            self.pictures.clear();
        }
        let handle = self.pictures.entry(name.clone()).or_insert_with(|| {
            let t = tf_assets::render_thumbnail_with(mesh, size, edges);
            let image = egui::ColorImage::from_rgba_unmultiplied([t.size, t.size], &t.rgba);
            ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
        });
        handle.id()
    }

    /// The detail levels of `asset` with `settings`, made on another thread.
    /// None while they are being made. While a slider is held, the levels
    /// made before stay shown.
    fn lods_for(
        &mut self,
        ctx: &egui::Context,
        asset: &Asset,
        settings: &LodSettings,
    ) -> Option<(&[MeshData], u64, bool)> {
        let same = |j: &LodJob| {
            j.key == asset.key && j.revision == asset.revision && j.settings == *settings
        };
        let holding = ctx.input(|i| i.pointer.any_down());
        let start = match &self.lods {
            Some(j) if same(j) => false,
            Some(j) if j.key == asset.key && j.revision == asset.revision && holding => false,
            _ => true,
        };
        if start {
            let (tx, rx) = mpsc::channel();
            let mesh = asset.mesh.clone();
            let s = settings.clone();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                tx.send(tf_assets::build_lods(&mesh, &s)).ok();
                repaint.request_repaint();
            });
            let serial = self.next_serial();
            let old = self.lods.take().filter(|j| j.key == asset.key);
            self.lods = Some(LodJob {
                key: asset.key.clone(),
                revision: asset.revision,
                settings: settings.clone(),
                serial,
                rx: Some(rx),
                // Keep the old pictures up until the new ones are ready.
                result: old.and_then(|j| j.result),
            });
        }
        let job = self.lods.as_mut()?;
        if let Some(rx) = &job.rx
            && let Ok(levels) = rx.try_recv()
        {
            job.result = Some((levels, job.serial));
            job.rx = None;
        }
        let up_to_date = job.rx.is_none() && same(job);
        job.result
            .as_ref()
            .map(|(levels, serial)| (levels.as_slice(), *serial, up_to_date))
    }
}

pub(crate) fn catalog_path() -> PathBuf {
    Scatter::models_dir().join(CATALOG_FILE)
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// "Pine tree, Bush and 3 more"
fn name_list(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        2 | 3 => format!(
            "{} and {}",
            names[..names.len() - 1].join(", "),
            names[names.len() - 1]
        ),
        n => format!("{}, {} and {} more", names[0], names[1], n - 2),
    }
}

/// A heading with its hover card.
/// The first line inside a section: what the section is for.
fn heading(ui: &mut egui::Ui, text: &str, help: &str) {
    ui.label(RichText::new(help).weak())
        .note(format!("{text}\n{help}"));
}

impl EditorApp {
    /// Record a Library change in the undo list once the mouse is let go,
    /// so one slider drag is one step, and save `library.json`.
    pub fn commit_library_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) || self.lib.catalog == self.lib.committed {
            return;
        }
        let label = self
            .lib
            .pending_label
            .take()
            .unwrap_or_else(|| "Changed the Library".into());
        let before = std::mem::replace(&mut self.lib.committed, self.lib.catalog.clone());
        self.history.push(label.clone(), Snapshot::library(before));
        self.message = format!("{label}. Ctrl+Z undoes it.");
        if let Err(e) = self.lib.save() {
            self.notices.push(e);
        }
    }

    /// Run each model's clean-up steps where they changed (also after undo),
    /// and send the new meshes to the 3D view.
    pub fn sync_library_meshes(&mut self) {
        for id in self.scatter.library.sync_cleanup(&self.lib.catalog) {
            self.scatter.mesh_changed(id);
        }
    }

    /// The search box and filters above the Library tiles.
    pub fn library_filter_bar(&mut self, ui: &mut egui::Ui) {
        let all_folders = self.lib.catalog.all_folders();
        let all_tags = self.lib.catalog.all_tags();
        let f = &mut self.lib.filter;
        // As wide as the column, so the column never grows.
        ui.add(
            egui::TextEdit::singleline(&mut f.text)
                .hint_text("Search names, tags and folders")
                .desired_width(ui.available_width()),
        )
        .note("Search\nShows only objects whose name, tags, folder or section has every word you type.");
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut f.favourites_only, "Favourites")
                .note("Favourites\nShows only objects marked as favourites (\"fav\" on the tile). Right-click a tile to mark one.");
            ui.selectable_value(&mut f.category, None, "All");
            for c in tf_assets::Category::ALL {
                ui.selectable_value(&mut f.category, Some(c), c.label());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let folder_text = match f.folder.as_deref() {
                None => "All folders".to_string(),
                Some("") => "No folder".to_string(),
                Some(p) => p.to_string(),
            };
            egui::ComboBox::from_id_salt("library_folder_filter")
                .selected_text(folder_text)
                .width(110.0)
                .truncate()
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.folder, None, "All folders");
                    ui.selectable_value(&mut f.folder, Some(String::new()), "No folder");
                    for path in &all_folders {
                        ui.selectable_value(&mut f.folder, Some(path.clone()), path);
                    }
                })
                .response
                .note("Folder\nShows only objects in this folder and the folders inside it. Right-click a tile to move it.");
            egui::ComboBox::from_id_salt("library_tag_filter")
                .selected_text(f.tag.clone().unwrap_or_else(|| "All tags".into()))
                .width(90.0)
                .truncate()
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.tag, None, "All tags");
                    for (tag, n) in &all_tags {
                        ui.selectable_value(&mut f.tag, Some(tag.clone()), format!("{tag} ({n})"));
                    }
                })
                .response
                .note("Tag\nShows only objects with this tag. Add tags in Scene mode, Prepare models.");
            if !f.is_empty()
                && ui
                    .small_button("Clear")
                    .note("Clear\nShows every object again.")
                    .clicked()
            {
                *f = LibraryFilter::default();
            }
        });
    }

    /// The objects the drawer shows, in Library order.
    pub fn library_shown(&self) -> Vec<AssetId> {
        self.scatter
            .library
            .iter()
            .filter(|a| self.lib.filter.matches(a, self.lib.catalog.get(&a.key)))
            .map(|a| a.id)
            .collect()
    }

    /// The right-click menu of a Library tile.
    pub fn library_tile_menu(&mut self, ui: &mut egui::Ui, id: AssetId) {
        let Some(asset) = self.scatter.library.get(id) else {
            return;
        };
        let (key, name) = (asset.key.clone(), asset.name.clone());
        let info = self.lib.catalog.info(&key);
        let fav = if info.favourite {
            "Take out of favourites"
        } else {
            "Mark as favourite"
        };
        if ui.button(fav).clicked() {
            let label = if info.favourite {
                format!("Took {name} out of favourites")
            } else {
                format!("Marked {name} as a favourite")
            };
            self.lib
                .change(label, |c| c.entry(&key).favourite = !info.favourite);
            ui.close();
        }
        ui.menu_button("Move to folder", |ui| {
            let mut to = None;
            if ui
                .add_enabled(!info.folder.is_empty(), egui::Button::new("No folder"))
                .disabled_note("This model isn't in a folder.")
                .clicked()
            {
                to = Some(String::new());
            }
            for path in self.lib.catalog.all_folders() {
                if ui
                    .add_enabled(path != info.folder, egui::Button::new(&path))
                    .disabled_note("This model is in this folder already.")
                    .clicked()
                {
                    to = Some(path);
                }
            }
            ui.label(
                RichText::new("Make new folders in Scene mode, Prepare models.")
                    .weak()
                    .small(),
            );
            if let Some(to) = to {
                let label = if to.is_empty() {
                    format!("Took {name} out of its folder")
                } else {
                    format!("Moved {name} to {to}")
                };
                self.lib.change(label, |c| c.set_folder(&key, &to));
                ui.close();
            }
        });
        if ui
            .button("Prepare for games")
            .note("Prepare for games\nOpens it in Scene mode with Prepare models: detail levels, clean-up and Send to Unity.")
            .clicked()
        {
            self.open_in_prepare(id);
            ui.close();
        }
    }

    /// Show one model in the Prepare models tool.
    pub fn open_in_prepare(&mut self, id: AssetId) {
        self.set_mode(Mode::Scene);
        self.tool = Tool::Prepare;
        self.scatter.highlighted = vec![id];
        self.message = format!(
            "Showing {} in the Inspector: detail levels, clean-up and Send to Unity.",
            self.scatter.library.name(id)
        );
    }

    /// Drag a Library tile onto the ground to place one object there.
    /// Runs every frame the 3D view is shown, after the scatter tools.
    pub fn library_drop_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        let released = response.dnd_release_payload::<AssetId>();
        let hovering = response.dnd_hover_payload::<AssetId>();
        let Some(id) = released.clone().or(hovering).map(|a| *a) else {
            return;
        };
        let name = self.scatter.library.name(id).to_string();
        if self.mode == Mode::Characters || self.preview.is_some() {
            if released.is_some() {
                self.message = if self.preview.is_some() {
                    "Apply or cancel the terrain preview first, then drop the object again.".into()
                } else {
                    format!(
                        "{name} can't be placed in Characters mode. Switch to Scene mode first."
                    )
                };
            }
            return;
        }
        let rect = response.rect;
        let hit = ui.input(|i| i.pointer.hover_pos()).and_then(|p| {
            let uv = Vec2::new(
                (p.x - rect.min.x) / rect.width(),
                (p.y - rect.min.y) / rect.height(),
            );
            let ray = self.camera.screen_ray(uv, aspect);
            self.terrain.raycast(&ray, self.camera.far)
        });
        let Some(hit) = hit else {
            self.scatter.preview = Preview::None;
            self.message = if released.is_some() {
                format!("Nothing placed: drop {name} onto the ground.")
            } else {
                format!("Move over the ground to place {name}.")
            };
            return;
        };
        let instance = Instance {
            id: 0,
            object: id.0,
            x: hit.x,
            z: hit.z,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        };
        if released.is_some() {
            let before = self.scatter.placements.clone();
            self.scatter.placements.extend([instance]);
            self.scatter.objects_dirty = true;
            self.scatter.preview = Preview::None;
            let label = format!("Placed {name}");
            self.message = format!("{label}. Ctrl+Z undoes it.");
            self.history.push(label, Snapshot::objects(before));
        } else {
            self.scatter.preview = Preview::Place(vec![instance]);
            self.message =
                format!("Let go to place {name} here (shown in blue). You can undo this.");
            ui.ctx().request_repaint();
        }
    }

    /// The Inspector for the Prepare models tool.
    pub fn library_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.scatter.current() else {
            ui_kit::heading(ui, Kind::Start, "Prepare models");
            ui.label("Click a model in the Library to see it here. Ctrl+click picks more to send to Unity together.");
            ui.add_space(6.0);
            let sections = Sections::new("library_none").first_open("send");
            let summary = self.send_summary();
            sections.show(ui, "send", Kind::Files, "Send to Unity", summary, |ui| {
                self.send_section(ui)
            });
            return;
        };
        let Some(asset) = self.scatter.library.get(id) else {
            return;
        };
        let (key, name) = (asset.key.clone(), asset.name.clone());
        let info = self.lib.catalog.info(&key);

        ui_kit::heading(ui, Kind::Start, &name);
        ui.label(
            RichText::new(format!(
                "{} · {} triangles · {:.1} m high",
                asset.category.label(),
                count(asset.mesh.triangle_count()),
                asset.mesh.height()
            ))
            .weak(),
        );
        let edges = self.lib.show_edges;
        let pic_name = format!("big {key} r{} {edges}", asset.revision);
        let mesh = asset.mesh.clone();
        let tex = self
            .lib
            .picture(ui.ctx(), pic_name, &mesh, BIG_PICTURE, edges);
        ui.add(egui::Image::new((tex, egui::vec2(150.0, 150.0))));
        ui.checkbox(&mut self.lib.show_edges, "Show edges")
            .note("Show edges\nDraws the triangle edges on the pictures, so you can see how much detail each version has.");

        ui.add_space(6.0);

        let sections = Sections::new("library").first_open("lod");
        let summary = format!(
            "{}, {}",
            if info.folder.is_empty() {
                "No folder"
            } else {
                info.folder.as_str()
            },
            match info.tags.len() {
                0 => "no tags".to_string(),
                1 => "1 tag".to_string(),
                n => format!("{n} tags"),
            }
        );
        sections.show(ui, "order", Kind::Parts, "Keep in order", summary, |ui| {
            self.order_section(ui, &key, &name, &info)
        });
        let summary = format!("{} preset", info.lod.preset.label());
        sections.show(
            ui,
            "lod",
            Kind::Shape,
            "Detail levels (LODs)",
            summary,
            |ui| self.lod_section(ui, id, &info),
        );
        let summary = match info.cleanup.len() {
            0 => "No steps yet".to_string(),
            1 => "1 step".to_string(),
            n => format!("{n} steps"),
        };
        sections.show(
            ui,
            "cleanup",
            Kind::More,
            "Clean up the mesh",
            summary,
            |ui| self.cleanup_section(ui, id, &info),
        );
        let summary = self.send_summary();
        sections.show(ui, "send", Kind::Files, "Send to Unity", summary, |ui| {
            self.send_section(ui)
        });
    }

    /// One line for the closed Send to Unity section.
    fn send_summary(&self) -> String {
        match self.scatter.highlighted.len() {
            0 => "Nothing chosen".to_string(),
            1 => "1 model chosen".to_string(),
            n => format!("{n} models chosen"),
        }
    }

    /// Favourite, folder and tags.
    fn order_section(
        &mut self,
        ui: &mut egui::Ui,
        key: &str,
        name: &str,
        info: &tf_assets::AssetInfo,
    ) {
        heading(
            ui,
            "Keep in order",
            "Folders, tags and favourites only sort the Library. They go with the model to Unity, too.",
        );
        let mut fav = info.favourite;
        if ui
            .checkbox(&mut fav, "Favourite")
            .note("Favourite\nFavourites show when Favourites is on above the Library tiles. You can undo this.")
            .changed()
        {
            let label = if fav {
                format!("Marked {name} as a favourite")
            } else {
                format!("Took {name} out of favourites")
            };
            let key = key.to_string();
            self.lib.change(label, |c| c.entry(&key).favourite = fav);
        }

        ui.horizontal(|ui| {
            ui.label("Folder");
            let current = if info.folder.is_empty() {
                "No folder".to_string()
            } else {
                info.folder.clone()
            };
            let mut to = None;
            egui::ComboBox::from_id_salt("prepare_folder")
                .selected_text(current)
                .width((ui.available_width() - 8.0).clamp(80.0, 180.0))
                .truncate()
                .show_ui(ui, |ui| {
                    if ui.selectable_label(info.folder.is_empty(), "No folder").clicked() {
                        to = Some(String::new());
                    }
                    for path in self.lib.catalog.all_folders() {
                        if ui.selectable_label(path == info.folder, &path).clicked() {
                            to = Some(path);
                        }
                    }
                })
                .response
                .note("Folder\nWhere this model sits in the Library, such as Plunderspell/Props. You can undo this.");
            if let Some(to) = to.filter(|t| *t != info.folder) {
                let label = if to.is_empty() {
                    format!("Took {name} out of its folder")
                } else {
                    format!("Moved {name} to {to}")
                };
                let key = key.to_string();
                self.lib.change(label, |c| c.set_folder(&key, &to));
            }
        });
        // Button first from the right, so the box takes exactly what is left
        // and the column never grows.
        row_right_to_left(ui, |ui| {
            let path = tf_assets::clean_folder(&self.lib.new_folder);
            let make = ui
                .add_enabled(!path.is_empty(), egui::Button::new("Make and move")).disabled_note("Type a folder name first.")
                .note("Make and move\nMakes the folder and moves this model into it. You can undo this.")
                .clicked();
            ui.add(
                egui::TextEdit::singleline(&mut self.lib.new_folder)
                    .hint_text("New folder name")
                    .desired_width(ui.available_width()),
            )
            .note("New folder\nA slash makes a folder inside a folder.");
            if make {
                let key = key.to_string();
                self.lib.change(format!("Moved {name} to {path}"), |c| {
                    c.set_folder(&key, &path)
                });
                self.lib.new_folder.clear();
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Tags");
            if info.tags.is_empty() {
                ui.label(RichText::new("none yet").weak());
            }
            for tag in &info.tags {
                if ui
                    .small_button(format!("{tag} ×"))
                    .note(format!(
                        "{tag}\nClick to take this tag off. You can undo this."
                    ))
                    .clicked()
                {
                    let (key, tag) = (key.to_string(), tag.clone());
                    self.lib.change(format!("Took tag {tag} off {name}"), |c| {
                        c.remove_tag(&key, &tag);
                    });
                }
            }
        });
        row_right_to_left(ui, |ui| {
            let ready = !self.lib.new_tag.trim().is_empty();
            let add = ui
                .add_enabled(ready, egui::Button::new("Add tag"))
                .disabled_note("Type a tag first.")
                .note("Add tag\nYou can undo this.")
                .clicked();
            let r = ui
                .add(
                    egui::TextEdit::singleline(&mut self.lib.new_tag)
                        .hint_text("New tag, like pirate")
                        .desired_width(ui.available_width()),
                )
                .note("Tag\nA word to find this model by. Press Enter or Add tag.");
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let tag = self.lib.new_tag.trim().to_string();
            if (add || enter) && !tag.is_empty() {
                if info.has_tag(&tag) {
                    self.message = format!("{name} already has the tag {tag}.");
                } else {
                    let k = key.to_string();
                    self.lib.change(format!("Tagged {name}: {tag}"), |c| {
                        c.add_tag(&k, &tag);
                    });
                }
                self.lib.new_tag.clear();
            }
        });
    }

    /// Presets, the levels with their pictures and triangle counts, and the
    /// levels by hand under Advanced.
    fn lod_section(&mut self, ui: &mut egui::Ui, id: AssetId, info: &tf_assets::AssetInfo) {
        let Some(asset) = self.scatter.library.get(id) else {
            return;
        };
        let (key, name) = (asset.key.clone(), asset.name.clone());
        heading(
            ui,
            "Detail levels (LODs)",
            "Lower-detail copies of the model that Unity draws when it is small on screen, so big scenes run faster. LOD stands for level of detail.",
        );
        let mut lod = info.lod.clone();
        ui.horizontal_wrapped(|ui| {
            for p in LodPreset::READY_MADE {
                if ui
                    .selectable_label(lod.preset == p, p.label())
                    .note(format!("{}\n{}", p.label(), p.help()))
                    .clicked()
                {
                    lod = LodSettings::preset(p);
                }
            }
            if lod.preset == LodPreset::Custom {
                let _ = ui
                    .selectable_label(true, "Custom")
                    .note(LodPreset::Custom.help());
            }
        });
        ui.label(RichText::new(lod.preset.help()).italics());

        let shown = self.lib.lods_for(ui.ctx(), asset, &lod);
        let mut pictures = Vec::new();
        let up_to_date = match shown {
            Some((levels, serial, up_to_date)) => {
                let levels: Vec<MeshData> = levels.to_vec();
                let edges = self.lib.show_edges;
                for (i, m) in levels.iter().enumerate() {
                    let tex = self.lib.picture(
                        ui.ctx(),
                        format!("lod {key} {serial} {i} {edges}"),
                        m,
                        LEVEL_PICTURE,
                        edges,
                    );
                    pictures.push((tex, m.triangle_count()));
                }
                up_to_date
            }
            None => false,
        };
        if pictures.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Making the detail levels…");
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                for (i, (tex, tris)) in pictures.iter().enumerate() {
                    let until = lod.levels.get(i).map_or(0.0, |l| l.until_screen_percent);
                    ui.vertical(|ui| {
                        ui.add(egui::Image::new((*tex, egui::vec2(68.0, 68.0))));
                        ui.label(RichText::new(format!("LOD{i}")).strong());
                        ui.label(RichText::new(format!("{} tris", count(*tris))).small());
                        let last = i + 1 == pictures.len();
                        let when = if last {
                            format!("hidden under {until:.0}%")
                        } else {
                            format!("down to {until:.0}%")
                        };
                        ui.label(RichText::new(when).small().weak());
                    })
                    .response
                    .note(format!(
                        "LOD{i}\n{} triangles. Unity draws this version while {name} is taller than {until:.0}% of the screen height{}.",
                        count(*tris),
                        if i + 1 == pictures.len() { ", and nothing below that" } else { "" }
                    ));
                }
            });
            if !up_to_date {
                ui.label(RichText::new("Updating…").weak().small());
            } else {
                let full = asset.mesh.triangle_count() as f32;
                let held_back = pictures.iter().zip(&lod.levels).any(|((_, tris), level)| {
                    (*tris as f32) > (full * level.keep_percent / 100.0).max(4.0) * 1.25
                });
                if held_back {
                    ui.label(
                        RichText::new(format!(
                            "{name} can't lose more triangles without changing shape, so some levels keep more than asked."
                        ))
                        .weak()
                        .small(),
                    );
                }
            }
        }

        egui::CollapsingHeader::new("Advanced: set the levels by hand")
            .id_salt("lod_advanced")
            .default_open(lod.preset == LodPreset::Custom)
            .show(ui, |ui| {
                let mut edited = false;
                ui.spacing_mut().slider_width = 110.0;
                let n = lod.levels.len();
                for (i, level) in lod.levels.iter_mut().enumerate() {
                    ui.label(RichText::new(format!("LOD{i}")).strong());
                    if i > 0 {
                        edited |= ui
                            .add(egui::Slider::new(&mut level.keep_percent, 1.0..=99.0).suffix(" % of triangles"))
                            .note("Keep\nHow many of the model's triangles this level keeps.")
                            .changed();
                    }
                    let what = if i + 1 == n { "hide under" } else { "use down to" };
                    edited |= ui
                        .add(
                            egui::Slider::new(&mut level.until_screen_percent, 0.1..=100.0)
                                .logarithmic(true)
                                .suffix(format!(" % of screen ({what})")),
                        )
                        .note("Screen size\nThe model's height as a share of the screen height where Unity switches to the next level. Below the last level's value, Unity hides the model.")
                        .changed();
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(n < tf_assets::lod::MAX_LEVELS, egui::Button::new("Add a level")).disabled_note("This model has as many levels as it can have.")
                        .note("Add a level\nAdds a lower level after the last one. You can undo this.")
                        .clicked()
                    {
                        let last = *lod.levels.last().expect("at least one level");
                        lod.levels.push(LodLevel {
                            keep_percent: (last.keep_percent / 2.0).max(1.0),
                            until_screen_percent: (last.until_screen_percent / 2.0).max(0.1),
                        });
                        edited = true;
                    }
                    if ui
                        .add_enabled(n > 1, egui::Button::new("Remove the last level")).disabled_note("Every model keeps at least one level.")
                        .note("Remove the last level\nYou can undo this.")
                        .clicked()
                    {
                        lod.levels.pop();
                        edited = true;
                    }
                });
                if edited {
                    lod.preset = LodPreset::Custom;
                    lod.tidy();
                }
            });

        if lod != info.lod {
            let label = if lod.preset == LodPreset::Custom {
                format!("Changed the detail levels of {name}: {}", lod.describe())
            } else {
                format!("Detail levels of {name}: {}", lod.preset.label())
            };
            self.lib.change(label, |c| c.entry(&key).lod = lod);
        }
    }

    /// Clean-up steps: what is applied, and a preview before a new one.
    fn cleanup_section(&mut self, ui: &mut egui::Ui, id: AssetId, info: &tf_assets::AssetInfo) {
        let Some(asset) = self.scatter.library.get(id) else {
            return;
        };
        let (key, name, revision) = (asset.key.clone(), asset.name.clone(), asset.revision);
        heading(
            ui,
            "Clean up the mesh",
            "Fixes common problems in model files. Each step shows a preview first, works on a copy, and can be taken off again later.",
        );
        let mut take_off = None;
        for (i, step) in info.cleanup.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}. {}", i + 1, step.describe()));
                if ui
                    .small_button("Take off")
                    .note("Take off\nGoes back to the model without this step. You can undo this.")
                    .clicked()
                {
                    take_off = Some(i);
                }
            });
        }
        if let Some(i) = take_off {
            let step = info.cleanup[i];
            self.lib
                .change(format!("Took \"{}\" off {name}", step.describe()), |c| {
                    c.entry(&key).cleanup.remove(i);
                });
            self.lib.cleanup_preview = None;
        }

        // A preview made for this model as it is now.
        let preview_ok = self
            .lib
            .cleanup_preview
            .as_ref()
            .is_some_and(|p| p.key == key && p.revision == revision);
        if !preview_ok {
            self.lib.cleanup_preview = None;
        }
        if self.lib.cleanup_preview.is_some() {
            self.cleanup_preview_box(ui, &key, &name);
            return;
        }

        let cs = &mut self.lib.cleanup_settings;
        let mut start = None;
        let merge = CleanupStep::MergeByDistance {
            distance: cs.merge_mm / 1000.0,
        };
        let loose = CleanupStep::RemoveLooseParts {
            max_size_percent: cs.loose_percent,
            max_triangles: cs.loose_triangles,
        };
        let normals = CleanupStep::RecalculateNormals {
            smooth_angle: cs.smooth_angle,
            face_outward: cs.face_outward,
        };
        ui.horizontal_wrapped(|ui| {
            for (label, step, help) in [
                ("Merge close points", merge, "Joins points that sit almost on top of each other, which closes small gaps and cracks."),
                ("Remove loose parts", loose, "Removes small separate bits, such as stray triangles left over from modelling."),
                ("Recalculate normals", normals, "Turns faces that point inward so they point out, and works out the shading again. Normals are the directions faces point, used for lighting."),
            ] {
                if ui
                    .button(label)
                    .note(format!("{label}\n{help}\nNow: {}.\nShows a preview first.", step.describe()))
                    .clicked()
                {
                    start = Some(step);
                }
            }
        });
        egui::CollapsingHeader::new("Advanced: clean-up settings")
            .id_salt("cleanup_advanced")
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = 110.0;
                ui.label("Merge points closer than");
                ui.add(egui::Slider::new(&mut cs.merge_mm, 0.01..=50.0).logarithmic(true).suffix(" mm"))
                    .note("Merge distance\nPoints closer than this become one point.");
                ui.label("Remove pieces smaller than");
                ui.add(egui::Slider::new(&mut cs.loose_percent, 0.1..=25.0).logarithmic(true).suffix(" % of the model"))
                    .note("Piece size\nA piece goes when its size is at most this share of the whole model's size. The biggest piece always stays.");
                ui.add(egui::Slider::new(&mut cs.loose_triangles, 0..=100).suffix(" triangles or fewer"))
                    .note("Small pieces\nAlso removes pieces with this many triangles or fewer. 0 turns this off.");
                ui.label("Smooth shading up to");
                ui.add(egui::Slider::new(&mut cs.smooth_angle, 0.0..=180.0).suffix("°"))
                    .note("Smooth angle\nFaces that meet at less than this angle are shaded smoothly. 0° keeps the flat low-poly look.");
                ui.checkbox(&mut cs.face_outward, "Turn faces to point outward")
                    .note("Turn faces outward\nMakes all faces of each piece point the same way, outward. Back-to-back leaf faces are left as they are.");
            });

        if let Some(step) = start {
            let Some(asset) = self.scatter.library.get(id) else {
                return;
            };
            let (before, after, report) = match step {
                CleanupStep::RemoveLooseParts {
                    max_size_percent,
                    max_triangles,
                } => {
                    let (after, report, removed) =
                        cleanup::remove_loose_parts(&asset.mesh, max_size_percent, max_triangles);
                    (
                        cleanup::highlight(&asset.mesh, &removed, REMOVE_COLOUR),
                        after,
                        report,
                    )
                }
                _ => {
                    let (after, report) = step.apply(&asset.mesh);
                    (asset.mesh.clone(), after, report)
                }
            };
            let serial = self.lib.next_serial();
            self.lib.cleanup_preview = Some(CleanupPreview {
                key: key.clone(),
                revision,
                step,
                before,
                after,
                report,
                serial,
            });
        }
    }

    fn cleanup_preview_box(&mut self, ui: &mut egui::Ui, key: &str, name: &str) {
        let Some(p) = self.lib.cleanup_preview.take() else {
            return;
        };
        let edges = self.lib.show_edges;
        let before = self.lib.picture(
            ui.ctx(),
            format!("clean before {} {edges}", p.serial),
            &p.before,
            LEVEL_PICTURE * 2,
            edges,
        );
        let after = self.lib.picture(
            ui.ctx(),
            format!("clean after {} {edges}", p.serial),
            &p.after,
            LEVEL_PICTURE * 2,
            edges,
        );
        let mut keep = true;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(RichText::new(format!("Preview: {}", p.step.describe())).strong());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.add(egui::Image::new((before, egui::vec2(100.0, 100.0))));
                    ui.label(
                        RichText::new(format!("Now: {} tris", count(p.report.triangles_before)))
                            .small(),
                    );
                });
                ui.vertical(|ui| {
                    ui.add(egui::Image::new((after, egui::vec2(100.0, 100.0))));
                    ui.label(
                        RichText::new(format!("After: {} tris", count(p.report.triangles_after)))
                            .small(),
                    );
                });
            });
            if p.report.changes_nothing() {
                ui.label(format!("This step would change nothing on {name}."));
                if ui.button("Close").clicked() {
                    keep = false;
                }
                return;
            }
            let mut text = p.report.summary();
            if p.report.pieces_removed > 0 {
                text.push_str(" The pieces that go are shown in amber.");
            }
            ui.label(text);
            ui.label(
                RichText::new(
                    "Placed copies change too. You can undo this, or take the step off later.",
                )
                .weak(),
            );
            ui.horizontal(|ui| {
                if ui
                    .button("Apply")
                    .note("Apply\nKeeps this step with the model. You can undo this.")
                    .clicked()
                {
                    let (k, step) = (key.to_string(), p.step);
                    self.lib
                        .change(format!("{} on {name}", step.describe()), |c| {
                            c.entry(&k).cleanup.push(step);
                        });
                    keep = false;
                }
                if ui
                    .button("Cancel")
                    .note("Cancel\nLeaves the model as it is.")
                    .clicked()
                {
                    keep = false;
                }
            });
        });
        if keep {
            self.lib.cleanup_preview = Some(p);
        }
    }

    /// Choose models, pick the Unity project, check what will be written, send.
    fn send_section(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Send to Unity",
            "Writes each chosen model with its detail levels into your Unity project, under Assets/TerraForge/Library. The TerraForge Companion package then makes a prefab with an LOD Group for each one.",
        );
        let chosen: Vec<AssetId> = self.scatter.highlighted.clone();
        let names: Vec<String> = chosen
            .iter()
            .map(|id| self.scatter.library.name(*id).to_string())
            .collect();
        if chosen.is_empty() {
            ui.label("Nothing chosen. Click models in the Library; Ctrl+click adds more.");
        } else {
            ui.label(format!(
                "Chosen: {} ({} model{}). Ctrl+click in the Library to choose more.",
                name_list(&names),
                chosen.len(),
                plural(chosen.len())
            ));
        }
        let shown = self.library_shown();
        if ui
            .add_enabled(!shown.is_empty(), egui::Button::new(format!("Choose all {} shown in the Library", shown.len()))).disabled_note("The Library shows nothing right now. Clear the search or filters.")
            .note("Choose all shown\nChooses every model the Library shows now, with its search and filters.")
            .clicked()
        {
            self.scatter.highlighted = shown;
            self.message = format!(
                "Chose {} model{} to send.",
                self.scatter.highlighted.len(),
                plural(self.scatter.highlighted.len())
            );
        }

        ui.horizontal_wrapped(|ui| {
            ui.label("Unity project:");
            match &self.lib.unity_project {
                Some(p) => ui.label(RichText::new(p.display().to_string()).strong()),
                None => ui.label(RichText::new("not picked yet").weak()),
            };
        });
        if ui
            .button("Pick the Unity project…")
            .note("Pick the Unity project\nThe folder that holds Assets and ProjectSettings. TerraForge remembers it.")
            .clicked()
            && let Some(folder) = crate::file_dialog::FileDialog::new().pick_folder()
        {
            match unity_library::find_unity_project(&folder) {
                Ok(p) => {
                    self.message = format!("Unity project: {}.", p.display());
                    self.lib.unity_project = Some(p);
                    self.lib.send = None;
                }
                Err(e) => self.message = format!("{e}."),
            }
        }

        let Some(project) = self.lib.unity_project.clone() else {
            return;
        };
        if chosen.is_empty() {
            return;
        }
        let keys: Vec<String> = chosen
            .iter()
            .filter_map(|id| self.scatter.library.get(*id).map(|a| a.key.clone()))
            .collect();
        let fresh = self.lib.send.as_ref().is_some_and(|s| {
            s.keys == keys && s.catalog == self.lib.catalog && s.project == project
        });
        if !fresh {
            self.lib.send = None;
            if ui
                .button("Check what will be written")
                .note("Check what will be written\nMakes the detail levels and lists the files, without writing anything yet.")
                .clicked()
            {
                let items: Vec<SendItem> = chosen
                    .iter()
                    .filter_map(|id| self.scatter.library.get(*id))
                    .map(|a| {
                        let info = self.lib.catalog.info(&a.key);
                        SendItem {
                            key: a.key.clone(),
                            name: a.name.clone(),
                            category: a.category,
                            lods: tf_assets::build_lods(&a.mesh, &info.lod),
                            info,
                        }
                    })
                    .collect();
                match unity_library::plan_send(&project, &items) {
                    Ok(plan) => {
                        self.lib.send = Some(SendCheck {
                            keys,
                            catalog: self.lib.catalog.clone(),
                            project,
                            items,
                            plan,
                        });
                    }
                    Err(e) => {
                        self.message = format!("Can't send: {e}.");
                        self.notices.push(self.message.clone());
                    }
                }
            }
            return;
        }
        let Some(check) = self.lib.send.take() else {
            return;
        };
        let mut keep = true;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(check.plan.summary());
            let levels: usize = check.items.iter().map(|i| i.lods.len()).sum();
            ui.label(
                RichText::new(format!(
                    "{} detail level{} in all. Nothing outside Assets/TerraForge/Library is touched.",
                    levels,
                    plural(levels)
                ))
                .weak(),
            );
            ui.horizontal(|ui| {
                if ui
                    .button("Send to Unity")
                    .note("Send to Unity\nWrites the files listed above. Sending again later replaces them.")
                    .clicked()
                {
                    keep = false;
                    match unity_library::send(&check.plan, &check.items) {
                        Ok(r) => {
                            self.message = format!(
                                "Sent {} model{} to Unity: {} file{} in {}. Unity makes their prefabs when you switch to it (see Window > TerraForge > Library).",
                                r.models,
                                plural(r.models),
                                r.files_written,
                                plural(r.files_written),
                                check.plan.dest.display()
                            );
                            self.notices.push(self.message.clone());
                        }
                        Err(e) => {
                            self.message = format!("Sending stopped: {e}. Files written before the problem stay.");
                            self.notices.push(self.message.clone());
                        }
                    }
                }
                if ui.button("Cancel").note("Cancel\nWrites nothing.").clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            self.lib.send = Some(check);
        }
    }
}

/// One row laid out from the right: add the button first and a box with
/// `desired_width(ui.available_width())` after it, so the box takes exactly
/// the room that is left and the column never grows.
fn row_right_to_left(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), add);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_lists_read_well() {
        let n = |v: &[&str]| name_list(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(n(&["Pine tree"]), "Pine tree");
        assert_eq!(n(&["Pine tree", "Bush"]), "Pine tree and Bush");
        assert_eq!(n(&["A", "B", "C"]), "A, B and C");
        assert_eq!(n(&["A", "B", "C", "D", "E"]), "A, B and 3 more");
    }
}
