//! The Textures page of Materials mode: make tiling textures from linked
//! nodes (noise, bricks, planks, blur, warp, colour), see them on a shape,
//! bake them to PNG files for Unity URP, or turn them into a material.
//!
//! Where things are (the same regions as the Materials page, see
//! docs/UI-RULES.md):
//! - Tool options strip: switch between Materials and Textures, Tidy up.
//! - Tool shelf: nodes to add.
//! - Library: presets first, then the saved textures.
//! - Viewport: the node graph (the same canvas as materials).
//! - Inspector: the live preview and each finished map, then the picked
//!   node's settings or the texture's settings, then Make a material and
//!   Export for Unity.
//!
//! Every change goes into the one undo list when the mouse button is let go
//! (or a text box is left), and the texture file is saved at the same time.

use crate::app::EditorApp;
use crate::graph_view::{self, Copied, GraphEvent, GraphLook, GraphView, NodeAction, PinLook};
use crate::help::Note;
use crate::history::Snapshot;
use crate::materials::MaterialEntry;
use crate::materials::{LibraryAction, library_menu};
use crate::settings::Detail;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, Color32, RichText};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use tf_material::tf_graph::{InPin, OutPin as MatOutPin};
use tf_material::{
    ImageData, ImageStore, ImageUse, MatNode, Material, MaterialPreview, Op, PreviewShape,
    PreviewView,
};
use tf_texture::export::{Channel, WrittenMap};
use tf_texture::nodes::Catalogue;
use tf_texture::tf_graph::{self, NodeId, NodeKind};
use tf_texture::{
    BlendMode, ColourStop, Evaluator, GradientKind, Group, Map, NoiseKind, Picture, PinKind,
    Preset, RESOLUTIONS, Sources, TexNode, TexOp, TextureDoc, TextureMaps,
};

/// Textures are worked out at this size while editing; baking uses the
/// texture's own size.
const PREVIEW_SIZE: usize = 256;
/// Node pictures are this many pixels across.
const SWATCH: usize = 128;
const PREVIEW_HEIGHT: f32 = 240.0;
const PROBLEM: Color32 = Color32::from_rgb(0xE0, 0x7A, 0x7A);

/// Names the 3D preview's material uses for the maps worked out in memory.
const MEM_BASE: &str = "terraforge-texture:base";
const MEM_NORMAL: &str = "terraforge-texture:normal";
const MEM_ROUGH: &str = "terraforge-texture:roughness";
const MEM_METAL: &str = "terraforge-texture:metallic";
const MEM_GLOW: &str = "terraforge-texture:glow";

/// One texture in the library and the file it is saved in.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureEntry {
    pub file: PathBuf,
    pub doc: TextureDoc,
}

/// Picture files and painted layers, read when a node first needs them and
/// kept until "Read again".
pub struct PictureFiles {
    pictures: RefCell<HashMap<String, Result<Arc<Picture>, String>>>,
    painted: RefCell<HashMap<String, Option<Arc<Picture>>>>,
    /// Painted layers are read from `<this>/<layer name>.png`.
    painted_dir: PathBuf,
    version: u64,
}

impl PictureFiles {
    pub fn new(painted_dir: PathBuf) -> Self {
        Self {
            pictures: RefCell::default(),
            painted: RefCell::default(),
            painted_dir,
            version: 0,
        }
    }

    /// Forget every picture, so changed files are read again.
    pub fn reload(&mut self) {
        self.pictures.borrow_mut().clear();
        self.painted.borrow_mut().clear();
        self.version += 1;
    }

    pub fn set_painted_dir(&mut self, dir: PathBuf) {
        if dir != self.painted_dir {
            self.painted_dir = dir;
            self.reload();
        }
    }
}

impl Sources for PictureFiles {
    fn picture(&self, path: &str) -> Option<Result<Arc<Picture>, String>> {
        if path.is_empty() {
            return None;
        }
        let mut cache = self.pictures.borrow_mut();
        let entry = cache
            .entry(path.to_string())
            .or_insert_with(|| Picture::load(Path::new(path)).map(Arc::new));
        Some(entry.clone())
    }

    fn painted(&self, name: &str) -> Option<Arc<Picture>> {
        let mut cache = self.painted.borrow_mut();
        cache
            .entry(name.to_string())
            .or_insert_with(|| {
                let file = self
                    .painted_dir
                    .join(format!("{}.png", painted_file_stem(name)));
                Picture::load(&file).ok().map(Arc::new)
            })
            .clone()
    }

    fn version(&self) -> u64 {
        self.version
    }
}

/// The file name a painted layer is saved under (without `.png`).
pub fn painted_file_stem(name: &str) -> String {
    tf_texture::texture::file_stem(name)
}

/// Which finished map the Inspector shows large.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapView {
    Shape,
    BaseColour,
    Normal,
    Roughness,
    Metallic,
    Height,
    Occlusion,
    Glow,
}

impl MapView {
    const MAPS: [MapView; 7] = [
        Self::BaseColour,
        Self::Normal,
        Self::Roughness,
        Self::Metallic,
        Self::Height,
        Self::Occlusion,
        Self::Glow,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Shape => "On a shape",
            Self::BaseColour => "Base colour",
            Self::Normal => "Normal",
            Self::Roughness => "Roughness",
            Self::Metallic => "Metallic",
            Self::Height => "Height",
            Self::Occlusion => "Shadows in creases",
            Self::Glow => "Glow",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::Shape => "Shows the texture on a ball, box or flat square, lit like in a game.",
            Self::BaseColour => "The colour of the surface, with no light or shadow.",
            Self::Normal => {
                "Bumps, as colours: flat is blue-purple. Unity uses this as the Normal Map."
            }
            Self::Roughness => "Black is shiny, white is matte.",
            Self::Metallic => "White is bare metal, black is everything else.",
            Self::Height => "White is high, black is low. Bumps are made from this.",
            Self::Occlusion => {
                "Dark where light hardly reaches, such as gaps between bricks (ambient occlusion)."
            }
            Self::Glow => "Light the surface gives off by itself. Black is none.",
        }
    }

    fn map(self, maps: &TextureMaps) -> Option<&Map> {
        Some(match self {
            Self::Shape => return None,
            Self::BaseColour => &maps.base_colour,
            Self::Normal => &maps.normal,
            Self::Roughness => &maps.roughness,
            Self::Metallic => &maps.metallic,
            Self::Height => &maps.height,
            Self::Occlusion => &maps.occlusion,
            Self::Glow => &maps.emissive,
        })
    }
}

/// What a bake running in the background will do with its maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobKind {
    Export,
    Material,
    /// Make a material and draw this ground paint layer (by id) with it.
    Ground {
        layer: u32,
    },
}

struct Job {
    kind: JobKind,
    name: String,
    rx: mpsc::Receiver<Result<(PathBuf, Vec<WrittenMap>), String>>,
}

pub struct TexturesState {
    /// True while Materials mode shows the Textures page.
    pub open: bool,
    pub library: Vec<TextureEntry>,
    pub current: usize,
    /// The library as last recorded in History and saved to disk.
    committed: Vec<TextureEntry>,
    /// Name of the change in progress, for the History list.
    pub edit_label: Option<String>,
    pub view: GraphView,
    pub show_more_nodes: bool,
    pub map_view: MapView,
    pub preview_view: PreviewView,
    folder: PathBuf,
    sources: PictureFiles,
    eval: Evaluator,
    /// The graph the previews were last worked out for.
    evaluated: Option<(tf_graph::Graph<TexNode>, u64)>,
    maps: Option<TextureMaps>,
    swatches: HashMap<NodeId, egui::TextureHandle>,
    output_swatch: Option<egui::TextureHandle>,
    map_pictures: HashMap<&'static str, egui::TextureHandle>,
    images: ImageStore,
    preview_material: Material,
    gpu: Option<MaterialPreview>,
    gpu_texture: Option<egui::TextureId>,
    job: Option<Job>,
    /// Files that could not be read when TerraForge started.
    pub load_problems: Vec<String>,
    /// What Ctrl+C took: nodes, one node's settings or a whole texture.
    pub copied: Option<Copied<TexNode, TextureDoc>>,
}

impl TexturesState {
    /// Bake a library texture by its file name (stem), for fill layers in
    /// texture painting.
    pub fn bake_by_stem(&self, stem: &str, size: usize) -> Option<tf_texture::TextureMaps> {
        let e = self
            .library
            .iter()
            .find(|e| e.file.file_stem().is_some_and(|s| s == stem))?;
        Some(tf_texture::bake(&e.doc.graph, size, &self.sources))
    }

