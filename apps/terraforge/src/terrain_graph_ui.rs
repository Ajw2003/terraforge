//! The Terrain graph tool in Terrain mode: build the ground from linked
//! steps, with a picture of every step. The canvas is the shared one
//! (graph_view.rs) and the steps are worked out by `tf_terrain_graph`.
//! Build preview works out the whole terrain on a background thread and
//! shows it as an ordinary terrain preview: blue tint, Enter applies, Esc
//! cancels, one undo step. Design: docs/design/2026-12-19-terrain-graph-design.md.
//! Guide: docs/TERRAIN-GRAPH.md.

use crate::app::{EditorApp, Tool};
use crate::graph_view::{Copied, GraphEvent, GraphLook, GraphView, NodeAction, PinLook};
use crate::help::Note;
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::terrain_tools::Preview;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, mpsc};
use tf_graph::{Graph, NodeId};
use tf_terrain::Heightmap;
use tf_terrain_graph::{
    BlendMode, BuildError, Built, Evaluator, Frame, Group, NoiseKind, PICTURE_SIZES, PinKind,
    Progress, ShapeKind, TerrainGraphDoc, TerrainOp, catalogue,
};

/// Height pins: the accent blue. Mask pins: pink. "Same" pins: second text grey.
const HEIGHT_COLOUR: Color32 = Color32::from_rgb(0x6F, 0xA8, 0xDC);
const MASK_COLOUR: Color32 = Color32::from_rgb(0xD9, 0xA6, 0xD9);
const SAME_COLOUR: Color32 = Color32::from_rgb(0xA9, 0xB0, 0xB8);

/// A build running on its own thread.
struct BuildJob {
    progress: Arc<Progress>,
    rx: mpsc::Receiver<Result<Built, BuildError>>,
    /// The terrain's size when the build started; a build for another size is dropped.
    size: (usize, usize),
}

pub struct TerrainGraphState {
    /// The scene's graph. Saved, and undoable.
    pub doc: TerrainGraphDoc,
    /// What History last recorded, to tell when something changed.
    pub committed: TerrainGraphDoc,
    pub edit_label: Option<String>,
    pub view: GraphView,
    pub copied: Option<Copied<TerrainOp, ()>>,
    /// While the tool is picked: the graph (true) or the 3D view.
    pub show_graph: bool,
    eval: Evaluator,
    /// What the pictures were last made from.
    evaluated: Option<(Graph<TerrainOp>, Frame, u64)>,
    pictures: HashMap<NodeId, egui::TextureHandle>,
    /// Lowest and highest value of each step's picture.
    ranges: HashMap<NodeId, (f32, f32)>,
    job: Option<BuildJob>,
}

impl Default for TerrainGraphState {
    fn default() -> Self {
        let doc = TerrainGraphDoc::starter();
        Self {
            committed: doc.clone(),
            doc,
            edit_label: None,
            view: GraphView::default(),
            copied: None,
            show_graph: true,
            eval: Evaluator::new(),
            evaluated: None,
            pictures: HashMap::new(),
            ranges: HashMap::new(),
            job: None,
        }
    }
}

impl TerrainGraphState {
    pub fn label(&mut self, label: impl Into<String>) {
        self.edit_label = Some(label.into());
    }

    /// After undo or redo: keep picks that still exist.
    pub fn after_undo(&mut self) {
        self.committed = self.doc.clone();
        let graph = &self.doc.graph;
        self.view.selected.retain(|id| graph.node(*id).is_some());
    }

    /// After opening a scene: mend the graph and start the view afresh.
    pub fn after_load(&mut self) {
        self.doc.repair();
        self.committed = self.doc.clone();
        self.view = GraphView::default();
        self.view.fit_next_frame();
    }

