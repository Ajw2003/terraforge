//! Materials mode: build a surface from linked nodes, see it on a ball, box
//! or flat square, and export it for Unity URP.
//!
//! Where things are (no panel moves, see docs/UI-RULES.md):
//! - Tool shelf: nodes to add.
//! - Library: the saved materials.
//! - Viewport: the node graph.
//! - Inspector: the live preview, then the picked node's settings or the
//!   material's settings, then Export for Unity.
//!
//! Every change goes into the one undo list when the mouse button is let go
//! (or a text box is left), and the material file is saved at the same time.

use crate::app::EditorApp;
use crate::graph_view::{
    self, Copied, Done, GraphEvent, GraphLook, GraphView, NodeAction, PinLook,
};
use crate::help::Note;
use crate::history::Snapshot;
use crate::material_uses::UsesState;
use crate::settings::Detail;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tf_material::nodes::{Catalogue, Group, InputInfo, PinDefault, PinType};
use tf_material::tf_graph::{self, InPin, NodeId, NodeKind};
use tf_material::types::Types;
use tf_material::{
    ImageStore, ImageUse, Lighting, MatNode, Material, MaterialPreview, Op, PreviewShape,
    PreviewView, Previews, SurfaceMode, ValueType,
};

/// Node pictures are this many pixels across.
const SWATCH: usize = 48;
/// Moving materials update their node pictures this many times a second.
const SWATCH_RATE: f32 = 8.0;
const PREVIEW_HEIGHT: f32 = 240.0;

/// One material in the library and the file it is saved in.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialEntry {
    pub file: PathBuf,
    pub material: Material,
}

impl MaterialEntry {
    /// A new material with a file name in `folder` that no other uses.
    pub fn new_in(folder: &Path, name: &str) -> Self {
        Self {
            file: folder.join(format!(
                "{}.{}",
                tf_material::material::file_stem(name),
                tf_material::FILE_EXTENSION
            )),
            material: Material::new(name),
        }
    }
}

/// A whole material on the clipboard, with the key it is known by in the
/// "Use this material on" list.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiedMaterial {
    pub key: String,
    pub material: Material,
}

pub struct MaterialsState {
    pub library: Vec<MaterialEntry>,
    pub current: usize,
    /// The library as last recorded in History and saved to disk.
    committed: Vec<MaterialEntry>,
    /// Name of the change in progress, for the History list.
    pub edit_label: Option<String>,
    pub view: GraphView,
    pub preview_view: PreviewView,
    pub images: ImageStore,
    pub show_more_nodes: bool,
    folder: PathBuf,
    started: Instant,
    previews: Previews,
    previews_key: Option<(Material, u64, u32)>,
    swatches: HashMap<NodeId, egui::TextureHandle>,
    gpu: Option<MaterialPreview>,
    gpu_texture: Option<egui::TextureId>,
    /// Files that could not be read when TerraForge started.
    pub load_problems: Vec<String>,
    /// Which placed objects use which material.
    pub uses: UsesState,
    /// What Ctrl+C took: nodes, one node's settings or a whole material.
    pub copied: Option<Copied<MatNode, CopiedMaterial>>,
}

impl MaterialsState {
    /// Load every material in `folder` (made if missing). With none, start
    /// with one so the editor is never empty.
    pub fn load(folder: PathBuf) -> Self {
        let mut library = Vec::new();
        let mut load_problems = Vec::new();
        for (file, result) in tf_material::material::load_folder(&folder) {
            match result {
                Ok(material) => library.push(MaterialEntry { file, material }),
                Err(e) => load_problems.push(format!("Could not read {}: {e}", file.display())),
            }
        }
        let (uses, uses_problem) = UsesState::load(&folder);
        load_problems.extend(uses_problem);
        let fresh = library.is_empty();
        if fresh {
            library.push(MaterialEntry::new_in(&folder, "First material"));
        }
        let mut s = Self {
            committed: if fresh { Vec::new() } else { library.clone() },
            library,
            current: 0,
            edit_label: None,
            view: GraphView::default(),
            preview_view: PreviewView::default(),
            images: ImageStore::default(),
            show_more_nodes: false,
            folder,
            started: Instant::now(),
            previews: Previews::new(),
            previews_key: None,
            swatches: HashMap::new(),
            gpu: None,
            gpu_texture: None,
            load_problems,
            uses,
            copied: None,
        };
        // Save the starter material straight away, without a History line.
        if fresh {
            s.sync_files(&[]);
            s.committed = s.library.clone();
        }
        s
    }

    pub fn material(&self) -> &Material {
        &self.library[self.current].material
    }

    pub fn material_mut(&mut self) -> &mut Material {
        &mut self.library[self.current].material
    }

    /// Note what the next recorded change is called.
    pub fn label(&mut self, label: impl Into<String>) {
        self.edit_label = Some(label.into());
    }

    /// Add `entry`, save its file, and count it as already in History, for
    /// a change that records the new material in a History step of its own
    /// together with what else it did. Call `flush_material_edits` first.
    /// Returns the library as it was before, for that step, and any file
    /// problems.
    pub fn add_recorded(&mut self, entry: MaterialEntry) -> (Vec<MaterialEntry>, Vec<String>) {
        let before = self.library.clone();
        self.library.push(entry);
        let problems = self.sync_files(&before);
        self.committed = self.library.clone();
        (before, problems)
    }

    /// After undo or redo replaced the library.
    pub fn after_undo(&mut self) {
        let old = std::mem::take(&mut self.committed);
        self.current = self.current.min(self.library.len().saturating_sub(1));
        let graph = &self.library[self.current].material.graph;
        self.view.selected.retain(|id| graph.node(*id).is_some());
        self.sync_files(&old);
        self.committed = self.library.clone();
    }