    /// Load every texture in `folder`. With none, start with a stone
    /// preset so there is something to look at.
    pub fn load(folder: PathBuf) -> Self {
        let mut library = Vec::new();
        let mut load_problems = Vec::new();
        for (file, result) in tf_texture::texture::load_folder(&folder) {
            match result {
                Ok(doc) => library.push(TextureEntry { file, doc }),
                Err(e) => load_problems.push(format!("Could not read {}: {e}", file.display())),
            }
        }
        let fresh = library.is_empty();
        if fresh {
            let doc = tf_texture::presets::build(Preset::Stone, "Stone");
            library.push(TextureEntry {
                file: folder.join(format!(
                    "{}.{}",
                    tf_texture::texture::file_stem(&doc.name),
                    tf_texture::FILE_EXTENSION
                )),
                doc,
            });
        }
        let painted = painted_dir(&folder, &library[0].doc.name);
        let mut s = Self {
            open: false,
            committed: if fresh { Vec::new() } else { library.clone() },
            library,
            current: 0,
            edit_label: None,
            view: GraphView::default(),
            show_more_nodes: false,
            map_view: MapView::Shape,
            preview_view: PreviewView::default(),
            folder,
            sources: PictureFiles::new(painted),
            eval: Evaluator::new(),
            evaluated: None,
            maps: None,
            swatches: HashMap::new(),
            output_swatch: None,
            map_pictures: HashMap::new(),
            images: ImageStore::default(),
            preview_material: preview_material(),
            gpu: None,
            gpu_texture: None,
            job: None,
            load_problems,
            copied: None,
        };
        // Save the starter texture straight away, without a History line.
        if fresh {
            s.sync_files(&[]);
            s.committed = s.library.clone();
        }
        s
    }

    pub fn doc(&self) -> &TextureDoc {
        &self.library[self.current].doc
    }

    pub fn doc_mut(&mut self) -> &mut TextureDoc {
        &mut self.library[self.current].doc
    }

    pub fn label(&mut self, label: impl Into<String>) {
        self.edit_label = Some(label.into());
    }

    /// Show another texture: start its previews afresh.
    fn pick(&mut self, i: usize) {
        self.current = i;
        self.view = GraphView::default();
        self.forget_previews();
    }

    fn forget_previews(&mut self) {
        self.eval = Evaluator::new();
        self.evaluated = None;
        self.swatches.clear();
        let dir = painted_dir(&self.folder, &self.doc().name);
        self.sources.set_painted_dir(dir);
    }

    /// The folder the library is saved in.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Bring in the textures an opened scene holds, by file name (without
    /// extension), as `MaterialsState::merge_from_scene` does. Returns
    /// problems saving the files.
    pub fn merge_from_scene(&mut self, items: Vec<(String, TextureDoc)>) -> Vec<String> {
        let ext = tf_texture::FILE_EXTENSION;
        for (stem, doc) in items {
            let stem =
                if stem.trim().is_empty() || stem.contains(['/', '\\']) || stem.starts_with('.') {
                    tf_texture::texture::file_stem(&doc.name)
                } else {
                    stem
                };
            let file = self.folder.join(format!("{stem}.{ext}"));
            match self.library.iter_mut().find(|e| e.file == file) {
                Some(e) => e.doc = doc,
                None => self.library.push(TextureEntry { file, doc }),
            }
        }
        let old = std::mem::take(&mut self.committed);
        let kept: Vec<TextureEntry> = old
            .into_iter()
            .filter(|o| self.library.iter().any(|e| e.file == o.file))
            .collect();
        let problems = self.sync_files(&kept);
        self.committed = self.library.clone();
        self.current = self.current.min(self.library.len().saturating_sub(1));
        // Painted layers may have been written: read them again.
        self.sources.reload();
        self.forget_previews();
        problems
    }

    /// After undo or redo replaced the library.
    pub fn after_undo(&mut self) {
        let old = std::mem::take(&mut self.committed);
        self.current = self.current.min(self.library.len().saturating_sub(1));
        let graph = &self.library[self.current].doc.graph;
        self.view.selected.retain(|id| graph.node(*id).is_some());
        self.sync_files(&old);
        self.committed = self.library.clone();
        self.forget_previews();
    }

