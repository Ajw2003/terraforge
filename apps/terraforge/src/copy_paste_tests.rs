//! Copy and paste in Materials mode (nodes, node settings, whole materials
//! and textures, a material on a part) and of painted layers in Model mode.
//! Every paste is one undo step.

use crate::app::{EditorApp, Tool};
use crate::graph_view::{Copied, NodeAction};
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::material_uses::material_key;
use crate::settings::Settings;
use eframe::egui;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_material::tf_graph::{InPin, NodeKind, OutPin};
use tf_material::{MatNode, Op};

fn editor(name: &str) -> EditorApp {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_copy_paste_{}_{}_{}",
        name,
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = EditorApp::start(
        dir,
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    );
    a.set_mode(Mode::Materials);
    a
}

fn number(value: f32) -> MatNode {
    MatNode::new(Op::Number {
        value,
        unity_setting: None,
    })
}

/// Two linked nodes in the current material, both picked.
fn two_linked(a: &mut EditorApp) {
    let g = &mut a.materials.material_mut().graph;
    let n = g.add(number(0.25), [0.0, 400.0]);
    let add = g.add(MatNode::new(Op::Blend), [250.0, 400.0]);
    g.connect(OutPin { node: n, pin: 0 }, InPin { node: add, pin: 0 })
        .unwrap();
    a.materials.view.selected = [n, add].into();
    a.flush_material_edits();
}

fn act(a: &mut EditorApp, ctx: &egui::Context, action: NodeAction) {
    a.material_node_action(ctx, action, Some([1000.0, 1000.0]));
}

#[test]
fn nodes_paste_into_another_material_and_undo_takes_them_out() {
    let ctx = egui::Context::default();
    let mut a = editor("nodes");
    two_linked(&mut a);
    act(&mut a, &ctx, NodeAction::Copy);
    assert!(matches!(a.materials.copied, Some(Copied::Nodes(ref c)) if c.len() == 2));

    // A second material, then paste.
    a.materials
        .library
        .push(crate::materials::MaterialEntry::new_in(
            &std::env::temp_dir(),
            "Second",
        ));
    a.materials.current = a.materials.library.len() - 1;
    a.materials.view = Default::default();
    a.flush_material_edits();
    let before = a.materials.material().graph.clone();
    act(&mut a, &ctx, NodeAction::Paste);
    a.flush_material_edits();
    let g = &a.materials.material().graph;
    assert_eq!(g.nodes().len(), before.nodes().len() + 2);
    assert_eq!(
        g.links().len(),
        before.links().len() + 1,
        "the link came too"
    );
    assert_eq!(
        a.materials.view.selected.len(),
        2,
        "the pasted nodes are picked"
    );
    // They land where asked: the top-left node at the paste spot.
    assert!(
        g.nodes()
            .iter()
            .any(|n| n.pos == [1000.0, 1000.0] && n.kind == number(0.25))
    );
    a.undo();
    assert_eq!(a.materials.material().graph, before);
}

#[test]
fn cut_and_duplicate_change_the_graph_once_each() {
    let ctx = egui::Context::default();
    let mut a = editor("cut");
    two_linked(&mut a);
    let start = a.materials.material().graph.nodes().len();
    act(&mut a, &ctx, NodeAction::Duplicate);
    a.flush_material_edits();
    assert_eq!(a.materials.material().graph.nodes().len(), start + 2);
    act(&mut a, &ctx, NodeAction::Cut);
    a.flush_material_edits();
    assert_eq!(a.materials.material().graph.nodes().len(), start);
    assert!(a.materials.view.selected.is_empty());
    a.undo();
    assert_eq!(a.materials.material().graph.nodes().len(), start + 2);
}

#[test]
fn the_output_node_is_never_copied() {
    let ctx = egui::Context::default();
    let mut a = editor("output");
    let out = a.materials.material().output_id().unwrap();
    a.materials.view.selected = [out].into();
    act(&mut a, &ctx, NodeAction::Copy);
    assert!(a.materials.copied.is_none());
    act(&mut a, &ctx, NodeAction::Duplicate);
    let outputs = a
        .materials
        .material()
        .graph
        .nodes()
        .iter()
        .filter(|n| !n.kind.removable())
        .count();
    assert_eq!(outputs, 1);
}

#[test]
fn settings_paste_onto_nodes_of_the_same_sort_only() {
    let ctx = egui::Context::default();
    let mut a = editor("settings");
    let g = &mut a.materials.material_mut().graph;
    let from = g.add(number(0.75), [0.0, 400.0]);
    let to = g.add(number(0.1), [0.0, 600.0]);
    let other = g.add(MatNode::new(Op::Blend), [0.0, 800.0]);
    a.flush_material_edits();
    a.materials.view.selected = [from].into();
    act(&mut a, &ctx, NodeAction::CopySettings);
    a.materials.view.selected = [to, other].into();
    act(&mut a, &ctx, NodeAction::PasteSettings);
    a.flush_material_edits();
    let g = &a.materials.material().graph;
    assert_eq!(g.node(to).unwrap().kind, number(0.75));
    assert_eq!(g.node(other).unwrap().kind, MatNode::new(Op::Blend));
    a.undo();
    assert_eq!(
        a.materials.material().graph.node(to).unwrap().kind,
        number(0.1)
    );
}