    /// Save changed materials, and move files of removed ones into
    /// `materials/Removed` so nothing is lost.
    fn sync_files(&mut self, old: &[MaterialEntry]) -> Vec<String> {
        let mut problems = Vec::new();
        for e in &self.library {
            if old.iter().any(|o| o == e) {
                continue;
            }
            if let Err(err) = e.material.save(&e.file) {
                problems.push(err);
            }
        }
        for o in old {
            if self.library.iter().any(|e| e.file == o.file) || !o.file.exists() {
                continue;
            }
            let removed = self.folder.join("Removed");
            let _ = std::fs::create_dir_all(&removed);
            if let Some(name) = o.file.file_name()
                && let Err(err) = std::fs::rename(&o.file, removed.join(name))
            {
                problems.push(format!("Could not move {}: {err}", o.file.display()));
            }
        }
        problems
    }

    /// Bring in the materials an opened scene holds, by file name (without
    /// extension). A material with the same file name is replaced; the
    /// others in the library stay. Their files are saved straight away and
    /// the change is not an undo step (opening clears the history).
    /// Returns problems saving the files.
    pub fn merge_from_scene(&mut self, items: Vec<(String, Material)>) -> Vec<String> {
        let ext = tf_material::FILE_EXTENSION;
        for (stem, material) in items {
            let stem =
                if stem.trim().is_empty() || stem.contains(['/', '\\']) || stem.starts_with('.') {
                    tf_material::material::file_stem(&material.name)
                } else {
                    stem
                };
            let file = self.folder.join(format!("{stem}.{ext}"));
            match self.library.iter_mut().find(|e| e.file == file) {
                Some(e) => e.material = material,
                None => self.library.push(MaterialEntry { file, material }),
            }
        }
        let old = std::mem::take(&mut self.committed);
        // Only save; nothing is moved to Removed, since nothing was removed.
        let kept: Vec<MaterialEntry> = old
            .into_iter()
            .filter(|o| self.library.iter().any(|e| e.file == o.file))
            .collect();
        let problems = self.sync_files(&kept);
        self.committed = self.library.clone();
        self.current = self.current.min(self.library.len().saturating_sub(1));
        problems
    }

    pub fn unused_file(&self, name: &str) -> PathBuf {
        let stem = tf_material::material::file_stem(name);
        let ext = tf_material::FILE_EXTENSION;
        let mut n = 1;
        loop {
            let file = if n == 1 {
                self.folder.join(format!("{stem}.{ext}"))
            } else {
                self.folder.join(format!("{stem}_{n}.{ext}"))
            };
            let taken = self.library.iter().any(|e| e.file == file)
                || (file.exists() && !self.committed.iter().any(|e| e.file == file));
            if !taken {
                return file;
            }
            n += 1;
        }
    }

    pub fn unused_name(&self, base: &str) -> String {
        let mut n = 1;
        loop {
            let name = if n == 1 {
                base.to_string()
            } else {
                format!("{base} {n}")
            };
            if !self.library.iter().any(|e| e.material.name == name) {
                return name;
            }
            n += 1;
        }
    }

    fn time(&self, reduce_motion: bool) -> f32 {
        if reduce_motion || !self.material().moves() {
            0.0
        } else {
            self.started.elapsed().as_secs_f32()
        }
    }

    /// Work out node pictures again if anything they show has changed.
    fn update_swatches(&mut self, ctx: &egui::Context, time: f32) {
        let tick = (time * SWATCH_RATE) as u32;
        let key = (self.material().clone(), self.images.generation, tick);
        if self.previews_key.as_ref() == Some(&key) {
            return;
        }
        let material = key.0.clone();
        self.previews = tf_material::evaluate(
            &material,
            SWATCH,
            tick as f32 / SWATCH_RATE,
            &mut self.images,
        );
        self.previews_key = Some((key.0, self.images.generation, tick));
        self.swatches
            .retain(|id, _| material.graph.node(*id).is_some());
        for (id, swatches) in &self.previews {
            let Some(s) = swatches.first() else { continue };
            let signed = material
                .graph
                .node(*id)
                .is_some_and(|n| shows_directions(&n.kind.op));
            let image =
                egui::ColorImage::from_rgba_unmultiplied([s.size, s.size], &s.to_rgba8(signed));
            match self.swatches.get_mut(id) {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    let t = ctx.load_texture(
                        format!("swatch {id:?}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.swatches.insert(*id, t);
                }
            }
        }
    }

    /// Add a node in the middle of the view, below any node already there.
    fn add_node(&mut self, op: Op) {
        let title = op.title();
        let c = self.view.centre();
        let size = graph_view::node_size(&MatNode::new(op.clone()));
        let mut pos = [c[0] - size[0] * 0.5, c[1] - size[1] * 0.5];
        let graph = &mut self.library[self.current].material.graph;
        // Step down until the new node covers no other node.
        let overlaps = |pos: [f32; 2]| {
            graph.nodes().iter().any(|n| {
                let s = graph_view::node_size(&n.kind);
                pos[0] < n.pos[0] + s[0] + 20.0
                    && n.pos[0] < pos[0] + size[0] + 20.0
                    && pos[1] < n.pos[1] + s[1] + 20.0
                    && n.pos[1] < pos[1] + size[1] + 20.0
            })
        };
        for _ in 0..200 {
            if !overlaps(pos) {
                break;
            }
            pos[1] += 40.0;
        }
        let id = graph.add(MatNode::new(op), pos);
        self.view.show_area(pos, size);
        self.view.selected.clear();
        self.view.selected.insert(id);
        self.label(format!("Added {title}"));
    }
}

/// Outputs that hold directions (-1 to 1), shown as 0 to 1.
fn shows_directions(op: &Op) -> bool {
    matches!(
        op,
        Op::WorldNormal
            | Op::ViewDirection
            | Op::Image {
                usage: ImageUse::NormalMap,
                ..
            }
    )
}

fn type_colour(ui: &egui::Ui, t: Option<ValueType>) -> Color32 {
    match t {
        Some(ValueType::Float) | None => Color32::from_rgb(0xA9, 0xB0, 0xB8),
        Some(ValueType::Vec2) => Color32::from_rgb(0xE0, 0xB9, 0x6A),
        Some(ValueType::Vec3) => ui.visuals().selection.bg_fill,
    }
}

fn type_word(t: ValueType) -> &'static str {
    match t {
        ValueType::Float => "1 number",
        ValueType::Vec2 => "2 numbers",
        ValueType::Vec3 => "colour or direction, 3 numbers",
    }
}