    /// Save changed textures, and move files of removed ones into
    /// `textures/Removed` so nothing is lost.
    fn sync_files(&mut self, old: &[TextureEntry]) -> Vec<String> {
        let mut problems = Vec::new();
        for e in &self.library {
            if old.iter().any(|o| o == e) {
                continue;
            }
            if let Err(err) = e.doc.save(&e.file) {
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

    fn unused_file(&self, name: &str) -> PathBuf {
        let stem = tf_texture::texture::file_stem(name);
        let ext = tf_texture::FILE_EXTENSION;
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

    fn unused_name(&self, base: &str) -> String {
        let mut n = 1;
        loop {
            let name = if n == 1 {
                base.to_string()
            } else {
                format!("{base} {n}")
            };
            if !self.library.iter().any(|e| e.doc.name == name) {
                return name;
            }
            n += 1;
        }
    }

    /// Add a texture to the library and show it.
    fn add_doc(&mut self, mut doc: TextureDoc, label: String) {
        doc.name = self.unused_name(&doc.name);
        let file = self.unused_file(&doc.name);
        self.library.push(TextureEntry { file, doc });
        self.pick(self.library.len() - 1);
        self.view.fit_next_frame();
        self.label(label);
    }

    /// Work out the previews again if the graph or its pictures changed.
    fn update_previews(&mut self, ctx: &egui::Context) {
        let key = (self.doc().graph.clone(), self.sources.version());
        if self.evaluated.as_ref() == Some(&key) {
            return;
        }
        let graph = key.0.clone();
        let redone = self.eval.run(&graph, PREVIEW_SIZE, &self.sources);
        self.evaluated = Some(key);
        self.swatches.retain(|id, _| graph.node(*id).is_some());
        for id in graph.order() {
            if !redone.contains(&id) && self.swatches.contains_key(&id) {
                continue;
            }
            let Some(map) = self.eval.maps(id).and_then(|m| m.first()) else {
                continue;
            };
            let image = swatch_image(&map.resized(SWATCH));
            match self.swatches.get_mut(&id) {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    let t = ctx.load_texture(
                        format!("texture swatch {id:?}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.swatches.insert(id, t);
                }
            }
        }
        let maps = tf_texture::final_maps(&graph, &self.eval);
        if self.maps.as_ref() != Some(&maps) {
            set_texture(
                ctx,
                &mut self.output_swatch,
                "texture output",
                swatch_image(&maps.base_colour.resized(SWATCH)),
            );
            for v in MapView::MAPS {
                let map = v.map(&maps).expect("a map");
                let image = swatch_image(map);
                match self.map_pictures.get_mut(v.label()) {
                    Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        let t = ctx.load_texture(
                            format!("texture map {}", v.label()),
                            image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.map_pictures.insert(v.label(), t);
                    }
                }
            }
            self.images
                .insert(MEM_BASE, image_data(&maps.base_colour, true));
            self.images
                .insert(MEM_NORMAL, image_data(&maps.normal, false));
            self.images
                .insert(MEM_ROUGH, image_data(&maps.roughness, false));
            self.images
                .insert(MEM_METAL, image_data(&maps.metallic, false));
            self.images
                .insert(MEM_GLOW, image_data(&maps.emissive, true));
            self.maps = Some(maps);
        }
    }

    /// Add a node in the middle of the view, below any node already there.
    fn add_node(&mut self, op: TexOp) {
        let title = op.title();
        let c = self.view.centre();
        let size = graph_view::node_size(&TexNode::new(op.clone()));
        let mut pos = [c[0] - size[0] * 0.5, c[1] - size[1] * 0.5];
        let graph = &mut self.library[self.current].doc.graph;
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
        let id = graph.add(TexNode::new(op), pos);
        self.view.show_area(pos, size);
        self.view.selected.clear();
        self.view.selected.insert(id);
        self.label(format!("Added {title}"));
    }

    /// Start baking the current texture at its own size in the background.
    fn start_job(&mut self, kind: JobKind, root: PathBuf) {
        self.start_job_for(self.current, kind, root);
    }

    /// Bake texture `index` in the background into its maps folder, then
    /// draw ground paint layer `layer` (by id) with a material that reads
    /// them. Returns false when another bake is still running.
    pub(crate) fn bake_for_ground(&mut self, index: usize, layer: u32) -> bool {
        if self.job.is_some() || index >= self.library.len() {
            return false;
        }
        self.start_job_for(index, JobKind::Ground { layer }, self.folder.clone());
        true
    }

    /// The texture being baked for a ground layer, and that layer's id.
    pub(crate) fn ground_bake(&self) -> Option<(&str, u32)> {
        match &self.job {
            Some(Job {
                kind: JobKind::Ground { layer },
                name,
                ..
            }) => Some((name, *layer)),
            _ => None,
        }
    }

    /// True while any bake runs in the background.
    pub(crate) fn baking(&self) -> bool {
        self.job.is_some()
    }

    fn start_job_for(&mut self, index: usize, kind: JobKind, root: PathBuf) {
        if self.job.is_some() {
            return;
        }
        let doc = self.library[index].doc.clone();
        let painted = painted_dir(&self.folder, &doc.name);
        let textures = self.folder.clone();
        let (tx, rx) = mpsc::channel();
        let name = doc.name.clone();
        std::thread::spawn(move || {
            let sources = PictureFiles::new(painted);
            let maps = tf_texture::bake(&doc.graph, doc.resolution as usize, &sources);
            let result = match kind {
                JobKind::Export => tf_texture::export::export_unity(&doc, &maps, &root)
                    .map(|r| (r.folder, r.files)),
                JobKind::Material | JobKind::Ground { .. } => {
                    let stem = tf_texture::texture::file_stem(&doc.name);
                    let folder = textures.join(&stem);
                    tf_texture::export::write_maps(&maps, &folder, &stem).map(|f| (folder, f))
                }
            };
            let _ = tx.send(result);
        });
        self.job = Some(Job { kind, name, rx });
    }
}

/// The material in `library` that reads pictures from `folder` (made by
/// "Make a material from this" or for a ground layer), if there is one.
pub(crate) fn material_reading(library: &[MaterialEntry], folder: &Path) -> Option<usize> {
    let prefix = folder.to_string_lossy().into_owned();
    library.iter().position(|e| {
        e.material.graph.nodes().iter().any(|n| match &n.kind.op {
            Op::Image { path, .. } => path.starts_with(&prefix),
            _ => false,
        })
    })
}

/// Where a texture's painted layers are read from:
/// `textures/<texture>/painted/<layer>.png`.
pub fn painted_dir(folder: &Path, texture_name: &str) -> PathBuf {
    folder
        .join(tf_texture::texture::file_stem(texture_name))
        .join("painted")
}

fn swatch_image(map: &Map) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([map.size, map.size], &map.to_rgba8(true))
}

fn image_data(map: &Map, srgb: bool) -> ImageData {
    ImageData {
        width: map.size as u32,
        height: map.size as u32,
        rgba: map.to_rgba8(srgb),
    }
}

fn set_texture(
    ctx: &egui::Context,
    slot: &mut Option<egui::TextureHandle>,
    name: &str,
    image: egui::ColorImage,
) {
    match slot {
        Some(t) => t.set(image, egui::TextureOptions::LINEAR),
        None => *slot = Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR)),
    }
}

/// The material the 3D preview draws: the maps worked out in memory.
fn preview_material() -> Material {
    let image = |path: &str, usage| Op::Image {
        path: path.into(),
        usage,
        strength: 1.0,
        unity_name: String::new(),
    };
    material_with_maps(
        "Texture preview",
        &[
            (Channel::BaseColor, image(MEM_BASE, ImageUse::Colour)),
            (Channel::Normal, image(MEM_NORMAL, ImageUse::NormalMap)),
            (Channel::Roughness, image(MEM_ROUGH, ImageUse::Data)),
            (
                Channel::MetallicSmoothness,
                image(MEM_METAL, ImageUse::Data),
            ),
            (Channel::Emission, image(MEM_GLOW, ImageUse::Colour)),
        ],
    )
}

/// A material made of Image nodes reading baked maps, linked to the
/// Material output. Grey maps go through Split (their red part) to the
/// number inputs. Metallic is read from the red of MetallicSmoothness.
pub fn material_with_maps(name: &str, images: &[(Channel, Op)]) -> Material {
    // Material output inputs: Base colour, Metallic, Roughness, Normal, Emissive.
    const BASE: usize = 0;
    const METALLIC: usize = 1;
    const ROUGHNESS: usize = 2;
    const NORMAL: usize = 3;
    const GLOW: usize = 4;
    let mut m = Material::new(name);
    // Start from the output alone.
    let out = m.output();
    let extra: Vec<_> = m
        .graph
        .nodes()
        .iter()
        .map(|n| n.id)
        .filter(|id| *id != out)
        .collect();
    for id in extra {
        m.graph.remove(id);
    }
    let link = |m: &mut Material, from: tf_material::tf_graph::NodeId, pin: usize, to: usize| {
        let _ = m
            .graph
            .connect(MatOutPin { node: from, pin }, InPin { node: out, pin: to });
    };
    for (channel, op) in images {
        let target = match channel {
            Channel::BaseColor => BASE,
            Channel::Normal => NORMAL,
            Channel::MetallicSmoothness => METALLIC,
            Channel::Roughness => ROUGHNESS,
            Channel::Emission => GLOW,
            Channel::Height | Channel::Occlusion => continue,
        };
        let id = m.graph.add(MatNode::new(op.clone()), [-500.0, 0.0]);
        if matches!(target, METALLIC | ROUGHNESS) {
            let split = m.graph.add(MatNode::new(Op::Split), [-250.0, 0.0]);
            let _ = m.graph.connect(
                MatOutPin { node: id, pin: 0 },
                InPin {
                    node: split,
                    pin: 0,
                },
            );
            link(&mut m, split, 0, target);
        } else {
            link(&mut m, id, 0, target);
        }
    }
    tf_material::tf_graph::auto_arrange(
        &mut m.graph,
        graph_view::node_size,
        tf_material::tf_graph::ArrangeSpacing::default(),
        Some(out),
    );
    m
}

/// A material reading the PNG files a bake wrote.
pub fn material_from_files(name: &str, files: &[WrittenMap]) -> Material {
    let images: Vec<(Channel, Op)> = files
        .iter()
        .map(|f| {
            let usage = match f.channel {
                Channel::BaseColor | Channel::Emission => ImageUse::Colour,
                Channel::Normal => ImageUse::NormalMap,
                _ => ImageUse::Data,
            };
            (
                f.channel,
                Op::Image {
                    path: f.path.to_string_lossy().into_owned(),
                    usage,
                    strength: 1.0,
                    unity_name: f.channel.suffix().into(),
                },
            )
        })
        .collect();
    material_with_maps(name, &images)
}

fn kind_colour(ui: &egui::Ui, k: PinKind) -> Color32 {
    match k {
        PinKind::Grey => Color32::from_rgb(0xA9, 0xB0, 0xB8),
        PinKind::Colour => ui.visuals().selection.bg_fill,
        PinKind::Normal => Color32::from_rgb(0x9A, 0x96, 0xE8),
        PinKind::Same => Color32::from_rgb(0xE0, 0xB9, 0x6A),
    }
}

struct Look<'a> {
    /// Node pictures, the Texture output's included.
    swatches: &'a HashMap<NodeId, egui::TextureHandle>,
    colours: [Color32; 4],
}

impl Look<'_> {
    fn colour(&self, k: PinKind) -> Color32 {
        match k {
            PinKind::Grey => self.colours[0],
            PinKind::Colour => self.colours[1],
            PinKind::Normal => self.colours[2],
            PinKind::Same => self.colours[3],
        }
    }
}

impl GraphLook<TexNode> for Look<'_> {
    fn title(&self, _id: NodeId, kind: &TexNode) -> String {
        kind.op.title().into()
    }

    fn help(&self, _id: NodeId, kind: &TexNode) -> String {
        kind.op.help().into()
    }

    fn input(&self, _id: NodeId, kind: &TexNode, pin: usize) -> PinLook {
        let info = &kind.op.inputs()[pin];
        PinLook {
            name: info.name.into(),
            help: info.help.into(),
            kind_word: info.kind.word().into(),
            colour: self.colour(info.kind),
        }
    }

    fn output(&self, _id: NodeId, kind: &TexNode, pin: usize) -> PinLook {
        let info = &kind.op.outputs()[pin];
        PinLook {
            name: info.name.into(),
            help: info.help.into(),
            kind_word: info.kind.word().into(),
            colour: self.colour(info.kind),
        }
    }

    fn preview(&self, id: NodeId) -> Option<egui::TextureId> {
        self.swatches.get(&id).map(|t| t.id())
    }

    fn badge(&self, _id: NodeId, kind: &TexNode) -> Option<String> {
        match &kind.op {
            TexOp::PaintedLayer { .. } => Some("Painted".into()),
            _ => None,
        }
    }
}

// ---- Small settings widgets ------------------------------------------------------

/// Settings fewer people need, folded away unless the Full view is on.
fn advanced(ui: &mut egui::Ui, open: bool, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    egui::CollapsingHeader::new("Advanced")
        .default_open(open)
        .show(ui, add)
        .body_returned
        .unwrap_or(false)
}

/// A size given as part of the texture's width, shown in per cent.
fn part_of_width(ui: &mut egui::Ui, name: &str, help: &str, v: &mut f32, max: f32) -> bool {
    ui.label(name).note(help);
    let mut pct = *v * 100.0;
    let changed = ui
        .add(
            egui::Slider::new(&mut pct, 0.0..=max * 100.0)
                .suffix("% of width")
                .max_decimals(2),
        )
        .note(help)
        .changed();
    if changed {
        *v = pct / 100.0;
    }
    changed
}

fn amount(
    ui: &mut egui::Ui,
    name: &str,
    help: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    ui.label(name).note(help);
    ui.add(egui::Slider::new(v, range)).note(help).changed()
}

fn count(
    ui: &mut egui::Ui,
    name: &str,
    help: &str,
    v: &mut u32,
    range: std::ops::RangeInclusive<u32>,
) -> bool {
    ui.label(name).note(help);
    ui.add(egui::Slider::new(v, range)).note(help).changed()
}

fn pair(ui: &mut egui::Ui, name: &str, help: &str, v: &mut [u32; 2], max: u32) -> bool {
    ui.label(name).note(help);
    ui.horizontal(|ui| {
        let mut any = false;
        for (x, word) in v.iter_mut().zip(["across", "down"]) {
            any |= ui
                .add(
                    egui::DragValue::new(x)
                        .range(1..=max)
                        .suffix(format!(" {word}")),
                )
                .note(help)
                .changed();
        }
        any
    })
    .inner
}