    /// Add a step in the middle of the view, below any step already there.
    fn add_node(&mut self, op: TerrainOp) {
        let title = op.title();
        let c = self.view.centre();
        let size = crate::graph_view::node_size(&op);
        let mut pos = [c[0] - size[0] * 0.5, c[1] - size[1] * 0.5];
        let graph = &mut self.doc.graph;
        let overlaps = |pos: [f32; 2]| {
            graph.nodes().iter().any(|n| {
                let s = crate::graph_view::node_size(&n.kind);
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
        let id = graph.add(op, pos);
        self.view.show_area(pos, size);
        self.view.selected = [id].into();
        self.label(format!("Added {title}"));
    }

    /// Work out the pictures again if the graph or the ground under it changed.
    fn update_pictures(&mut self, ctx: &egui::Context, terrain: &Heightmap) {
        let frame = Frame::of_terrain(terrain).shrunk_to(self.doc.picture_size as usize);
        let reads_terrain = self
            .doc
            .graph
            .nodes()
            .iter()
            .any(|n| matches!(n.kind, TerrainOp::CurrentTerrain));
        let version = if reads_terrain {
            ground_version(terrain, frame)
        } else {
            0
        };
        let key = (self.doc.graph.clone(), frame, version);
        if self.evaluated.as_ref() == Some(&key) {
            return;
        }
        let redone = self.eval.run(&key.0, frame, terrain, version);
        let graph = &key.0;
        self.pictures.retain(|id, _| graph.node(*id).is_some());
        self.ranges.retain(|id, _| graph.node(*id).is_some());
        for n in graph.nodes() {
            if !redone.contains(&n.id) && self.pictures.contains_key(&n.id) {
                continue;
            }
            let Some(field) = self.eval.field(n.id) else {
                continue;
            };
            // Ground shows what goes in: heights.
            let kind = match n.kind {
                TerrainOp::Ground => PinKind::Height,
                _ => n.kind.output_kind(),
            };
            let pic = tf_terrain_graph::picture(field, kind);
            let image =
                egui::ColorImage::from_rgba_unmultiplied([pic.width, pic.height], &pic.rgba);
            match self.pictures.get_mut(&n.id) {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    let t = ctx.load_texture(
                        format!("terrain graph step {:?}", n.id),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.pictures.insert(n.id, t);
                }
            }
            self.ranges.insert(n.id, field.range());
        }
        self.evaluated = Some(key);
    }
}

/// Changes whenever the ground changes where the pictures read it.
fn ground_version(terrain: &Heightmap, frame: Frame) -> u64 {
    let mut h = DefaultHasher::new();
    (terrain.width(), terrain.depth()).hash(&mut h);
    for z in 0..frame.depth {
        for x in 0..frame.width {
            let [wx, wz] = frame.world(x, z);
            terrain.sample(wx, wz).to_bits().hash(&mut h);
        }
    }
    h.finish()
}

fn kind_colour(k: PinKind) -> Color32 {
    match k {
        PinKind::Height => HEIGHT_COLOUR,
        PinKind::Mask => MASK_COLOUR,
        PinKind::Same => SAME_COLOUR,
    }
}

struct Look<'a> {
    pictures: &'a HashMap<NodeId, egui::TextureHandle>,
}

impl GraphLook<TerrainOp> for Look<'_> {
    fn title(&self, _id: NodeId, kind: &TerrainOp) -> String {
        kind.title()
    }

    fn help(&self, _id: NodeId, kind: &TerrainOp) -> String {
        kind.help()
    }

    fn input(&self, _id: NodeId, kind: &TerrainOp, pin: usize) -> PinLook {
        let p = kind.inputs()[pin];
        PinLook {
            name: p.name.into(),
            help: p.help.into(),
            kind_word: p.kind.word().into(),
            colour: kind_colour(p.kind),
        }
    }

    fn output(&self, _id: NodeId, kind: &TerrainOp, pin: usize) -> PinLook {
        let p = kind.outputs()[pin];
        PinLook {
            name: p.name.into(),
            help: p.help.into(),
            kind_word: p.kind.word().into(),
            colour: kind_colour(p.kind),
        }
    }

    fn preview(&self, id: NodeId) -> Option<egui::TextureId> {
        self.pictures.get(&id).map(|t| t.id())
    }

    fn badge(&self, _id: NodeId, kind: &TerrainOp) -> Option<String> {
        match kind {
            TerrainOp::Ground => Some("Builds the terrain".into()),
            k if k.rough_preview() => Some("Rough preview".into()),
            _ => None,
        }
    }
}

/// A number with a unit. True when it changed.
fn number(
    ui: &mut egui::Ui,
    name: &str,
    help: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
) -> bool {
    ui.label(name).note(help);
    ui.add(
        egui::Slider::new(v, range)
            .suffix(unit)
            .clamping(egui::SliderClamping::Never),
    )
    .note(help)
    .changed()
}

fn whole(
    ui: &mut egui::Ui,
    name: &str,
    help: &str,
    v: &mut u32,
    range: std::ops::RangeInclusive<u32>,
) -> bool {
    ui.label(name).note(help);
    ui.add(egui::Slider::new(v, range)).note(help).changed()
}

fn seed(ui: &mut egui::Ui, v: &mut u32) -> bool {
    let help = "Pattern number. The same number always gives the same ground; another gives a different one.";
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Pattern").note(help);
        changed |= ui.add(egui::DragValue::new(v)).note(help).changed();
        if ui
            .small_button("New")
            .note("Picks another pattern number.")
            .clicked()
        {
            *v = v.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 100_000;
            changed = true;
        }
    });
    changed
}