struct Look<'a> {
    types: Types,
    swatches: &'a HashMap<NodeId, egui::TextureHandle>,
    output_picture: Option<egui::TextureId>,
    colours: [Color32; 3],
    graph: &'a tf_graph::Graph<MatNode>,
}

impl Look<'_> {
    fn colour(&self, t: ValueType) -> Color32 {
        self.colours[t.width() - 1]
    }
}

impl GraphLook<MatNode> for Look<'_> {
    fn title(&self, _id: NodeId, kind: &MatNode) -> String {
        kind.op.title().into()
    }

    fn help(&self, _id: NodeId, kind: &MatNode) -> String {
        kind.op.help().into()
    }

    fn input(&self, id: NodeId, kind: &MatNode, pin: usize) -> PinLook {
        let info = &kind.op.inputs()[pin];
        let t = self.types.input(self.graph, InPin { node: id, pin });
        let kind_word = match info.ty {
            PinType::Fixed(_) => type_word(t).to_string(),
            PinType::Any => format!("takes 1, 2 or 3 numbers, now {}", type_word(t)),
        };
        PinLook {
            name: info.name.into(),
            help: info.help.into(),
            kind_word,
            colour: self.colour(t),
        }
    }

    fn output(&self, id: NodeId, kind: &MatNode, pin: usize) -> PinLook {
        let info = &kind.op.outputs()[pin];
        let t = self.types.output(tf_graph::OutPin { node: id, pin });
        PinLook {
            name: info.name.into(),
            help: info.help.into(),
            kind_word: type_word(t).into(),
            colour: self.colour(t),
        }
    }

    fn preview(&self, id: NodeId) -> Option<egui::TextureId> {
        let node = self.graph.node(id)?;
        if node.kind.op == Op::Output {
            return self.output_picture;
        }
        self.swatches.get(&id).map(|t| t.id())
    }

    fn badge(&self, _id: NodeId, kind: &MatNode) -> Option<String> {
        match &kind.op {
            Op::Number {
                unity_setting: Some(_),
                ..
            }
            | Op::Colour {
                unity_setting: Some(_),
                ..
            } => Some("In Unity".into()),
            _ => None,
        }
    }
}

impl EditorApp {
    // ---- Tool shelf: nodes to add -------------------------------------------