/// The number that picks a random layout, with a button to try another.
fn variation(ui: &mut egui::Ui, v: &mut u32) -> bool {
    let help = "Changes the random layout. Any number works; the same number always gives the same layout.";
    ui.label("Variation").note(help);
    ui.horizontal(|ui| {
        let mut changed = ui
            .add(egui::DragValue::new(v).range(0..=99_999))
            .note(help)
            .changed();
        if ui
            .button("Try another")
            .note("Picks the next variation.")
            .clicked()
        {
            *v = v.wrapping_add(1) % 100_000;
            changed = true;
        }
        changed
    })
    .inner
}

fn colour_of(rgb: [f32; 3]) -> Color32 {
    Color32::from(egui::Rgba::from_rgb(rgb[0], rgb[1], rgb[2]))
}

/// Colour stops along a line, with a picture of the result.
fn gradient_editor(ui: &mut egui::Ui, stops: &mut Vec<ColourStop>) -> bool {
    let mut changed = false;
    let width = ui.available_width().min(260.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let steps = 48;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let c = tf_texture::ops::gradient_colour(stops, (t0 + t1) * 0.5);
        let r = egui::Rect::from_min_max(
            egui::pos2(rect.left() + t0 * width, rect.top()),
            egui::pos2(rect.left() + t1 * width + 0.5, rect.bottom()),
        );
        painter.rect_filled(r, 0.0, colour_of(c));
    }
    ui.label(
        RichText::new("Dark parts of the input take the first colour, light parts the last.")
            .small()
            .weak(),
    );
    let mut remove = None;
    let can_remove = stops.len() > 2;
    for (i, s) in stops.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            changed |= ui
                .color_edit_button_rgb(&mut s.rgb)
                .note("The colour at this point.")
                .changed();
            let mut pct = s.at * 100.0;
            if ui
                .add(
                    egui::Slider::new(&mut pct, 0.0..=100.0)
                        .suffix("%")
                        .max_decimals(0),
                )
                .note("Where along the line from dark to light this colour sits.")
                .changed()
            {
                s.at = pct / 100.0;
                changed = true;
            }
            if ui
                .add_enabled(can_remove, egui::Button::new("Remove"))
                .note("Takes this colour out.")
                .disabled_note("A gradient needs at least two colours.")
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        stops.remove(i);
        changed = true;
    }
    if ui
        .button("Add colour")
        .note("Adds a colour halfway along the widest gap.")
        .clicked()
    {
        stops.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut best = (0.0, 0.5);
        for w in stops.windows(2) {
            let gap = w[1].at - w[0].at;
            if gap > best.0 {
                best = (gap, (w[0].at + w[1].at) * 0.5);
            }
        }
        let at = best.1;
        stops.push(ColourStop {
            at,
            rgb: tf_texture::ops::gradient_colour(stops, at),
        });
        changed = true;
    }
    if changed {
        stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    changed
}

/// A small square to draw the curve in: drag points, double-click to add
/// one, right-click a point to take it out.
fn curve_editor(ui: &mut egui::Ui, points: &mut Vec<[f32; 2]>) -> bool {
    let side = ui.available_width().min(200.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
    let response = response.note(
        "Drag a point to move it. Double-click to add a point. Right-click a point to take it out.",
    );
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color);
    let line = visuals.widgets.noninteractive.bg_stroke;
    for i in 1..4 {
        let t = i as f32 / 4.0;
        let x = rect.left() + t * side;
        let y = rect.top() + t * side;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            line,
        );
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            line,
        );
    }
    let to_screen =
        |p: [f32; 2]| egui::pos2(rect.left() + p[0] * side, rect.bottom() - p[1] * side);
    let from_screen = |p: egui::Pos2| {
        [
            ((p.x - rect.left()) / side).clamp(0.0, 1.0),
            ((rect.bottom() - p.y) / side).clamp(0.0, 1.0),
        ]
    };
    let curve = tf_texture::ops::Curve::new(points);
    let samples: Vec<egui::Pos2> = (0..=64)
        .map(|i| {
            let x = i as f32 / 64.0;
            to_screen([x, curve.eval(x).clamp(0.0, 1.0)])
        })
        .collect();
    let accent = visuals.selection.bg_fill;
    painter.add(egui::Shape::line(samples, egui::Stroke::new(2.0, accent)));

    let drag_id = response.id.with("dragging");
    let mut changed = false;
    let nearest = |pos: egui::Pos2, points: &[[f32; 2]]| {
        points
            .iter()
            .enumerate()
            .map(|(i, p)| (i, to_screen(*p).distance(pos)))
            .filter(|(_, d)| *d < 12.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    if response.drag_started()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let hit = nearest(pos, points);
        ui.data_mut(|d| d.insert_temp(drag_id, hit));
    }
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(Some(i)) = ui.data(|d| d.get_temp::<Option<usize>>(drag_id))
        && i < points.len()
    {
        let mut p = from_screen(pos);
        // A point stays between its neighbours, so the curve keeps going right.
        let lo = if i > 0 { points[i - 1][0] + 0.01 } else { 0.0 };
        let hi = if i + 1 < points.len() {
            points[i + 1][0] - 0.01
        } else {
            1.0
        };
        p[0] = p[0].clamp(lo.min(hi), hi.max(lo));
        if points[i] != p {
            points[i] = p;
            changed = true;
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Option<usize>>(drag_id));
    }
    if response.double_clicked()
        && let Some(pos) = response.interact_pointer_pos()
        && nearest(pos, points).is_none()
    {
        let p = from_screen(pos);
        points.push([p[0], curve.eval(p[0]).clamp(0.0, 1.0)]);
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        changed = true;
    }
    if response.secondary_clicked()
        && points.len() > 2
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(i) = nearest(pos, points)
    {
        points.remove(i);
        changed = true;
    }
    for p in points.iter() {
        painter.circle(
            to_screen(*p),
            5.0,
            visuals.widgets.inactive.bg_fill,
            egui::Stroke::new(1.5, accent),
        );
    }
    changed
}

impl EditorApp {
    /// Materials | Textures, at the left of the tool options strip.
    pub fn material_page_switch(&mut self, ui: &mut egui::Ui) {
        let open = &mut self.textures.open;
        if ui
            .selectable_label(!*open, "Materials")
            .note("Build materials: how a surface looks and shines, for Unity URP.")
            .clicked()
        {
            *open = false;
        }
        if ui
            .selectable_label(*open, "Textures")
            .note(
                "Make tiling textures (stone, wood, grass, paper) from noise and patterns, and bake them to pictures.",
            )
            .clicked()
        {
            *open = true;
        }
        ui.separator();
    }

    // ---- Tool shelf: nodes to add -------------------------------------------