/// Settings of one step. True when something changed.
fn step_settings(ui: &mut egui::Ui, op: &mut TerrainOp) -> bool {
    let mut changed = false;
    match op {
        TerrainOp::Ground => {
            ui.label(
                RichText::new(
                    "Build preview replaces the terrain's heights with what goes in here. Paint, plants and water stay.",
                )
                .weak(),
            );
        }
        TerrainOp::Noise {
            kind,
            width,
            height,
            detail,
            roughness,
            seed: s,
        } => {
            ui.label("Kind")
                .note("What sort of ground the noise makes.");
            egui::ComboBox::from_id_salt("terrain graph noise kind")
                .selected_text(kind.label())
                .show_ui(ui, |ui| {
                    for k in NoiseKind::ALL {
                        changed |= ui
                            .selectable_value(kind, k, k.label())
                            .note(k.help())
                            .changed();
                    }
                });
            changed |= number(
                ui,
                "Feature width",
                "How wide the biggest hills or ridges are.",
                width,
                10.0..=4000.0,
                " m",
            );
            changed |= number(
                ui,
                "Height",
                "How tall the highest points are.",
                height,
                0.0..=1000.0,
                " m",
            );
            changed |= whole(
                ui,
                "Detail",
                "Layers of smaller and smaller bumps on top of the big shapes.",
                detail,
                1..=10,
            );
            changed |= number(
                ui,
                "Roughness",
                "How much the smaller bumps count. 0 is smooth, 1 is rough.",
                roughness,
                0.0..=1.0,
                "",
            );
            changed |= seed(ui, s);
        }
        TerrainOp::Shape {
            kind,
            centre,
            radius,
            height,
            softness,
            angle,
        } => {
            ui.label("Kind").note("Which landform this makes.");
            egui::ComboBox::from_id_salt("terrain graph shape kind")
                .selected_text(kind.label())
                .show_ui(ui, |ui| {
                    for k in ShapeKind::ALL {
                        changed |= ui
                            .selectable_value(kind, k, k.label())
                            .note(k.help())
                            .changed();
                    }
                });
            ui.label(RichText::new(kind.help()).weak());
            if *kind != ShapeKind::Island {
                let help =
                    "Where the middle of the shape is, in metres from the middle of the terrain.";
                ui.label("Centre").note(help);
                ui.horizontal(|ui| {
                    for (axis, v) in ["X", "Z"].iter().zip(centre.iter_mut()) {
                        ui.label(*axis);
                        changed |= ui
                            .add(egui::DragValue::new(v).suffix(" m").speed(1.0))
                            .note(help)
                            .changed();
                    }
                });
            }
            let radius_help = match kind {
                ShapeKind::Island => "How far in from the edges the ground rises out of the sea.",
                ShapeKind::Slope => "How far either side of the centre the tilt spreads.",
                _ => "How far the shape reaches from its centre.",
            };
            changed |= number(ui, "Radius", radius_help, radius, 1.0..=4000.0, " m");
            changed |= number(
                ui,
                "Height",
                "How tall the shape is.",
                height,
                -500.0..=1000.0,
                " m",
            );
            changed |= number(
                ui,
                "Softness",
                "0 makes straight sides, 1 makes soft rounded ones.",
                softness,
                0.0..=1.0,
                "",
            );
            if *kind == ShapeKind::Slope {
                changed |= number(
                    ui,
                    "Direction",
                    "Which way the ground rises: 0 degrees is towards +X, 90 towards +Z.",
                    angle,
                    0.0..=360.0,
                    " degrees",
                );
            }
        }
        TerrainOp::CurrentTerrain => {
            ui.label(
                RichText::new("The ground as it is now. Sculpt, and this step's picture follows.")
                    .weak(),
            );
        }
        TerrainOp::HeightRange { from, to, curve } => {
            let help = "Heights between these two go to the new lowest and highest.";
            ui.label("From").note(help);
            ui.horizontal(|ui| {
                for v in from.iter_mut() {
                    changed |= ui
                        .add(egui::DragValue::new(v).suffix(" m"))
                        .note(help)
                        .changed();
                }
            });
            let help = "The new lowest and highest heights.";
            ui.label("To").note(help);
            ui.horizontal(|ui| {
                for v in to.iter_mut() {
                    changed |= ui
                        .add(egui::DragValue::new(v).suffix(" m"))
                        .note(help)
                        .changed();
                }
            });
            changed |= number(
                ui,
                "Curve",
                "1 keeps the spacing. Above 1 flattens low ground and sharpens peaks; below 1 does the opposite.",
                curve,
                0.2..=5.0,
                "",
            );
        }
        TerrainOp::Terrace { step, sharpness } => {
            changed |= number(
                ui,
                "Step height",
                "How far apart the flat steps are.",
                step,
                0.5..=200.0,
                " m",
            );
            changed |= number(
                ui,
                "Sharpness",
                "1 makes flat steps with cliffs between; 0 leaves the ground as it was.",
                sharpness,
                0.0..=1.0,
                "",
            );
        }
        TerrainOp::Blur { radius } => {
            changed |= number(
                ui,
                "Radius",
                "How far the softening reaches.",
                radius,
                0.0..=200.0,
                " m",
            );
        }
        TerrainOp::Erosion(e) => {
            ui.label(
                RichText::new(
                    "The picture is a rough guide: rain on a small picture cuts softer channels than on the full terrain. Build preview shows the real result.",
                )
                .weak(),
            );
            changed |= number(
                ui,
                "Rain",
                "How much rain falls. 1 is normal.",
                &mut e.rain,
                0.0..=20.0,
                "",
            );
            changed |= number(
                ui,
                "Channel width",
                "Width of the channels the water cuts. Wider is softer.",
                &mut e.channel_width,
                0.5..=20.0,
                " m",
            );
            changed |= number(
                ui,
                "Crumble angle",
                "Slopes steeper than this crumble.",
                &mut e.crumble_angle,
                5.0..=85.0,
                " degrees",
            );
            changed |= number(
                ui,
                "Soften",
                "Smoothing afterwards. 0 keeps every detail.",
                &mut e.soften,
                0.0..=1.0,
                "",
            );
            changed |= seed(ui, &mut e.seed);
            egui::CollapsingHeader::new("More erosion settings")
                .id_salt("terrain graph erosion more")
                .show(ui, |ui| {
                    changed |= number(ui, "Digging", "How fast water picks soil up.", &mut e.digging, 0.0..=1.0, "");
                    changed |= number(
                        ui,
                        "Settling",
                        "How fast soil settles when water slows down.",
                        &mut e.settling,
                        0.0..=1.0,
                        "",
                    );
                    changed |= number(ui, "Carry", "How much soil water can carry.", &mut e.carry, 0.1..=32.0, "");
                    changed |= number(
                        ui,
                        "Straightness",
                        "How much water keeps its direction. Higher makes straighter channels.",
                        &mut e.straightness,
                        0.0..=0.95,
                        "",
                    );
                    changed |= number(
                        ui,
                        "Drying",
                        "Water lost per step. Higher makes shorter channels.",
                        &mut e.drying,
                        0.0..=0.5,
                        "",
                    );
                    let mut steps = e.drop_steps as u32;
                    if whole(ui, "Drop steps", "How far each drop may run.", &mut steps, 1..=500) {
                        e.drop_steps = steps as usize;
                        changed = true;
                    }
                    changed |= ui
                        .checkbox(&mut e.remove_spikes, "Remove spikes")
                        .note("Pulls single raised or sunken points back in line with their neighbours.")
                        .changed();
                });
        }
        TerrainOp::Blend { mode, strength } => {
            ui.label("How").note("How Top goes onto Bottom.");
            egui::ComboBox::from_id_salt("terrain graph blend mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for m in BlendMode::ALL {
                        changed |= ui
                            .selectable_value(mode, m, m.label())
                            .note(m.help())
                            .changed();
                    }
                });
            ui.label(RichText::new(mode.help()).weak());
            changed |= number(
                ui,
                "Strength",
                "How much Top counts. Where a mask is linked, it is multiplied by the mask.",
                strength,
                0.0..=1.0,
                "",
            );
        }
        TerrainOp::HeightMask { from, to, soft } => {
            changed |= number(
                ui,
                "From",
                "The lowest height that counts.",
                from,
                -500.0..=2000.0,
                " m",
            );
            changed |= number(
                ui,
                "To",
                "The highest height that counts.",
                to,
                -500.0..=2000.0,
                " m",
            );
            changed |= number(
                ui,
                "Soft edge",
                "How far past From and To the mask fades out.",
                soft,
                0.0..=200.0,
                " m",
            );
        }
        TerrainOp::SlopeMask { from, to, soft } => {
            changed |= number(
                ui,
                "From",
                "The gentlest slope that counts.",
                from,
                0.0..=90.0,
                " degrees",
            );
            changed |= number(
                ui,
                "To",
                "The steepest slope that counts.",
                to,
                0.0..=90.0,
                " degrees",
            );
            changed |= number(
                ui,
                "Soft edge",
                "How far past From and To the mask fades out.",
                soft,
                0.0..=45.0,
                " degrees",
            );
        }
    }
    changed
}