    pub fn material_shelf(&mut self, ui: &mut egui::Ui) {
        let all = self.settings.detail == Detail::Full || self.materials.show_more_nodes;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.label(RichText::new("Add node").strong());
                ui.label(
                    RichText::new("Click to add it to the graph.")
                        .small()
                        .weak(),
                );
                let catalogue = Op::catalogue();
                for group in [Group::Inputs, Group::Maths, Group::Surface, Group::Painted] {
                    let items: Vec<&Catalogue> = catalogue
                        .iter()
                        .filter(|c| c.group == group && (all || !c.advanced))
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(group.label()).weak());
                    for c in items {
                        let button = egui::Button::new(c.op.title())
                            .wrap()
                            .min_size(egui::vec2(ui.available_width(), 30.0));
                        if ui.add(button).note(c.op.help()).clicked() {
                            self.materials.add_node(c.op.clone());
                        }
                    }
                }
                ui.add_space(6.0);
                if self.settings.detail == Detail::Simple {
                    let (label, help) = if self.materials.show_more_nodes {
                        (
                            "Show fewer nodes",
                            "Shows only the nodes most materials need.",
                        )
                    } else {
                        (
                            "Show more nodes",
                            "Shows every node, such as noise, edge masks and directions.",
                        )
                    };
                    if ui.add(egui::Button::new(label).wrap()).note(help).clicked() {
                        self.materials.show_more_nodes = !self.materials.show_more_nodes;
                    }
                }
            });
    }

    // ---- Library: the saved materials -------------------------------------------

    pub fn material_library(&mut self, ui: &mut egui::Ui) {
        let m = &mut self.materials;
        ui.label(RichText::new("Materials").strong());
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("New material")
                .note("Starts a material with one colour linked to the output.")
                .clicked()
            {
                let name = m.unused_name("New material");
                let file = m.unused_file(&name);
                m.library.push(MaterialEntry {
                    file,
                    material: Material::new(&name),
                });
                m.current = m.library.len() - 1;
                m.view = GraphView::default();
                m.label(format!("Made material {name}"));
            }
            if ui
                .button("Duplicate")
                .note("Makes a copy of the picked material to change. To copy it and paste it somewhere else, right-click it in the list or press Ctrl+C with no node picked.")
                .clicked()
            {
                let mut copy = m.material().clone();
                copy.name = m.unused_name(&format!("{} copy", copy.name));
                let file = m.unused_file(&copy.name);
                let name = copy.name.clone();
                m.library.push(MaterialEntry { file, material: copy });
                m.current = m.library.len() - 1;
                m.label(format!("Copied to {name}"));
            }
            let can_remove = m.library.len() > 1;
            if ui
                .add_enabled(can_remove, egui::Button::new("Remove"))
                .note(
                    "Takes the picked material out of the library. Its file moves to materials/Removed. You can undo this.",
                )
                .disabled_note("The last material cannot be removed.")
                .clicked()
            {
                let gone = m.library.remove(m.current);
                m.current = m.current.min(m.library.len() - 1);
                m.view = GraphView::default();
                m.label(format!("Removed material {}", gone.material.name));
            }
        });
        ui.separator();
        let pasteable = matches!(m.copied, Some(Copied::Whole(_)));
        let mut menu: Option<(usize, LibraryAction)> = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let mut pick = None;
                for (i, e) in m.library.iter().enumerate() {
                    let row = egui::Button::selectable(i == m.current, &e.material.name)
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    let row = ui.add(row).note(format!(
                        "Saved in {}. Right-click to copy it or paste over it.",
                        e.file.display()
                    ));
                    if row.clicked() {
                        pick = Some(i);
                    }
                    row.context_menu(|ui| {
                        if let Some(a) = library_menu(ui, "material", pasteable) {
                            menu = Some((i, a));
                        }
                    });
                }
                if let Some(i) = pick
                    && i != m.current
                {
                    m.current = i;
                    m.view = GraphView::default();
                }
                for p in &m.load_problems {
                    ui.label(
                        RichText::new(format!("Problem: {p}"))
                            .color(Color32::from_rgb(0xE0, 0x7A, 0x7A)),
                    );
                }
            });
        match menu {
            Some((i, LibraryAction::Copy)) => self.copy_whole_material(ui.ctx(), i),
            Some((_, LibraryAction::PasteNew)) => self.paste_material_as_new(),
            Some((i, LibraryAction::PasteOver)) => self.paste_material_over(i),
            None => {}
        }
    }

    // ---- Copy and paste -------------------------------------------------------------

    /// Materials mode keys: copy, cut, paste and duplicate nodes, copy and
    /// paste node settings, pick every node; with no node picked, Ctrl+C
    /// copies the whole material or texture.
    pub fn graph_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return; // typing in a text box: copy and paste are for the text
        }
        let actions = ctx.input_mut(NodeAction::from_keys);
        for action in actions {
            if self.textures.open {
                self.texture_node_action(ctx, action, None);
            } else {
                self.material_node_action(ctx, action, None);
            }
        }
    }

    /// Ctrl+C, Ctrl+V and the other node keys on the Materials page, or a
    /// pick from a right-click menu (`at`: where the menu was opened).
    pub fn material_node_action(
        &mut self,
        ctx: &egui::Context,
        action: NodeAction,
        at: Option<[f32; 2]>,
    ) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let m = &mut self.materials;
        let at = at.unwrap_or_else(|| m.view.paste_spot(pointer));
        let entry = &mut m.library[m.current];
        let title = |k: &MatNode| k.op.title().to_string();
        let done = m
            .view
            .act(&mut entry.material.graph, &mut m.copied, action, at, &title);
        match done {
            Some(done) => self.after_node_action(ctx, done, false),
            None if action == NodeAction::Copy => {
                let i = self.materials.current;
                self.copy_whole_material(ctx, i);
            }
            None if action == NodeAction::Paste => self.paste_material_as_new(),
            None => {}
        }
    }

    /// Show what a node action did, and name its History line.
    pub fn after_node_action(&mut self, ctx: &egui::Context, done: Done, texture: bool) {
        if let Some(label) = done.label {
            if texture {
                self.textures.label(label);
            } else {
                self.materials.label(label);
            }
        }
        if let Some(text) = done.clipboard_text {
            ctx.copy_text(text);
        }
        if !done.message.is_empty() {
            self.message = done.message;
        }
    }

    /// Put material `i` of the library on the clipboard.
    pub fn copy_whole_material(&mut self, ctx: &egui::Context, i: usize) {
        let m = &mut self.materials;
        let Some(entry) = m.library.get(i) else {
            return;
        };
        let name = entry.material.name.clone();
        m.copied = Some(Copied::Whole(CopiedMaterial {
            key: crate::material_uses::material_key(entry),
            material: entry.material.clone(),
        }));
        ctx.copy_text(format!("TerraForge: material {name}"));
        self.message = format!(
            "Copied material {name}. Ctrl+V adds it as a new material; right-click a material to paste over it, or a part under Use this material on to use it there."
        );
    }

    /// Add the copied material to the library as a new one.
    pub fn paste_material_as_new(&mut self) {
        let m = &mut self.materials;
        let Some(Copied::Whole(c)) = &m.copied else {
            self.message =
                "Copy a material first: right-click it in the list and pick Copy.".into();
            return;
        };
        let mut material = c.material.clone();
        material.name = m.unused_name(&format!("{} copy", c.material.name));
        let file = m.unused_file(&material.name);
        let name = material.name.clone();
        m.library.push(MaterialEntry { file, material });
        m.current = m.library.len() - 1;
        m.view = GraphView::default();
        m.label(format!("Pasted material {name}"));
        self.message = format!("Pasted the copied material as {name}. Ctrl+Z takes it out again.");
    }

    /// Give material `i` the copied material's nodes and settings. It keeps
    /// its own name and file, so the parts that use it now look like the copy.
    pub fn paste_material_over(&mut self, i: usize) {
        let m = &mut self.materials;
        let Some(Copied::Whole(c)) = &m.copied else {
            self.message =
                "Copy a material first: right-click it in the list and pick Copy.".into();
            return;
        };
        let Some(entry) = m.library.get_mut(i) else {
            return;
        };
        let target = entry.material.name.clone();
        let mut material = c.material.clone();
        material.name = target.clone();
        if entry.material == material {
            self.message = format!("{target} is already the same as the copied material.");
            return;
        }
        let from = c.material.name.clone();
        entry.material = material;
        m.current = i;
        m.view = GraphView::default();
        m.label(format!("Pasted {from} over {target}"));
        self.message =
            format!("{target} now has the nodes and settings of {from}. Ctrl+Z puts it back.");
    }

    // ---- Tool options strip ---------------------------------------------------------

    pub fn material_tool_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            self.material_page_switch(ui);
            ui.label(RichText::new(self.materials.material().name.clone()).strong());
            ui.separator();
            if ui
                .button("Tidy up")
                .note("Puts the nodes in neat columns, flowing left to right into the Material output. You can undo this.")
                .clicked()
            {
                self.tidy_material();
            }
            if ui
                .button("Show whole graph")
                .note("Fits every node into the view. Key: F")
                .clicked()
            {
                self.materials.view.fit_next_frame();
            }
            ui.separator();
            ui.label(
                RichText::new("Drag from a dot on the right of a node to a dot on the left of another to link them.")
                    .weak(),
            );
        });
    }

    pub fn tidy_material(&mut self) {
        let m = self.materials.material_mut();
        let anchor = m.output_id();
        tf_graph::auto_arrange(
            &mut m.graph,
            graph_view::node_size,
            tf_graph::ArrangeSpacing::default(),
            anchor,
        );
        self.materials.view.fit_next_frame();
        self.materials.label("Tidied up the graph");
        self.message = "Put the nodes in neat columns. You can undo this.".into();
    }

    // ---- Viewport: the graph ------------------------------------------------------------

    pub fn material_canvas(&mut self, ui: &mut egui::Ui) {
        let reduce_motion = self.settings.reduce_motion;
        let time = self.materials.time(reduce_motion);
        self.materials.update_swatches(ui.ctx(), time);
        let colours = [
            type_colour(ui, Some(ValueType::Float)),
            type_colour(ui, Some(ValueType::Vec2)),
            type_colour(ui, Some(ValueType::Vec3)),
        ];
        let m = &mut self.materials;
        let entry = &mut m.library[m.current];
        let snapshot = entry.material.graph.clone();
        let look = Look {
            types: Types::resolve(&snapshot),
            swatches: &m.swatches,
            output_picture: m.gpu_texture,
            colours,
            graph: &snapshot,
        };
        let events = m.view.show(ui, &mut entry.material.graph, &look);
        let mut actions = Vec::new();
        for e in events {
            match e {
                GraphEvent::Changed(label) => m.edit_label = Some(label),
                GraphEvent::Message(text) => self.message = text,
                GraphEvent::Action { action, at } => actions.push((action, at)),
                GraphEvent::AddHere { .. } | GraphEvent::DroppedLink { .. } => {}
            }
        }
        for (action, at) in actions {
            self.material_node_action(ui.ctx(), action, Some(at));
        }
        let m = &mut self.materials;
        if ui.input(|i| i.key_pressed(egui::Key::F)) && !ui.ctx().egui_wants_keyboard_input() {
            m.view.fit_next_frame();
        }
        if m.material().moves() && !reduce_motion {
            ui.ctx().request_repaint();
        }
    }

    // ---- Inspector -------------------------------------------------------------------------

    pub fn material_inspector(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // What you need right now: the preview, and the picked node's settings.
        ui_kit::heading(ui, Kind::Play, "Preview");
        self.material_preview(ui, frame);
        ui.add_space(6.0);
        let picked: Vec<NodeId> = self.materials.view.selected.iter().copied().collect();
        match picked.as_slice() {
            [id] if self.materials.material().graph.node(*id).is_some() => {
                let title = self
                    .materials
                    .material()
                    .graph
                    .node(*id)
                    .map(|n| n.kind.op.title());
                ui_kit::heading(
                    ui,
                    Kind::Parts,
                    &format!("Picked node: {}", title.unwrap_or_default()),
                );
                self.node_settings(ui, *id);
                ui.add_space(6.0);
            }
            [] | [_] => {
                ui.label(RichText::new("Click a node in the graph to change its settings.").weak());
            }
            many => {
                ui_kit::heading(ui, Kind::Parts, &format!("{} nodes picked", many.len()));
                ui.label(
                    RichText::new("Press Delete to remove them, or drag a title to move them all.")
                        .weak(),
                );
            }
        }

        let sections = Sections::new("materials").first_open("material");
        let mat = self.materials.material();
        let mut look = format!(
            "{}, {}",
            mat.surface.label(),
            mat.lighting.label().to_lowercase()
        );
        if mat.two_sided {
            look += ", two-sided";
        }
        let title = format!("Material: {}", mat.name);
        sections.show(ui, "material", Kind::Look, &title, look, |ui| {
            self.material_settings(ui)
        });
        let key =
            crate::material_uses::material_key(&self.materials.library[self.materials.current]);
        let used = self
            .materials
            .uses
            .map
            .values()
            .filter(|v| **v == key)
            .count();
        let uses = match used {
            0 => "Not used yet".to_string(),
            1 => "Used on 1 part".to_string(),
            n => format!("Used on {n} parts"),
        };
        sections.show(
            ui,
            "uses",
            Kind::Links,
            "Use this material on",
            uses,
            |ui| self.material_uses_section(ui),
        );
        sections.show(
            ui,
            "files",
            Kind::Files,
            "Export for Unity",
            "URP shader and pictures",
            |ui| self.material_export_section(ui),
        );
    }

    fn material_preview(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            for shape in PreviewShape::ALL {
                let help = match shape {
                    PreviewShape::Ball => "Shows the material on a ball.",
                    PreviewShape::Box => "Shows the material on a box.",
                    PreviewShape::Flat => "Shows the material on a flat square, like a floor tile.",
                };
                ui.selectable_value(&mut self.materials.preview_view.shape, shape, shape.label())
                    .note(help);
            }
        });
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, PREVIEW_HEIGHT), egui::Sense::drag());
        let response = response.note("Drag to turn the preview.");
        if response.dragged() {
            let d = response.drag_delta() * 0.01;
            let v = &mut self.materials.preview_view;
            v.yaw -= d.x;
            v.pitch = (v.pitch + d.y).clamp(-1.4, 1.4);
        }
        let Some(rs) = frame.wgpu_render_state() else {
            ui.label("The preview needs a graphics card driver that supports wgpu.");
            return;
        };
        let reduce_motion = self.settings.reduce_motion;
        let time = self.materials.time(reduce_motion);
        let m = &mut self.materials;
        m.preview_view.time = time;
        let gpu = m
            .gpu
            .get_or_insert_with(|| MaterialPreview::new(&rs.device, &rs.queue));
        let ppp = ui.ctx().pixels_per_point();
        if gpu.resize(
            &rs.device,
            (rect.width() * ppp) as u32,
            (rect.height() * ppp) as u32,
        ) {
            let view = gpu.display_view().expect("just resized");
            let mut egui_renderer = rs.renderer.write();
            match m.gpu_texture {
                Some(id) => egui_renderer.update_egui_texture_from_wgpu_texture(
                    &rs.device,
                    view,
                    tf_render::wgpu::FilterMode::Linear,
                    id,
                ),
                None => {
                    m.gpu_texture = Some(egui_renderer.register_native_texture(
                        &rs.device,
                        view,
                        tf_render::wgpu::FilterMode::Linear,
                    ))
                }
            }
        }
        let material = m.library[m.current].material.clone();
        gpu.prepare(&rs.device, &rs.queue, &material, &mut m.images);
        gpu.render(&rs.device, &rs.queue, &material, &m.preview_view);
        if let Some(id) = m.gpu_texture {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, uv, Color32::WHITE);
        }
        if let Some(err) = &gpu.error {
            ui.label(
                RichText::new(format!("Problem: {err}")).color(Color32::from_rgb(0xE0, 0x7A, 0x7A)),
            );
        }
        if material.moves() && reduce_motion {
            ui.label(RichText::new("Moving parts are paused because Reduce motion is on.").weak());
        }
    }

    fn material_settings(&mut self, ui: &mut egui::Ui) {
        let m = &mut self.materials;
        ui.label("Name");
        let entry = &mut m.library[m.current];
        let before = entry.material.name.clone();
        if ui.text_edit_singleline(&mut entry.material.name).changed() {
            m.edit_label = Some(format!("Renamed {before}"));
        }
        ui.label("Surface")
            .note("How light passes through the material.");
        let mat = &mut m.library[m.current].material;
        let mut changed = None;
        ui.horizontal_wrapped(|ui| {
            for s in [
                SurfaceMode::Solid,
                SurfaceMode::SeeThrough,
                SurfaceMode::CutOut,
            ] {
                if ui
                    .selectable_value(&mut mat.surface, s, s.label())
                    .note(s.help())
                    .changed()
                {
                    changed = Some(format!("Surface: {}", s.label()));
                }
            }
        });
        ui.label("Lighting")
            .note("Who decides light and shade: the sun and sky, or your nodes.");
        ui.horizontal_wrapped(|ui| {
            for l in Lighting::ALL {
                if ui
                    .selectable_value(&mut mat.lighting, l, l.label())
                    .note(l.help())
                    .changed()
                {
                    changed = Some(format!("Lighting: {}", l.label()));
                }
            }
        });
        if ui
            .checkbox(&mut mat.two_sided, "Two-sided")
            .note("Draws the back of each face too. Use it for leaves, paper and cloth.")
            .changed()
        {
            changed = Some("Changed Two-sided".into());
        }
        if mat.surface == SurfaceMode::CutOut {
            ui.label("Cut-out level")
                .note("Parts with Opacity below this are cut away. 0.5 suits most leaves.");
            if ui
                .add(egui::Slider::new(&mut mat.cutout_level, 0.0..=1.0))
                .changed()
            {
                changed = Some("Changed Cut-out level".into());
            }
        }
        if let Some(c) = changed {
            m.edit_label = Some(c);
        }
    }

    fn node_settings(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let m = &mut self.materials;
        let types = Types::resolve(&m.material().graph);
        let graph = m.library[m.current].material.graph.clone();
        let Some(node) = m.library[m.current].material.graph.node_mut(id) else {
            return;
        };
        let title = node.kind.op.title();
        ui.label(RichText::new(node.kind.op.help()).weak());
        let mut label: Option<String> = None;
        let mut pick_picture = false;
        let mut reload_pictures = false;

        match &mut node.kind.op {
            Op::Number {
                value,
                unity_setting,
            } => {
                ui.label("Value");
                if ui.add(egui::DragValue::new(value).speed(0.01)).changed() {
                    label = Some(format!("Changed {title}"));
                }
                if unity_setting_ui(ui, unity_setting, "Number") {
                    label = Some(format!("Changed {title}"));
                }
            }
            Op::Colour { rgb, unity_setting } => {
                ui.label("Colour");
                if colour_button(ui, rgb) {
                    label = Some(format!("Changed {title}"));
                }
                if unity_setting_ui(ui, unity_setting, "Colour") {
                    label = Some(format!("Changed {title}"));
                }
            }
            Op::Image {
                path,
                usage,
                strength,
                unity_name,
            } => {
                ui.label("Picture");
                let shown = if path.is_empty() {
                    "None chosen".to_string()
                } else {
                    Path::new(path.as_str())
                        .file_name()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone())
                };
                ui.label(RichText::new(shown).strong()).note(path.as_str());
                match m.images.result(path) {
                    Some(Ok(img)) => {
                        ui.label(
                            RichText::new(format!("{} x {} pixels", img.width, img.height)).weak(),
                        );
                    }
                    Some(Err(e)) => {
                        ui.label(
                            RichText::new(format!("Problem: {e}"))
                                .color(Color32::from_rgb(0xE0, 0x7A, 0x7A)),
                        );
                    }
                    None => {}
                }
                ui.horizontal(|ui| {
                    pick_picture = ui
                        .button("Choose picture")
                        .note("Pick a PNG, JPG, TGA or BMP file. You can also drop a file on the window.")
                        .clicked();
                    reload_pictures = ui
                        .button("Read again")
                        .note("Reads every picture file again, after you change one in another program.")
                        .clicked();
                });
                ui.label("Kind of picture");
                for u in ImageUse::ALL {
                    if ui.radio_value(usage, u, u.label()).note(u.help()).changed() {
                        label = Some(format!("Changed {title}"));
                    }
                }
                if *usage == ImageUse::NormalMap {
                    ui.label("Bump strength");
                    if ui.add(egui::Slider::new(strength, 0.0..=2.0)).changed() {
                        label = Some(format!("Changed {title}"));
                    }
                }
                if self.settings.detail == Detail::Full {
                    ui.label("Name in Unity")
                        .note("The texture's name in Unity's Inspector. Empty uses the node's place in the graph.");
                    if ui.text_edit_singleline(unity_name).changed() {
                        label = Some(format!("Changed {title}"));
                    }
                }
            }
            Op::TexturePosition { tiling, offset } => {
                ui.label("Repeat across, down")
                    .note("How many times the picture fits across the surface. 2 shows it twice.");
                ui.horizontal(|ui| {
                    for v in tiling.iter_mut() {
                        if ui.add(egui::DragValue::new(v).speed(0.05)).changed() {
                            label = Some(format!("Changed {title}"));
                        }
                    }
                });
                ui.label("Shift across, down")
                    .note("Slides the picture. 0.5 moves it half its size.");
                ui.horizontal(|ui| {
                    for v in offset.iter_mut() {
                        if ui.add(egui::DragValue::new(v).speed(0.01)).changed() {
                            label = Some(format!("Changed {title}"));
                        }
                    }
                });
            }
            Op::Time { speed } => {
                ui.label("Speed (times real time)");
                if ui.add(egui::DragValue::new(speed).speed(0.01)).changed() {
                    label = Some(format!("Changed {title}"));
                }
            }
            _ => {}
        }

        // Values used when an input has no line linked to it.
        let infos: &[InputInfo] = node.kind.op.inputs();
        let mut header = false;
        for (i, info) in infos.iter().enumerate() {
            let pin = InPin { node: id, pin: i };
            if graph.source(pin).is_some() {
                continue;
            }
            if !header {
                ui.add_space(4.0);
                ui.label(RichText::new("Inputs with no line").weak())
                    .note("These values are used until something is linked to the input.");
                header = true;
            }
            match info.default {
                PinDefault::MeshUv => {
                    ui.label(format!("{}: the mesh's texture position", info.name))
                        .note(info.help);
                    continue;
                }
                PinDefault::FlatNormal => {
                    ui.label(format!("{}: flat (no bumps)", info.name))
                        .note(info.help);
                    continue;
                }
                PinDefault::SurfaceLight => {
                    ui.label(format!("{}: the light on the surface", info.name))
                        .note(info.help);
                    continue;
                }
                PinDefault::Value(_) => {}
            }
            let t = types.input(&graph, pin);
            let mut v = node.kind.input_value(i);
            ui.label(info.name).note(info.help);
            let changed = if info.ty == PinType::Fixed(ValueType::Vec3) {
                colour_button(ui, &mut v)
            } else {
                ui.horizontal(|ui| {
                    let mut any = false;
                    for x in v.iter_mut().take(t.width()) {
                        any |= ui.add(egui::DragValue::new(x).speed(0.01)).changed();
                    }
                    any
                })
                .inner
            };
            if changed {
                if node.kind.inputs.len() <= i {
                    node.kind.inputs.resize(infos.len(), [0.0; 3]);
                }
                node.kind.inputs[i] = v;
                label = Some(format!("Changed {}", info.name));
            }
        }

        if node.kind.removable() {
            ui.add_space(6.0);
            if ui
                .button("Remove node")
                .note("Takes this node out of the graph. Key: Delete. You can undo this.")
                .clicked()
            {
                m.library[m.current].material.graph.remove(id);
                m.view.selected.remove(&id);
                label = Some(format!("Removed {title}"));
            }
        }
        if let Some(l) = label {
            m.edit_label = Some(l);
        }
        if reload_pictures {
            m.images.reload();
            self.message = "Read every picture file again.".into();
        }
        if pick_picture
            && let Some(file) = crate::file_dialog::FileDialog::new()
                .add_filter("Picture", &["png", "jpg", "jpeg", "tga", "bmp"])
                .pick_file()
        {
            self.set_picture(id, &file);
        }
    }

    /// Point an Image node at a picture file.
    pub fn set_picture(&mut self, id: NodeId, file: &Path) {
        let m = &mut self.materials;
        if let Some(node) = m.library[m.current].material.graph.node_mut(id)
            && let Op::Image { path, usage, .. } = &mut node.kind.op
        {
            *path = file.to_string_lossy().into_owned();
            // A guess from the name; the Inspector shows it so it can be changed.
            let lower = path.to_lowercase();
            if lower.contains("normal") || lower.contains("_nrm") || lower.contains("_n.") {
                *usage = ImageUse::NormalMap;
            }
            let name = file
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            m.edit_label = Some(format!("Chose picture {name}"));
            self.message = format!("The Image node now reads {name}.");
        }
    }

    /// Pictures dropped on the window go to the picked Image node, or into
    /// a new Image node linked nowhere.
    pub fn material_dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        for file in files {
            let ext = file
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !["png", "jpg", "jpeg", "tga", "bmp"].contains(&ext.as_str()) {
                continue;
            }
            let picked_image = self.materials.view.selected.iter().copied().find(|id| {
                self.materials
                    .material()
                    .graph
                    .node(*id)
                    .is_some_and(|n| matches!(n.kind.op, Op::Image { .. }))
            });
            let id = match picked_image {
                Some(id) => id,
                None => {
                    self.materials.add_node(Op::Image {
                        path: String::new(),
                        usage: ImageUse::Colour,
                        strength: 1.0,
                        unity_name: String::new(),
                    });
                    *self
                        .materials
                        .view
                        .selected
                        .iter()
                        .next()
                        .expect("just added")
                }
            };
            self.set_picture(id, &file);
        }
    }

    fn material_export_section(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Export for Unity")
            .note(
                "Saves a URP shader, the pictures, and a settings file into exports/unity_materials. The README in that folder says how to set it up in Unity.",
            )
            .clicked()
        {
            self.export_material();
        }
        ui.label(
            RichText::new("Needs Unity's Universal Render Pipeline (URP) and Linear colour space.")
                .small()
                .weak(),
        );
    }

    pub fn export_material(&mut self) {
        let root = std::env::current_dir()
            .unwrap_or_default()
            .join("exports")
            .join("unity_materials");
        let material = self.materials.material().clone();
        self.message = match tf_material::export::export_unity(&material, &root) {
            Ok(report) => {
                for p in &report.problems {
                    self.notices.push(format!("{}: {p}", material.name));
                }
                let extra = if report.problems.is_empty() {
                    String::new()
                } else {
                    format!(
                        " {} picture(s) are missing; see Notices.",
                        report.problems.len()
                    )
                };
                format!(
                    "Saved {} for Unity to {}.{extra}",
                    material.name,
                    report.folder.display()
                )
            }
            Err(e) => format!("Could not export {}: {e}", material.name),
        };
    }

    /// Record finished edits in History and save the changed files. Runs at
    /// the end of every frame; waits while a mouse button is held or a text
    /// box is being typed in, so one drag is one History line.
    pub fn commit_material_edits(&mut self, ctx: &egui::Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_material_edits();
        }
    }

    /// Record material edits not yet in History, right now.
    pub fn flush_material_edits(&mut self) {
        let m = &mut self.materials;
        if m.library == m.committed {
            return;
        }
        let label = m
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed material".into());
        let name = m.material().name.clone();
        let before = std::mem::replace(&mut m.committed, m.library.clone());
        let problems = m.sync_files(&before);
        self.history
            .push(format!("{label} ({name})"), Snapshot::materials(before));
        for p in problems {
            self.notices.push(p);
        }
    }
}