#[test]
fn whole_materials_copy_and_paste_as_new_or_over_another() {
    let ctx = egui::Context::default();
    let mut a = editor("whole");
    two_linked(&mut a);
    a.materials.view.selected.clear();
    // Nothing picked: Ctrl+C takes the whole material.
    act(&mut a, &ctx, NodeAction::Copy);
    let copied = a.materials.material().clone();
    assert!(matches!(a.materials.copied, Some(Copied::Whole(_))));

    let count = a.materials.library.len();
    act(&mut a, &ctx, NodeAction::Paste);
    a.flush_material_edits();
    assert_eq!(a.materials.library.len(), count + 1);
    let pasted = a.materials.material();
    assert_eq!(pasted.graph, copied.graph);
    assert_ne!(pasted.name, copied.name, "the new one gets its own name");

    // Over another: it keeps its name and file.
    a.materials
        .library
        .push(crate::materials::MaterialEntry::new_in(
            &std::env::temp_dir(),
            "Plain",
        ));
    let plain = a.materials.library.len() - 1;
    a.flush_material_edits();
    let file = a.materials.library[plain].file.clone();
    a.paste_material_over(plain);
    a.flush_material_edits();
    assert_eq!(a.materials.library[plain].material.graph, copied.graph);
    assert_eq!(a.materials.library[plain].material.name, "Plain");
    assert_eq!(a.materials.library[plain].file, file);
    a.undo();
    assert_ne!(a.materials.library[plain].material.graph, copied.graph);
}

#[test]
fn a_copied_material_goes_onto_a_part() {
    let ctx = egui::Context::default();
    let mut a = editor("uses");
    a.copy_whole_material(&ctx, 0);
    let key = material_key(&a.materials.library[0]);
    let name = a.materials.library[0].material.name.clone();
    a.use_material_on("builtin:rock".into(), "Rock", key.clone(), &name);
    assert_eq!(a.materials.uses.map.get("builtin:rock"), Some(&key));
    a.undo();
    assert_eq!(a.materials.uses.map.get("builtin:rock"), None);
}

#[test]
fn texture_nodes_and_whole_textures_copy_and_paste() {
    let ctx = egui::Context::default();
    let mut a = editor("textures");
    a.textures.open = true;
    let preset = tf_texture::presets::Preset::Bricks;
    a.textures.library[a.textures.current].doc = tf_texture::presets::build(preset, preset.label());
    a.flush_texture_edits();
    let ids: std::collections::BTreeSet<_> = a
        .textures
        .doc()
        .graph
        .nodes()
        .iter()
        .map(|n| n.id)
        .collect();
    a.textures.view.selected = ids;
    let start = a.textures.doc().graph.nodes().len();
    a.texture_node_action(&ctx, NodeAction::Copy, None);
    a.texture_node_action(&ctx, NodeAction::Paste, Some([2000.0, 0.0]));
    a.flush_texture_edits();
    assert_eq!(
        a.textures.doc().graph.nodes().len(),
        start * 2 - 1,
        "all but the output"
    );
    a.undo();
    assert_eq!(a.textures.doc().graph.nodes().len(), start);

    a.textures.view.selected.clear();
    a.texture_node_action(&ctx, NodeAction::Copy, None);
    let count = a.textures.library.len();
    a.texture_node_action(&ctx, NodeAction::Paste, None);
    a.flush_texture_edits();
    assert_eq!(a.textures.library.len(), count + 1);
    a.undo();
    assert_eq!(a.textures.library.len(), count);
}

#[test]
fn keys_reach_the_graph_but_not_while_typing() {
    let ctx = egui::Context::default();
    let mut a = editor("keys");
    two_linked(&mut a);
    let start = a.materials.material().graph.nodes().len();
    let keys = || egui::RawInput {
        events: vec![
            egui::Event::ModifiersChanged(egui::Modifiers::COMMAND),
            egui::Event::Copy,
            egui::Event::Paste("TerraForge: 2 nodes".into()),
        ],
        ..Default::default()
    };
    let mut out = ctx.run_ui(keys(), |ui| a.graph_shortcuts(ui.ctx()));
    out.textures_delta.clear();
    a.flush_material_edits();
    assert_eq!(a.materials.material().graph.nodes().len(), start + 2);

    // With a text box being typed in, the keys are the text box's.
    let mut text = String::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.text_edit_singleline(&mut text).request_focus();
    });
    out.textures_delta.clear();
    let mut out = ctx.run_ui(keys(), |ui| {
        ui.text_edit_singleline(&mut text);
        a.graph_shortcuts(ui.ctx());
    });
    out.textures_delta.clear();
    a.flush_material_edits();
    assert_eq!(a.materials.material().graph.nodes().len(), start + 2);
}

#[test]
fn painted_layers_copy_onto_another_model() {
    let ctx = egui::Context::default();
    let mut a = editor("layers");
    a.set_mode(Mode::Model);
    a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
    let first = a.models.doc.active.unwrap();
    a.start_painting(first);
    a.add_shape("Box", tf_model::Primitive::Cube { size: 1.0 });
    let second = a.models.doc.active.unwrap();
    assert_ne!(first, second);
    a.start_painting(second);
    a.tool = Tool::PaintTexture;

    a.models.doc.active = Some(first);
    a.copy_paint_layer(&ctx);
    let (layer, _) = a.texpaint.layer_clip.clone().unwrap();
    a.models.doc.active = Some(second);
    let before = a.texpaint.doc.projects[&second].layers.len();
    a.paste_paint_layer();
    let p = &a.texpaint.doc.projects[&second];
    assert_eq!(p.layers.len(), before + 1);
    assert_eq!(p.layer(p.active.unwrap()).unwrap().name, layer.name);
    a.undo();
    assert_eq!(a.texpaint.doc.projects[&second].layers.len(), before);
}