fn metres(v: f32) -> String {
    format!("{v:.0} m")
}

impl EditorApp {
    /// True when the Viewport region shows the Terrain graph canvas.
    pub fn terrain_graph_shown(&self) -> bool {
        self.mode == Mode::Terrain
            && self.tool == Tool::TerrainGraph
            && self.terrain_graph.show_graph
    }

    /// The canvas, in the Viewport region.
    pub fn terrain_graph_canvas(&mut self, ui: &mut egui::Ui) {
        self.terrain_graph.update_pictures(ui.ctx(), &self.terrain);
        let g = &mut self.terrain_graph;
        let look = Look {
            pictures: &g.pictures,
        };
        let events = g.view.show(ui, &mut g.doc.graph, &look);
        let mut actions = Vec::new();
        for e in events {
            match e {
                GraphEvent::Changed(label) => g.edit_label = Some(label),
                GraphEvent::Message(text) => self.message = text,
                GraphEvent::Action { action, at } => actions.push((action, at)),
                GraphEvent::AddHere { .. } | GraphEvent::DroppedLink { .. } => {}
            }
        }
        for (action, at) in actions {
            self.terrain_graph_node_action(ui.ctx(), action, Some(at));
        }
    }

    fn terrain_graph_node_action(
        &mut self,
        ctx: &egui::Context,
        action: NodeAction,
        at: Option<[f32; 2]>,
    ) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let g = &mut self.terrain_graph;
        let at = at.unwrap_or_else(|| g.view.paste_spot(pointer));
        let title = |k: &TerrainOp| k.title();
        if let Some(done) = g
            .view
            .act(&mut g.doc.graph, &mut g.copied, action, at, &title)
        {
            if let Some(label) = done.label {
                g.edit_label = Some(label);
            }
            if let Some(text) = done.clipboard_text {
                ctx.copy_text(text);
            }
            if !done.message.is_empty() {
                self.message = done.message;
            }
        }
    }

    /// Copy, cut, paste, duplicate and delete steps while the canvas shows.
    pub fn terrain_graph_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        for action in ctx.input_mut(NodeAction::from_keys) {
            self.terrain_graph_node_action(ctx, action, None);
        }
    }

    /// The tool options strip: Graph or 3D view, Add a step, Build preview.
    pub fn terrain_graph_tool_options(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.terrain_graph;
        if ui
            .selectable_label(g.show_graph, "Graph")
            .note("Shows the graph's steps and links where the 3D view is.")
            .clicked()
        {
            g.show_graph = true;
        }
        if ui
            .selectable_label(!g.show_graph, "3D view")
            .note("Shows the terrain, and the blue preview after Build preview.")
            .clicked()
        {
            g.show_graph = false;
        }
        ui.separator();
        ui.menu_button("Add a step", |ui| {
            for group in Group::ALL {
                ui.label(RichText::new(group.label()).weak());
                for (_, op) in catalogue().into_iter().filter(|(g, _)| *g == group) {
                    if ui.button(op.title()).note(op.help()).clicked() {
                        self.terrain_graph.show_graph = true;
                        self.terrain_graph.add_node(op);
                        ui.close();
                    }
                }
            }
        })
        .response
        .note("Adds a step to the graph. Link it with a drag from dot to dot.");
        ui.separator();
        self.terrain_graph_build_button(ui);
    }

    /// Build preview, or the progress bar and Cancel while building.
    fn terrain_graph_build_button(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.terrain_graph.job {
            let f = job.progress.fraction();
            ui.add(
                egui::ProgressBar::new(f)
                    .desired_width(140.0)
                    .text(format!("Building {:.0}%", f * 100.0)),
            )
            .note("Building the whole terrain from the graph. You can keep working.");
            if ui
                .button("Cancel")
                .note("Stops building. Nothing changes.")
                .clicked()
            {
                job.progress.cancel();
            }
            return;
        }
        let (w, d) = (self.terrain.width(), self.terrain.depth());
        if ui
            .button("Build preview")
            .note(format!(
                "Works out the whole terrain ({w} x {d} points) from the graph and shows it as a blue preview. Enter applies it, Esc drops it. You can undo it."
            ))
            .clicked()
        {
            self.start_terrain_graph_build();
        }
    }

    /// Start working out Ground at the terrain's size, on its own thread.
    pub fn start_terrain_graph_build(&mut self) {
        if self.terrain_graph.job.is_some() {
            return;
        }
        let graph = self.terrain_graph.doc.graph.clone();
        let terrain = self.terrain.clone();
        let progress = Arc::new(Progress::new());
        let (tx, rx) = mpsc::channel();
        let p = progress.clone();
        let size = (terrain.width(), terrain.depth());
        std::thread::spawn(move || {
            let _ = tx.send(tf_terrain_graph::build(&graph, &terrain, &p));
        });
        self.terrain_graph.job = Some(BuildJob { progress, rx, size });
        self.message = "Building the terrain from the graph. You can keep working.".into();
    }

    /// Pick up a finished build and show it as a preview.
    fn poll_terrain_graph_build(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.terrain_graph.job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err(BuildError::Cancelled),
        };
        let size = job.size;
        self.terrain_graph.job = None;
        let built = match result {
            Ok(b) => b,
            Err(e) => {
                self.message = e.message().into();
                return;
            }
        };
        if size != (self.terrain.width(), self.terrain.depth()) {
            self.message =
                "The terrain changed size while building, so the result was dropped. Build again."
                    .into();
            return;
        }
        let old = self.terrain.heights();
        let changed = built
            .heights
            .heights()
            .iter()
            .zip(old)
            .filter(|(a, b)| (*a - *b).abs() > 0.005)
            .count();
        let share = changed as f32 * 100.0 / old.len().max(1) as f32;
        let (lo, hi) = built.heights.range();
        let summary = format!(
            "Changes {share:.0}% of the ground, from {} to {}. Paint, plants and water stay.",
            metres(lo),
            metres(hi)
        );
        self.set_preview(Preview {
            label: "Built terrain from graph".into(),
            summary,
            heights: Some(built.heights),
            paint: None,
            area: None,
            from_ramp: false,
        });
        self.terrain_graph.show_graph = false;
    }

    /// The Inspector for the Terrain graph tool.
    pub fn terrain_graph_inspector(&mut self, ui: &mut egui::Ui) {
        self.terrain_graph.update_pictures(ui.ctx(), &self.terrain);
        // What you need right now: the result and Build preview.
        ui_kit::heading(ui, Kind::Play, "Terrain graph");
        let ground = self.terrain_graph.doc.ground();
        ui.horizontal(|ui| {
            if let Some(t) = ground.and_then(|id| self.terrain_graph.pictures.get(&id)) {
                ui.add(egui::Image::new((t.id(), egui::vec2(128.0, 128.0))))
                    .note("The Ground step seen from above, shaded like a relief map. Light comes from the top left.");
            }
            ui.vertical(|ui| {
                if let Some((lo, hi)) = ground.and_then(|id| self.terrain_graph.ranges.get(&id)) {
                    ui.label(format!("Lowest {}", metres(*lo)));
                    ui.label(format!("Highest {}", metres(*hi)));
                }
                ui.label(RichText::new("Top view of the result").weak());
            });
        });
        ui.horizontal_wrapped(|ui| self.terrain_graph_build_button(ui));
        ui.add_space(6.0);

        // The picked step.
        let picked: Vec<NodeId> = self.terrain_graph.view.selected.iter().copied().collect();
        match picked.as_slice() {
            [id] if self.terrain_graph.doc.graph.node(*id).is_some() => {
                let id = *id;
                let mut op = self
                    .terrain_graph
                    .doc
                    .graph
                    .node(id)
                    .expect("checked")
                    .kind
                    .clone();
                ui_kit::editing_header(
                    ui,
                    Kind::Parts,
                    "Step",
                    &op.title(),
                    "in the terrain graph",
                );
                if let Some(t) = self.terrain_graph.pictures.get(&id) {
                    ui.add(egui::Image::new((t.id(), egui::vec2(96.0, 96.0))))
                        .note("This step's result, seen from above.");
                }
                if step_settings(ui, &mut op) {
                    let title = op.title();
                    if let Some(n) = self.terrain_graph.doc.graph.node_mut(id) {
                        n.kind = op;
                    }
                    self.terrain_graph.label(format!("Changed {title}"));
                }
            }
            [] | [_] => {
                ui.label(
                    RichText::new("Click a step in the graph to change it. Add steps with Add a step above the graph.")
                        .weak(),
                );
            }
            many => {
                ui_kit::heading(ui, Kind::Parts, &format!("{} steps picked", many.len()));
                ui.label(
                    RichText::new("Press Delete to remove them, or drag a title to move them all.")
                        .weak(),
                );
            }
        }
        ui.add_space(6.0);

        let sections = Sections::new("terrain-graph").first_open("size");
        let (w, d) = (self.terrain.width(), self.terrain.depth());
        let spacing = self.terrain.spacing();
        let [ex, ez] = Frame::of_terrain(&self.terrain).extent();
        sections.show(
            ui,
            "size",
            Kind::Shape,
            "Terrain size",
            format!("{w} x {d} points, {} x {}", metres(ex), metres(ez)),
            |ui| {
                ui.label(format!(
                    "The graph builds at the terrain's own size: {w} x {d} points, {spacing} m apart. To change the size, use New terrain on the Terrain in the Scene list."
                ));
            },
        );
        let size = self.terrain_graph.doc.picture_size;
        sections.show(
            ui,
            "more",
            Kind::More,
            "Pictures",
            format!("{size} points across"),
            |ui| {
                ui.label("Picture size").note(
                    "Points across each step's picture. Bigger is sharper; smaller keeps sliders quick.",
                );
                for s in PICTURE_SIZES {
                    if ui
                        .radio(self.terrain_graph.doc.picture_size == s, format!("{s} points"))
                        .clicked()
                        && self.terrain_graph.doc.picture_size != s
                    {
                        self.terrain_graph.doc.picture_size = s;
                        self.terrain_graph.label(format!("Set picture size to {s} points"));
                    }
                }
            },
        );
    }

    /// Record finished edits in History and pick up a finished build. Runs
    /// every frame; waits while a button is held or a box is typed in, so
    /// one drag is one History line.
    pub fn commit_terrain_graph_edits(&mut self, ctx: &egui::Context) {
        self.poll_terrain_graph_build(ctx);
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_terrain_graph_edits();
        }
    }

    pub fn flush_terrain_graph_edits(&mut self) {
        let g = &mut self.terrain_graph;
        if g.doc == g.committed {
            return;
        }
        let label = g
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed the terrain graph".into());
        let before = std::mem::replace(&mut g.committed, g.doc.clone());
        self.history.push(label, Snapshot::terrain_graph(before));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_view::tests::editor;

    /// Wait for the build thread and pick up what it made.
    fn finish_build(app: &mut EditorApp) {
        let ctx = egui::Context::default();
        for _ in 0..600 {
            app.poll_terrain_graph_build(&ctx);
            if app.terrain_graph.job.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the build did not finish");
    }

    fn add_mountain(app: &mut EditorApp) {
        let g = &mut app.terrain_graph.doc;
        let ground = g.ground().unwrap();
        let m = g
            .graph
            .add(TerrainOp::shape(ShapeKind::Mountain), [0.0, 0.0]);
        g.graph
            .connect(
                tf_graph::OutPin { node: m, pin: 0 },
                tf_graph::InPin {
                    node: ground,
                    pin: 0,
                },
            )
            .unwrap();
        app.terrain_graph.label("Linked Mountain to Ground");
        app.flush_terrain_graph_edits();
    }

    #[test]
    fn build_preview_apply_is_one_undo_step() {
        let mut app = editor("terrain_graph_apply");
        app.tool = Tool::TerrainGraph;
        add_mountain(&mut app);
        let before = app.terrain.clone();
        let paint = app.paint.clone();
        let steps = app.history.recent().count();
        app.start_terrain_graph_build();
        finish_build(&mut app);
        assert!(app.preview.is_some(), "{}", app.message);
        assert_eq!(app.terrain, before, "a preview changes nothing yet");
        assert!(
            !app.terrain_graph.show_graph,
            "the 3D view shows the preview"
        );
        app.apply_preview();
        assert_ne!(app.terrain, before);
        assert_eq!(app.history.recent().count(), steps + 1);
        assert_eq!(app.paint, paint, "paint stays");
        app.undo();
        assert_eq!(app.terrain, before, "one Ctrl+Z gives the old ground back");
    }

    #[test]
    fn cancelling_a_build_changes_nothing() {
        let mut app = editor("terrain_graph_cancel");
        add_mountain(&mut app);
        app.start_terrain_graph_build();
        app.terrain_graph.job.as_ref().unwrap().progress.cancel();
        finish_build(&mut app);
        // A tiny terrain may finish before Cancel lands; either way nothing is applied.
        let before = app.terrain.clone();
        app.cancel_preview();
        assert_eq!(app.terrain, before);
    }

    #[test]
    fn graph_edits_undo() {
        let mut app = editor("terrain_graph_undo");
        let start = app.terrain_graph.doc.clone();
        add_mountain(&mut app);
        assert_ne!(app.terrain_graph.doc, start);
        assert_eq!(
            app.history.recent().next(),
            Some("Linked Mountain to Ground")
        );
        app.undo();
        assert_eq!(app.terrain_graph.doc, start);
        app.redo();
        assert_eq!(app.terrain_graph.doc.graph.nodes().len(), 3);
    }

    #[test]
    fn nothing_linked_into_ground_says_so() {
        let mut app = editor("terrain_graph_unlinked");
        let ground = app.terrain_graph.doc.ground().unwrap();
        app.terrain_graph.doc.graph.disconnect(tf_graph::InPin {
            node: ground,
            pin: 0,
        });
        app.start_terrain_graph_build();
        finish_build(&mut app);
        assert!(app.preview.is_none());
        assert!(app.message.contains("Nothing is linked"), "{}", app.message);
    }
}