/// A pick from the right-click menu of a material or texture in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryAction {
    Copy,
    PasteNew,
    PasteOver,
}

/// The right-click menu of a material or texture (`what`) in the list.
/// `pasteable`: a whole one has been copied.
pub fn library_menu(ui: &mut egui::Ui, what: &str, pasteable: bool) -> Option<LibraryAction> {
    let mut out = None;
    if ui
        .button("Copy")
        .note(format!("Copies this {what}, to paste as a new one or over another. Key: Ctrl+C with no node picked"))
        .clicked()
    {
        out = Some(LibraryAction::Copy);
    }
    let nothing = format!("Copy a {what} first.");
    if ui
        .add_enabled(
            pasteable,
            egui::Button::new(format!("Paste as a new {what}")),
        )
        .note(format!(
            "Adds the copied {what} to the list. You can undo this. Key: Ctrl+V"
        ))
        .disabled_note(&nothing)
        .clicked()
    {
        out = Some(LibraryAction::PasteNew);
    }
    if ui
        .add_enabled(pasteable, egui::Button::new("Paste over this one"))
        .note(format!(
            "Gives this {what} the nodes and settings of the copied one. It keeps its name and file. You can undo this."
        ))
        .disabled_note(&nothing)
        .clicked()
    {
        out = Some(LibraryAction::PasteOver);
    }
    if out.is_some() {
        ui.close();
    }
    out
}