    pub fn texture_shelf(&mut self, ui: &mut egui::Ui) {
        let all = self.settings.detail == Detail::Full || self.textures.show_more_nodes;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui_kit::list_header(ui, Kind::Parts, "Add node", None, |_| {});
                ui_kit::does(ui, "Click to add it to the graph.");
                let catalogue = TexOp::catalogue();
                for group in Group::ALL {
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
                            self.textures.add_node(c.op.clone());
                        }
                    }
                }
                ui.add_space(6.0);
                if self.settings.detail == Detail::Simple {
                    let (label, help) = if self.textures.show_more_nodes {
                        (
                            "Show fewer nodes",
                            "Shows only the nodes most textures need.",
                        )
                    } else {
                        (
                            "Show more nodes",
                            "Shows every node, such as scales, curves, edges and painted layers.",
                        )
                    };
                    if ui.add(egui::Button::new(label).wrap()).note(help).clicked() {
                        self.textures.show_more_nodes = !self.textures.show_more_nodes;
                    }
                }
            });
    }

    // ---- Library: presets, then the saved textures ------------------------------

    pub fn texture_library(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.textures;
        ui_kit::list_header(ui, Kind::Start, "Start from a preset", None, |_| {});
        ui.horizontal_wrapped(|ui| {
            for preset in Preset::ALL {
                if ui
                    .button(preset.label())
                    .note(format!(
                        "{} Adds a new texture to change; your others stay as they are.",
                        preset.help()
                    ))
                    .clicked()
                {
                    let doc = tf_texture::presets::build(preset, preset.label());
                    t.add_doc(doc, format!("Made texture from preset {}", preset.label()));
                }
            }
        });
        ui.separator();
        let count = t.library.len();
        ui_kit::list_header(ui, Kind::Look, "Textures", Some(count), |_| {});
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Duplicate")
                .note("Makes a copy of the picked texture to change. To copy it and paste it somewhere else, right-click it in the list or press Ctrl+C with no node picked.")
                .clicked()
            {
                let mut copy = t.doc().clone();
                copy.name = format!("{} copy", copy.name);
                let label = format!("Copied texture {}", t.doc().name);
                t.add_doc(copy, label);
            }
            let can_remove = t.library.len() > 1;
            if ui
                .add_enabled(can_remove, egui::Button::new("Remove"))
                .note(
                    "Takes the picked texture out of the library. Its file moves to textures/Removed. You can undo this.",
                )
                .disabled_note("The last texture cannot be removed.")
                .clicked()
            {
                let gone = t.library.remove(t.current);
                let i = t.current.min(t.library.len() - 1);
                t.pick(i);
                t.label(format!("Removed texture {}", gone.doc.name));
            }
        });
        let pasteable = matches!(t.copied, Some(Copied::Whole(_)));
        let mut menu: Option<(usize, LibraryAction)> = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let mut pick = None;
                for (i, e) in t.library.iter().enumerate() {
                    let row = egui::Button::selectable(i == t.current, &e.doc.name)
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    let row = ui.add(row).note(format!(
                        "Saved in {}. Right-click to copy it or paste over it.",
                        e.file.display()
                    ));
                    if row.clicked() {
                        pick = Some(i);
                    }
                    row.context_menu(|ui| {
                        if let Some(a) = library_menu(ui, "texture", pasteable) {
                            menu = Some((i, a));
                        }
                    });
                }
                if let Some(i) = pick
                    && i != t.current
                {
                    t.pick(i);
                }
                for p in &t.load_problems {
                    ui.label(RichText::new(format!("Problem: {p}")).color(PROBLEM));
                }
            });
        match menu {
            Some((i, LibraryAction::Copy)) => self.copy_whole_texture(ui.ctx(), i),
            Some((_, LibraryAction::PasteNew)) => self.paste_texture_as_new(),
            Some((i, LibraryAction::PasteOver)) => self.paste_texture_over(i),
            None => {}
        }
    }

    // ---- Copy and paste -------------------------------------------------------------

    /// Ctrl+C, Ctrl+V and the other node keys on the Textures page, or a
    /// pick from a right-click menu (`at`: where the menu was opened).
    pub fn texture_node_action(
        &mut self,
        ctx: &egui::Context,
        action: NodeAction,
        at: Option<[f32; 2]>,
    ) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let t = &mut self.textures;
        let at = at.unwrap_or_else(|| t.view.paste_spot(pointer));
        let entry = &mut t.library[t.current];
        let title = |k: &TexNode| k.op.title().to_string();
        let done = t
            .view
            .act(&mut entry.doc.graph, &mut t.copied, action, at, &title);
        match done {
            Some(done) => self.after_node_action(ctx, done, true),
            None if action == NodeAction::Copy => {
                let i = self.textures.current;
                self.copy_whole_texture(ctx, i);
            }
            None if action == NodeAction::Paste => self.paste_texture_as_new(),
            None => {}
        }
    }

    /// Put texture `i` of the library on the clipboard.
    pub fn copy_whole_texture(&mut self, ctx: &egui::Context, i: usize) {
        let t = &mut self.textures;
        let Some(entry) = t.library.get(i) else {
            return;
        };
        let name = entry.doc.name.clone();
        t.copied = Some(Copied::Whole(entry.doc.clone()));
        ctx.copy_text(format!("TerraForge: texture {name}"));
        self.message = format!(
            "Copied texture {name}. Ctrl+V adds it as a new texture; right-click a texture to paste over it."
        );
    }

    /// Add the copied texture to the library as a new one.
    pub fn paste_texture_as_new(&mut self) {
        let t = &mut self.textures;
        let Some(Copied::Whole(doc)) = &t.copied else {
            self.message = "Copy a texture first: right-click it in the list and pick Copy.".into();
            return;
        };
        let mut doc = doc.clone();
        doc.name = format!("{} copy", doc.name);
        let label = format!("Pasted texture {}", doc.name);
        t.add_doc(doc, label);
        let name = t.doc().name.clone();
        self.message = format!("Pasted the copied texture as {name}. Ctrl+Z takes it out again.");
    }

    /// Give texture `i` the copied texture's nodes and size. It keeps its
    /// own name and file.
    pub fn paste_texture_over(&mut self, i: usize) {
        let t = &mut self.textures;
        let Some(Copied::Whole(copied)) = &t.copied else {
            self.message = "Copy a texture first: right-click it in the list and pick Copy.".into();
            return;
        };
        let Some(entry) = t.library.get(i) else {
            return;
        };
        let target = entry.doc.name.clone();
        let mut doc = copied.clone();
        doc.name = target.clone();
        if entry.doc == doc {
            self.message = format!("{target} is already the same as the copied texture.");
            return;
        }
        let from = copied.name.clone();
        t.library[i].doc = doc;
        t.pick(i);
        t.view.fit_next_frame();
        t.label(format!("Pasted {from} over {target}"));
        self.message = format!("{target} now has the nodes of {from}. Ctrl+Z puts it back.");
    }

    // ---- Tool options strip ---------------------------------------------------------

    pub fn texture_tool_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            self.material_page_switch(ui);
            ui.label(RichText::new(self.textures.doc().name.clone()).strong());
            ui.separator();
            if ui
                .button("Tidy up")
                .note("Puts the nodes in neat columns, flowing left to right into the Texture output. You can undo this.")
                .clicked()
            {
                let t = &mut self.textures;
                let anchor = t.doc().output_id();
                tf_graph::auto_arrange(
                    &mut t.doc_mut().graph,
                    graph_view::node_size,
                    tf_graph::ArrangeSpacing::default(),
                    anchor,
                );
                t.view.fit_next_frame();
                t.label("Tidied up the graph");
                self.message = "Put the nodes in neat columns. You can undo this.".into();
            }
            if ui
                .button("Show whole graph")
                .note("Fits every node into the view. Key: F")
                .clicked()
            {
                self.textures.view.fit_next_frame();
            }
            ui.separator();
            ui.label(
                RichText::new("Every texture tiles: its left edge meets its right, its top meets its bottom.")
                    .weak(),
            );
        });
    }

    // ---- Viewport: the graph ------------------------------------------------------------

    pub fn texture_canvas(&mut self, ui: &mut egui::Ui) {
        self.textures.update_previews(ui.ctx());
        let colours = [
            kind_colour(ui, PinKind::Grey),
            kind_colour(ui, PinKind::Colour),
            kind_colour(ui, PinKind::Normal),
            kind_colour(ui, PinKind::Same),
        ];
        let t = &mut self.textures;
        let output_id = t.doc().output_id();
        let mut swatches = t.swatches.clone();
        if let (Some(id), Some(pic)) = (output_id, t.output_swatch.clone()) {
            swatches.insert(id, pic);
        }
        let look = Look {
            swatches: &swatches,
            colours,
        };
        let entry = &mut t.library[t.current];
        let events = t.view.show(ui, &mut entry.doc.graph, &look);
        let mut actions = Vec::new();
        for e in events {
            match e {
                GraphEvent::Changed(label) => t.edit_label = Some(label),
                GraphEvent::Message(text) => self.message = text,
                GraphEvent::Action { action, at } => actions.push((action, at)),
                GraphEvent::AddHere { .. } | GraphEvent::DroppedLink { .. } => {}
            }
        }
        for (action, at) in actions {
            self.texture_node_action(ui.ctx(), action, Some(at));
        }
        let t = &mut self.textures;
        if ui.input(|i| i.key_pressed(egui::Key::F)) && !ui.ctx().egui_wants_keyboard_input() {
            t.view.fit_next_frame();
        }
    }

    // ---- Inspector -------------------------------------------------------------------------

    pub fn texture_inspector(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.textures.update_previews(ui.ctx());
        // What you need right now: the preview, and the picked node's settings.
        ui_kit::heading(ui, Kind::Play, "Preview");
        self.texture_preview(ui, frame);
        ui.add_space(6.0);
        let picked: Vec<NodeId> = self.textures.view.selected.iter().copied().collect();
        match picked.as_slice() {
            [id] if self.textures.doc().graph.node(*id).is_some() => {
                let title = self
                    .textures
                    .doc()
                    .graph
                    .node(*id)
                    .map(|n| n.kind.op.title());
                ui_kit::heading(
                    ui,
                    Kind::Parts,
                    &format!("Picked node: {}", title.unwrap_or_default()),
                );
                self.texture_node_settings(ui, *id);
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

        let sections = Sections::new("textures").first_open("texture");
        let doc = self.textures.doc();
        let title = format!("Texture: {}", doc.name);
        let r = doc.resolution;
        sections.show(
            ui,
            "texture",
            Kind::Shape,
            &title,
            format!("{r} x {r} pixels"),
            |ui| self.texture_settings(ui),
        );
        let summary = if self.textures.job.is_some() {
            "Baking..."
        } else {
            "Make a material, or export for Unity"
        };
        sections.show(ui, "use", Kind::Files, "Use it", summary, |ui| {
            self.texture_bake_section(ui)
        });
    }

    fn texture_preview(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let t = &mut self.textures;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut t.map_view, MapView::Shape, MapView::Shape.label())
                .note(MapView::Shape.help());
            if t.map_view == MapView::Shape {
                ui.separator();
                for shape in PreviewShape::ALL {
                    let help = match shape {
                        PreviewShape::Ball => "Shows the texture on a ball.",
                        PreviewShape::Box => "Shows the texture on a box.",
                        PreviewShape::Flat => {
                            "Shows the texture on a flat square, like a floor tile."
                        }
                    };
                    ui.selectable_value(&mut t.preview_view.shape, shape, shape.label())
                        .note(help);
                }
            }
        });
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, PREVIEW_HEIGHT), egui::Sense::drag());
        if t.map_view == MapView::Shape {
            let response = response.note("Drag to turn the preview.");
            if response.dragged() {
                let d = response.drag_delta() * 0.01;
                let v = &mut t.preview_view;
                v.yaw -= d.x;
                v.pitch = (v.pitch + d.y).clamp(-1.4, 1.4);
            }
            match frame.wgpu_render_state() {
                Some(rs) => {
                    let gpu = t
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
                        match t.gpu_texture {
                            Some(id) => egui_renderer.update_egui_texture_from_wgpu_texture(
                                &rs.device,
                                view,
                                tf_render::wgpu::FilterMode::Linear,
                                id,
                            ),
                            None => {
                                t.gpu_texture = Some(egui_renderer.register_native_texture(
                                    &rs.device,
                                    view,
                                    tf_render::wgpu::FilterMode::Linear,
                                ))
                            }
                        }
                    }
                    gpu.prepare(&rs.device, &rs.queue, &t.preview_material, &mut t.images);
                    gpu.render(&rs.device, &rs.queue, &t.preview_material, &t.preview_view);
                    if let Some(id) = t.gpu_texture {
                        let uv =
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        ui.painter().image(id, rect, uv, Color32::WHITE);
                    }
                    if let Some(err) = &gpu.error {
                        ui.label(RichText::new(format!("Problem: {err}")).color(PROBLEM));
                    }
                }
                None => {
                    ui.label("The preview needs a graphics card driver that supports wgpu.");
                }
            }
        } else if let Some(pic) = t.map_pictures.get(t.map_view.label()) {
            // Two by two, to show the edges meet.
            let side = rect.width().min(rect.height());
            let square = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(2.0, 2.0));
            let _ = response.note(format!(
                "{} Shown twice across and down, so you can check the edges meet.",
                t.map_view.help()
            ));
            ui.painter().image(pic.id(), square, uv, Color32::WHITE);
        }
        ui.label(RichText::new("Finished maps").weak())
            .note("Click one to see it large. These are the pictures a bake saves.");
        ui.horizontal_wrapped(|ui| {
            for v in MapView::MAPS {
                if let Some(pic) = t.map_pictures.get(v.label()) {
                    let selected = t.map_view == v;
                    let button =
                        egui::Button::image(egui::Image::new((pic.id(), egui::vec2(28.0, 28.0))))
                            .selected(selected);
                    if ui
                        .add(button)
                        .note(format!("{}: {}", v.label(), v.help()))
                        .clicked()
                    {
                        t.map_view = if selected { MapView::Shape } else { v };
                    }
                }
            }
        });
        if t.map_view != MapView::Shape {
            ui.label(RichText::new(t.map_view.label()).small());
        }
        ui.label(
            RichText::new(format!(
                "Worked out at {PREVIEW_SIZE} x {PREVIEW_SIZE} while you edit. Bakes use the texture's size."
            ))
            .small()
            .weak(),
        );
    }

    fn texture_settings(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.textures;
        ui.label("Name");
        let before = t.doc().name.clone();
        if ui.text_edit_singleline(&mut t.doc_mut().name).changed() {
            t.edit_label = Some(format!("Renamed {before}"));
        }
        ui.label("Size")
            .note("Pixels across and down when baked. Bigger is sharper up close but takes longer to bake and more memory in the game.");
        let doc = t.doc_mut();
        let mut size_changed = false;
        egui::ComboBox::from_id_salt("texture size")
            .selected_text(format!("{0} x {0}", doc.resolution))
            .show_ui(ui, |ui| {
                for r in RESOLUTIONS {
                    size_changed |= ui
                        .selectable_value(&mut doc.resolution, r, format!("{r} x {r}"))
                        .changed();
                }
            });
        if size_changed {
            let r = doc.resolution;
            t.label(format!("Size: {r} x {r}"));
        }
        let layers = t.doc().painted_layers();
        if !layers.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("Painted layers").weak()).note(
                "Painted layer nodes read these pictures. Painting on models will fill them in.",
            );
            let dir = painted_dir(&t.folder, &t.doc().name);
            for l in layers {
                ui.label(format!(
                    "{l}: {}",
                    dir.join(format!("{}.png", painted_file_stem(&l))).display()
                ));
            }
        }
    }

    fn texture_node_settings(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let full = self.settings.detail == Detail::Full;
        let t = &mut self.textures;
        let graph = t.doc().graph.clone();
        let current = t.current;
        let Some(node) = t.library[current].doc.graph.node_mut(id) else {
            return;
        };
        let title = node.kind.op.title();
        ui.label(RichText::new(node.kind.op.help()).weak());
        let mut changed = false;
        let mut pick_picture = false;
        let mut reload = false;

        // Settings most people change come first; the rest go under Advanced.
        match &mut node.kind.op {
            TexOp::Output { bump_depth } => {
                changed |= part_of_width(
                    ui,
                    "Bump depth",
                    "How deep the bumps look when Normal has no line: height 1 is this much of the texture's width.",
                    bump_depth,
                    0.1,
                );
                ui.label(RichText::new("Link maps into the inputs on the left. Normal is made from Height when nothing is linked to it.").small().weak());
            }
            TexOp::Noise {
                kind,
                scale,
                detail,
                roughness,
                seed,
            } => {
                ui.label("Kind").note("The look of the noise.");
                egui::ComboBox::from_id_salt("noise kind")
                    .selected_text(kind.label())
                    .show_ui(ui, |ui| {
                        for k in NoiseKind::ALL {
                            changed |= ui
                                .selectable_value(kind, k, k.label())
                                .note(k.help())
                                .changed();
                        }
                    });
                changed |= pair(
                    ui,
                    "Size of the pattern",
                    "How many blobs fit across and down. Whole numbers keep it tiling.",
                    scale,
                    64,
                );
                changed |= count(
                    ui,
                    "Detail",
                    "Layers of finer noise on top. More looks grainier.",
                    detail,
                    1..=8,
                );
                changed |= variation(ui, seed);
                changed |= advanced(ui, full, |ui| {
                    amount(
                        ui,
                        "Fine detail strength",
                        "How strong each finer layer is.",
                        roughness,
                        0.0..=1.0,
                    )
                });
            }
            TexOp::Bricks {
                rows,
                per_row,
                gap,
                bevel,
                offset,
                round,
                seed,
            } => {
                changed |= count(ui, "Rows", "Rows of bricks, top to bottom.", rows, 1..=32);
                changed |= count(
                    ui,
                    "Bricks in a row",
                    "Bricks side by side in each row.",
                    per_row,
                    1..=32,
                );
                changed |= part_of_width(ui, "Gap", "The space between bricks.", gap, 0.05);
                changed |= part_of_width(
                    ui,
                    "Rounded edge",
                    "How wide the sloping edge of each brick is.",
                    bevel,
                    0.05,
                );
                changed |= variation(ui, seed);
                changed |= advanced(ui, full, |ui| {
                    amount(
                        ui,
                        "Row shift",
                        "How far each row slides, as part of a brick. Half is the usual brick wall.",
                        offset,
                        0.0..=1.0,
                    ) | amount(
                        ui,
                        "Round corners",
                        "0 is square corners, 1 is fully round.",
                        round,
                        0.0..=1.0,
                    )
                });
            }
            TexOp::Tiles {
                across,
                down,
                gap,
                bevel,
                round,
                seed,
            } => {
                changed |= count(ui, "Tiles across", "Tiles side by side.", across, 1..=32);
                changed |= count(ui, "Tiles down", "Tiles top to bottom.", down, 1..=32);
                changed |= part_of_width(ui, "Gap", "The space between tiles.", gap, 0.05);
                changed |= part_of_width(
                    ui,
                    "Rounded edge",
                    "How wide the sloping edge of each tile is.",
                    bevel,
                    0.05,
                );
                changed |= variation(ui, seed);
                changed |= advanced(ui, full, |ui| {
                    amount(
                        ui,
                        "Round corners",
                        "0 is square corners, 1 is fully round.",
                        round,
                        0.0..=1.0,
                    )
                });
            }
            TexOp::Planks {
                boards,
                pieces,
                gap,
                bevel,
                grain,
                seed,
            } => {
                changed |= count(
                    ui,
                    "Boards",
                    "Boards side by side, running down the texture.",
                    boards,
                    1..=24,
                );
                changed |= count(
                    ui,
                    "Pieces per board",
                    "How many pieces each board is cut into.",
                    pieces,
                    1..=8,
                );
                changed |= part_of_width(ui, "Gap", "The space between boards.", gap, 0.05);
                changed |= amount(
                    ui,
                    "Grain",
                    "How many grain streaks run along each board.",
                    grain,
                    0.0..=40.0,
                );
                changed |= variation(ui, seed);
                changed |= advanced(ui, full, |ui| {
                    part_of_width(
                        ui,
                        "Rounded edge",
                        "How wide the sloping edge of each board is.",
                        bevel,
                        0.05,
                    )
                });
            }
            TexOp::Scales {
                across,
                down,
                size,
                seed,
            } => {
                changed |= count(ui, "Scales across", "Scales side by side.", across, 1..=32);
                changed |= count(
                    ui,
                    "Rows",
                    "Rows of scales. Kept even so the texture tiles.",
                    down,
                    2..=32,
                );
                changed |= amount(
                    ui,
                    "Overlap",
                    "0.6 just touching, 1 heavily overlapped.",
                    size,
                    0.5..=1.2,
                );
                changed |= variation(ui, seed);
            }
            TexOp::Cells {
                scale,
                jitter,
                border,
                seed,
            } => {
                changed |= pair(
                    ui,
                    "Cells",
                    "How many cells fit across and down.",
                    scale,
                    64,
                );
                changed |= amount(
                    ui,
                    "Randomness",
                    "0 is a neat grid, 1 is fully random.",
                    jitter,
                    0.0..=1.0,
                );
                changed |= amount(
                    ui,
                    "Border width",
                    "How wide the Borders lines are, in cells.",
                    border,
                    0.0..=1.0,
                );
                changed |= variation(ui, seed);
            }
            TexOp::Waves { across, down } => {
                changed |= count(
                    ui,
                    "Waves across",
                    "Stripes from left to right. 0 for none.",
                    across,
                    0..=32,
                );
                changed |= count(
                    ui,
                    "Waves down",
                    "Stripes from top to bottom. 0 for none.",
                    down,
                    0..=32,
                );
            }
            TexOp::Gradient { kind, repeats } => {
                ui.label("Direction");
                ui.horizontal(|ui| {
                    for k in GradientKind::ALL {
                        changed |= ui.selectable_value(kind, k, k.label()).changed();
                    }
                });
                changed |= count(
                    ui,
                    "Repeats",
                    "How many times it goes from dark to light.",
                    repeats,
                    1..=16,
                );
            }
            TexOp::Value { value } => {
                changed |= amount(ui, "Value", "0 is black, 1 is white.", value, 0.0..=1.0);
            }
            TexOp::SolidColour { rgb } => {
                ui.label("Colour");
                changed |= ui.color_edit_button_rgb(rgb).changed();
            }
            TexOp::Picture { path } => {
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
                match t.sources.picture(path) {
                    Some(Ok(p)) => {
                        ui.label(
                            RichText::new(format!(
                                "{} x {} pixels. Stretched to the texture's size.",
                                p.width, p.height
                            ))
                            .weak(),
                        );
                    }
                    Some(Err(e)) => {
                        ui.label(RichText::new(format!("Problem: {e}")).color(PROBLEM));
                    }
                    None => {}
                }
                ui.horizontal(|ui| {
                    pick_picture = ui
                        .button("Choose picture")
                        .note("Pick a PNG, JPG, TGA or BMP file. You can also drop a file on the window.")
                        .clicked();
                    reload = ui
                        .button("Read again")
                        .note("Reads every picture file again, after you change one in another program.")
                        .clicked();
                });
            }
            TexOp::PaintedLayer { name } => {
                ui.label("Layer name")
                    .note("Painting on models fills in the layer with this name.");
                changed |= ui.text_edit_singleline(name).changed();
                ui.label(
                    RichText::new(
                        "Until something is painted this is clear. Painting on models in 3D will fill it in; for now it reads a PNG with the layer's name from the texture's painted folder (see the texture's settings).",
                    )
                    .small()
                    .weak(),
                );
                if ui
                    .button("Read again")
                    .note("Reads the painted pictures again.")
                    .clicked()
                {
                    reload = true;
                }
            }
            TexOp::Blur { radius } => {
                changed |= part_of_width(ui, "Blur size", "How far colours spread.", radius, 0.1);
            }
            TexOp::Warp { amount: a } => {
                changed |= part_of_width(
                    ui,
                    "Warp amount",
                    "How far pixels are pushed by the Warp map.",
                    a,
                    0.2,
                );
            }
            TexOp::Levels {
                in_low,
                in_high,
                gamma,
                out_low,
                out_high,
            } => {
                changed |= amount(
                    ui,
                    "Black point",
                    "Input this dark or darker becomes black.",
                    in_low,
                    0.0..=1.0,
                );
                changed |= amount(
                    ui,
                    "White point",
                    "Input this light or lighter becomes white.",
                    in_high,
                    0.0..=1.0,
                );
                changed |= amount(
                    ui,
                    "Middle tones",
                    "Above 1 lightens the middle greys, below 1 darkens them.",
                    gamma,
                    0.1..=4.0,
                );
                changed |= advanced(ui, full, |ui| {
                    amount(
                        ui,
                        "Darkest result",
                        "The output's darkest value.",
                        out_low,
                        0.0..=1.0,
                    ) | amount(
                        ui,
                        "Lightest result",
                        "The output's lightest value.",
                        out_high,
                        0.0..=1.0,
                    )
                });
            }
            TexOp::Curves { points } => {
                changed |= curve_editor(ui, points);
                if ui
                    .button("Straight line")
                    .note("Puts the curve back to a straight line, which changes nothing.")
                    .clicked()
                {
                    *points = vec![[0.0, 0.0], [1.0, 1.0]];
                    changed = true;
                }
            }
            TexOp::Edges { width, strength } => {
                changed |= part_of_width(
                    ui,
                    "Line width",
                    "How thick the edge lines are.",
                    width,
                    0.02,
                );
                changed |= amount(
                    ui,
                    "Strength",
                    "How bright the lines are.",
                    strength,
                    0.0..=8.0,
                );
            }
            TexOp::NormalFromHeight { depth } => {
                changed |= part_of_width(
                    ui,
                    "Bump depth",
                    "How deep the bumps look: height 1 is this much of the texture's width.",
                    depth,
                    0.1,
                );
            }
            TexOp::AoFromHeight {
                radius,
                depth,
                strength,
            } => {
                changed |= part_of_width(
                    ui,
                    "Reach",
                    "How far around each point to look for higher ground.",
                    radius,
                    0.1,
                );
                changed |= amount(
                    ui,
                    "Strength",
                    "How dark the creases get.",
                    strength,
                    0.0..=2.0,
                );
                changed |= advanced(ui, full, |ui| {
                    part_of_width(
                        ui,
                        "Height depth",
                        "Height 1 is this much of the texture's width.",
                        depth,
                        0.2,
                    )
                });
            }
            TexOp::MakeSeamless { width } => {
                changed |= part_of_width(
                    ui,
                    "Blend width",
                    "How wide the band blended across each edge is.",
                    width,
                    0.5,
                );
            }
            TexOp::RepeatShift { repeats, offset } => {
                changed |= pair(
                    ui,
                    "Repeats",
                    "How many copies fit across and down.",
                    repeats,
                    32,
                );
                ui.label("Shift")
                    .note("Slides the picture, as part of its width and height.");
                ui.horizontal(|ui| {
                    for (v, word) in offset.iter_mut().zip(["across", "down"]) {
                        changed |= ui
                            .add(
                                egui::DragValue::new(v)
                                    .range(0.0..=1.0)
                                    .speed(0.005)
                                    .suffix(format!(" {word}")),
                            )
                            .changed();
                    }
                });
            }
            TexOp::Blend { mode, opacity } => {
                ui.label("Mode").note("How Top is put over Bottom.");
                egui::ComboBox::from_id_salt("blend mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for m in BlendMode::ALL {
                            changed |= ui
                                .selectable_value(mode, m, m.label())
                                .note(m.help())
                                .changed();
                        }
                    });
                changed |= amount(
                    ui,
                    "Strength",
                    "How much of Top shows. 0 shows only Bottom.",
                    opacity,
                    0.0..=1.0,
                );
            }
            TexOp::GradientMap { stops } => {
                changed |= gradient_editor(ui, stops);
            }
            TexOp::AdjustColour {
                hue,
                saturation,
                lightness,
            } => {
                changed |= amount(
                    ui,
                    "Hue",
                    "Turns colours around the colour wheel, in degrees.",
                    hue,
                    -180.0..=180.0,
                );
                changed |= amount(
                    ui,
                    "Colour strength",
                    "1 keeps colours as they are, 0 is grey, 2 is twice as strong.",
                    saturation,
                    0.0..=2.0,
                );
                changed |= amount(
                    ui,
                    "Lightness",
                    "Below 0 darker, above 0 lighter.",
                    lightness,
                    -1.0..=1.0,
                );
            }
            TexOp::Invert | TexOp::ToGrey => {}
        }

        // Values used when an input has no line linked to it.
        let infos = node.kind.op.inputs();
        let mut header = false;
        for (i, info) in infos.iter().enumerate() {
            if graph.source(InPin { node: id, pin: i }).is_some() {
                continue;
            }
            if !header {
                ui.add_space(4.0);
                ui.label(RichText::new("Inputs with no line").weak())
                    .note("These values are used until something is linked to the input.");
                header = true;
            }
            let mut v = node.kind.input_value(i);
            let edited = match info.kind {
                PinKind::Normal => {
                    ui.label(format!("{}: flat (no bumps)", info.name))
                        .note(info.help);
                    false
                }
                PinKind::Colour => {
                    ui.horizontal(|ui| {
                        ui.label(info.name).note(info.help);
                        ui.color_edit_button_rgb(&mut v).changed()
                    })
                    .inner
                }
                PinKind::Grey | PinKind::Same => {
                    ui.label(info.name).note(info.help);
                    let r = ui.add(egui::Slider::new(&mut v[0], 0.0..=1.0)).changed();
                    v = [v[0]; 3];
                    r
                }
            };
            if edited {
                if node.kind.inputs.len() < infos.len() {
                    node.kind.inputs.resize(infos.len(), [0.0; 3]);
                }
                node.kind.inputs[i] = v;
                changed = true;
            }
        }

        let removable = node.kind.removable();
        if removable {
            ui.add_space(6.0);
            if ui
                .button("Remove node")
                .note("Takes this node out of the graph. Key: Delete. You can undo this.")
                .clicked()
            {
                t.doc_mut().graph.remove(id);
                t.view.selected.remove(&id);
                t.label(format!("Removed {title}"));
                return;
            }
        }
        if changed {
            t.label(format!("Changed {title}"));
        }
        if reload {
            t.sources.reload();
            self.message = "Read every picture file again.".into();
        }
        if pick_picture
            && let Some(file) = crate::file_dialog::FileDialog::new()
                .add_filter("Picture", &["png", "jpg", "jpeg", "tga", "bmp"])
                .pick_file()
        {
            self.set_texture_picture(id, &file);
        }
    }

    /// Point a Picture node at a picture file.
    pub fn set_texture_picture(&mut self, id: NodeId, file: &Path) {
        let t = &mut self.textures;
        if let Some(node) = t.doc_mut().graph.node_mut(id)
            && let TexOp::Picture { path } = &mut node.kind.op
        {
            *path = file.to_string_lossy().into_owned();
            let name = file
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            t.label(format!("Chose picture {name}"));
            self.message = format!("The Picture node now reads {name}.");
        }
    }

    /// Pictures dropped on the window go to the picked Picture node, or into
    /// a new Picture node linked nowhere.
    pub fn texture_dropped_files(&mut self, ctx: &egui::Context) {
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
            let picked = self.textures.view.selected.iter().copied().find(|id| {
                self.textures
                    .doc()
                    .graph
                    .node(*id)
                    .is_some_and(|n| matches!(n.kind.op, TexOp::Picture { .. }))
            });
            let id = match picked {
                Some(id) => id,
                None => {
                    self.textures.add_node(TexOp::Picture {
                        path: String::new(),
                    });
                    *self
                        .textures
                        .view
                        .selected
                        .iter()
                        .next()
                        .expect("just added")
                }
            };
            self.set_texture_picture(id, &file);
        }
    }

    fn texture_bake_section(&mut self, ui: &mut egui::Ui) {
        let busy = self.textures.job.is_some();
        let r = self.textures.doc().resolution;
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Baking at {r} x {r}..."));
            });
        }
        let help_material = format!(
            "Bakes the maps at {r} x {r} into textures/{}/ and makes a material that uses them, then shows it on the Materials page. Doing it again updates the pictures.",
            tf_texture::texture::file_stem(&self.textures.doc().name)
        );
        if ui
            .add_enabled(!busy, egui::Button::new("Make a material from this"))
            .disabled_note("The texture is being made now. Wait until it is done.")
            .note(help_material)
            .clicked()
        {
            let root = self.textures.folder.clone();
            self.textures.start_job(JobKind::Material, root);
        }
        if ui
            .add_enabled(!busy, egui::Button::new("Export for Unity")).disabled_note("The texture is being made now. Wait until it is done.")
            .note(
                "Bakes the maps as PNG files for Unity URP's Lit material into exports/unity_textures. The README in that folder says how to set them up.",
            )
            .clicked()
        {
            let root = std::env::current_dir()
                .unwrap_or_default()
                .join("exports")
                .join("unity_textures");
            self.textures.start_job(JobKind::Export, root);
        }
        ui.label(
            RichText::new("Needs Unity's Universal Render Pipeline (URP) and Linear colour space.")
                .small()
                .weak(),
        );
    }

    /// Finish a bake that ended in the background.
    fn finish_texture_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.textures.job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("the bake stopped unexpectedly".into()),
        };
        let job = self.textures.job.take().expect("checked above");
        let name = job.name;
        let (folder, files) = match result {
            Ok(x) => x,
            Err(e) => {
                self.message = format!("Could not bake {name}: {e}");
                return;
            }
        };
        match job.kind {
            JobKind::Export => {
                self.message = format!(
                    "Saved {} maps of {name} for Unity to {}.",
                    files.len(),
                    folder.display()
                );
            }
            JobKind::Material => self.use_baked_maps(&name, &folder, &files),
            JobKind::Ground { layer } => {
                self.ground_layer_from_texture(&name, &folder, &files, layer)
            }
        }
    }

    /// After "Make a material from this": reuse the material that already
    /// reads this folder, or make one.
    fn use_baked_maps(&mut self, name: &str, folder: &Path, files: &[WrittenMap]) {
        let m = &mut self.materials;
        m.images.reload();
        let existing = material_reading(&m.library, folder);
        let shown = match existing {
            Some(i) => {
                m.current = i;
                self.message = format!(
                    "Baked {name} again. Material {} shows the new pictures.",
                    m.library[i].material.name
                );
                i
            }
            None => {
                let material_name = m.unused_name(name);
                let material = material_from_files(&material_name, files);
                let file = m.unused_file(&material_name);
                m.library.push(MaterialEntry { file, material });
                m.current = m.library.len() - 1;
                m.label(format!("Made material {material_name} from a texture"));
                self.message = format!(
                    "Made material {material_name} from the texture's pictures in {}.",
                    folder.display()
                );
                m.current
            }
        };
        let _ = shown;
        self.materials.view = GraphView::default();
        self.materials.view.fit_next_frame();
        self.textures.open = false;
    }

    /// Record finished edits in History and save the changed files. Runs at
    /// the end of every frame; waits while a mouse button is held or a text
    /// box is being typed in, so one drag is one History line.
    pub fn commit_texture_edits(&mut self, ctx: &egui::Context) {
        self.finish_texture_job(ctx);
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_texture_edits();
        }
    }

    /// Record texture edits not yet in History, right now.
    pub fn flush_texture_edits(&mut self) {
        let t = &mut self.textures;
        if t.library == t.committed {
            return;
        }
        let label = t
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed texture".into());
        let name = t.doc().name.clone();
        let before = std::mem::replace(&mut t.committed, t.library.clone());
        let problems = t.sync_files(&before);
        // A rename changes where painted layers are read from.
        let dir = painted_dir(&t.folder, &name);
        t.sources.set_painted_dir(dir);
        self.history
            .push(format!("{label} ({name})"), Snapshot::textures(before));
        for p in problems {
            self.notices.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_material::types::Types;

    #[test]
    fn material_from_maps_links_every_map() {
        let dir = std::env::temp_dir().join(format!("tf_textures_ui_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let doc = tf_texture::presets::build(Preset::Bricks, "Bricks");
        let mut maps = tf_texture::bake(&doc.graph, 16, &tf_texture::NoSources);
        maps.emissive = Map::colour(16, [1.0, 0.5, 0.0]);
        let files = tf_texture::export::write_maps(&maps, &dir, "Bricks").unwrap();
        let m = material_from_files("Bricks", &files);
        let out = m.output_id().unwrap();
        // Base colour, Metallic, Roughness, Normal and Emissive are all linked.
        for pin in 0..5 {
            assert!(
                m.graph.source(InPin { node: out, pin }).is_some(),
                "output input {pin} is linked"
            );
        }
        let types = Types::resolve(&m.graph);
        let metallic = m.graph.source(InPin { node: out, pin: 1 }).unwrap();
        assert_eq!(types.output(metallic), tf_material::ValueType::Float);
        // The preview shader for it builds.
        let (src, _) = tf_material::wgsl::preview_shader(&m).unwrap();
        tf_material::wgsl::validate(&src).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_material_builds() {
        let m = preview_material();
        let (src, _) = tf_material::wgsl::preview_shader(&m).unwrap();
        tf_material::wgsl::validate(&src).unwrap();
    }

    #[test]
    fn painted_layers_read_from_the_texture_folder() {
        let dir = std::env::temp_dir().join(format!("tf_painted_{}", std::process::id()));
        let painted = painted_dir(&dir, "Old wall");
        assert_eq!(painted, dir.join("Old_wall").join("painted"));
        std::fs::create_dir_all(&painted).unwrap();
        let maps = tf_texture::bake(
            &tf_texture::presets::build(Preset::Sand, "Sand").graph,
            4,
            &tf_texture::NoSources,
        );
        let written = tf_texture::export::write_maps(&maps, &dir, "Sand").unwrap();
        std::fs::copy(&written[0].path, painted.join("Moss.png")).unwrap();
        let files = PictureFiles::new(painted);
        assert!(files.painted("Moss").is_some());
        assert!(files.painted("Rust").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