/// A colour button that changes `rgb` only when someone picks a colour.
/// egui's button turns the value into hue and back every frame, which moves
/// it a tiny bit even when nobody touches it; written straight into the
/// material, that would add a stray "Changed material" step to History.
fn colour_button(ui: &mut egui::Ui, rgb: &mut [f32; 3]) -> bool {
    let mut edit = *rgb;
    let changed = ui.color_edit_button_rgb(&mut edit).changed();
    if changed {
        *rgb = edit;
    }
    changed
}

/// "Editable in Unity" and the setting's name. Returns true if changed.
fn unity_setting_ui(ui: &mut egui::Ui, setting: &mut Option<String>, default: &str) -> bool {
    let mut on = setting.is_some();
    let mut changed = false;
    if ui
        .checkbox(&mut on, "Editable in Unity")
        .note("Shows this value in Unity's material Inspector, so it can be changed there without exporting again.")
        .changed()
    {
        *setting = on.then(|| default.to_string());
        changed = true;
    }
    if let Some(name) = setting {
        ui.label("Name in Unity");
        changed |= ui.text_edit_singleline(name).changed();
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::colour_button;
    use eframe::egui;

    /// Showing a colour button without touching it must leave the colour
    /// exactly as it was, or History gets a stray step.
    #[test]
    fn colour_button_leaves_untouched_colour_alone() {
        let ctx = egui::Context::default();
        // egui's own button turns this into [0.729, 0.45800015, 0.187].
        let start = [0.729, 0.458, 0.187];
        let mut rgb = start;
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                assert!(!colour_button(ui, &mut rgb));
            });
            out.textures_delta.clear();
        }
        assert_eq!(rgb, start);
    }
}
