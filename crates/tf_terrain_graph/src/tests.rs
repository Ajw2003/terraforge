//! The design's done tests that need no app.

use crate::*;
use tf_graph::{ConnectError, Graph, InPin, NodeId, OutPin};
use tf_terrain::Heightmap;

fn link(g: &mut Graph<TerrainOp>, from: NodeId, to: NodeId, pin: usize) {
    g.connect(OutPin { node: from, pin: 0 }, InPin { node: to, pin })
        .expect("link");
}

/// Ridged noise on a mountain, terraced and blurred, into Ground.
fn mountain_graph(erode: bool) -> TerrainGraphDoc {
    let mut doc = TerrainGraphDoc::starter();
    let g = &mut doc.graph;
    let ground = g
        .nodes()
        .iter()
        .find(|n| matches!(n.kind, TerrainOp::Ground))
        .unwrap()
        .id;
    let noise = g.add(TerrainOp::noise(NoiseKind::SharpRidges), [0.0, 0.0]);
    let mountain = g.add(TerrainOp::shape(ShapeKind::Mountain), [0.0, 0.0]);
    let blend = g.add(
        TerrainOp::Blend {
            mode: BlendMode::Add,
            strength: 1.0,
        },
        [0.0, 0.0],
    );
    let blur = g.add(TerrainOp::Blur { radius: 8.0 }, [0.0, 0.0]);
    link(g, mountain, blend, 0);
    link(g, noise, blend, 1);
    link(g, blend, blur, 0);
    let last = if erode {
        let e = g.add(TerrainOp::Erosion(Erosion::default()), [0.0, 0.0]);
        link(g, blur, e, 0);
        e
    } else {
        blur
    };
    link(g, last, ground, 0);
    doc
}

#[test]
fn same_graph_same_ground_every_time() {
    let terrain = Heightmap::flat(129, 129, 2.0);
    let doc = mountain_graph(true);
    let a = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    let b = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    assert_eq!(a.heights, b.heights);
    let (lo, hi) = a.heights.range();
    assert!(hi - lo > 50.0, "a mountain should stand up: {lo}..{hi}");
}

#[test]
fn pictures_and_build_agree_when_the_terrain_is_small() {
    let terrain = Heightmap::flat(129, 129, 2.0);
    let doc = mountain_graph(true);
    let built = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    let mut eval = Evaluator::new();
    let frame = Frame::of_terrain(&terrain).shrunk_to(257);
    eval.run(&doc.graph, frame, &terrain, 0);
    let ground = doc.ground().unwrap();
    assert_eq!(eval.field(ground).unwrap().values, built.heights.heights());
}

/// Largest difference between a full build, read at the picture's points,
/// and the picture, as a share of the height range.
fn picture_gap(erode: bool) -> f32 {
    let terrain = Heightmap::flat(1025, 1025, 1.0);
    let doc = mountain_graph(erode);
    let built = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    let mut eval = Evaluator::new();
    let frame = Frame::of_terrain(&terrain).shrunk_to(257);
    assert_eq!(frame.spacing, 4.0);
    eval.run(&doc.graph, frame, &terrain, 0);
    let small = eval.field(doc.ground().unwrap()).unwrap();
    let (lo, hi) = built.heights.range();
    let mut sum = 0.0;
    for z in 0..257 {
        for x in 0..257 {
            let full = built.heights.get(x * 4, z * 4);
            sum += (full - small.at(x as isize, z as isize)).abs();
        }
    }
    let gap = sum / (257.0 * 257.0) / (hi - lo);
    eprintln!("picture gap (erosion {erode}): {:.3}%", gap * 100.0);
    gap
}

#[test]
fn small_pictures_show_the_same_shapes() {
    let gap = picture_gap(false);
    assert!(gap < 0.01, "pictures should be within 1%: {gap}");
}

#[test]
fn erosion_pictures_are_a_rough_guide() {
    let gap = picture_gap(true);
    assert!(gap < 0.05, "eroded pictures should be within 5%: {gap}");
}

#[test]
fn a_long_chain_holds_few_fields() {
    let terrain = Heightmap::flat(257, 257, 1.0);
    let mut doc = TerrainGraphDoc::starter();
    let ground = doc.ground().unwrap();
    let g = &mut doc.graph;
    let mut last = g.add(TerrainOp::noise(NoiseKind::SmoothHills), [0.0, 0.0]);
    for i in 0..10 {
        let n = g.add(
            TerrainOp::HeightRange {
                from: [0.0, 100.0],
                to: [0.0, 100.0 + i as f32],
                curve: 1.0,
            },
            [0.0, 0.0],
        );
        link(g, last, n, 0);
        last = n;
    }
    link(g, last, ground, 0);
    let built = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    assert_eq!(built.steps, 12);
    assert!(built.peak_fields <= 4, "{}", built.peak_fields);
}

#[test]
fn cancel_stops_with_nothing_built() {
    let terrain = Heightmap::flat(129, 129, 2.0);
    let progress = Progress::new();
    progress.cancel();
    let r = build(&mountain_graph(true).graph, &terrain, &progress);
    assert_eq!(r.unwrap_err(), BuildError::Cancelled);
}

#[test]
fn nothing_linked_says_so() {
    let terrain = Heightmap::flat(33, 33, 1.0);
    let mut doc = TerrainGraphDoc::starter();
    let ground = doc.ground().unwrap();
    doc.graph.disconnect(InPin {
        node: ground,
        pin: 0,
    });
    let r = build(&doc.graph, &terrain, &Progress::new());
    assert_eq!(r.unwrap_err(), BuildError::NothingLinked);
}

#[test]
fn the_starter_graph_keeps_the_ground_as_it_is() {
    let mut terrain = Heightmap::flat(65, 65, 1.5);
    tf_terrain::add_hills(&mut terrain, 4, 30.0);
    let built = build(
        &TerrainGraphDoc::starter().graph,
        &terrain,
        &Progress::new(),
    )
    .unwrap();
    assert_eq!(built.heights, terrain);
}

#[test]
fn loops_are_refused() {
    let mut doc = mountain_graph(false);
    let g = &mut doc.graph;
    let order = g.order();
    // Link the last step before Ground back into the first one with an input.
    let blur = order
        .iter()
        .copied()
        .find(|id| matches!(g.node(*id).unwrap().kind, TerrainOp::Blur { .. }))
        .unwrap();
    let blend = order
        .iter()
        .copied()
        .find(|id| matches!(g.node(*id).unwrap().kind, TerrainOp::Blend { .. }))
        .unwrap();
    let r = g.connect(
        OutPin { node: blur, pin: 0 },
        InPin {
            node: blend,
            pin: 2,
        },
    );
    assert_eq!(r, Err(ConnectError::WouldLoop));
}

#[test]
fn saved_graphs_open_the_same() {
    let doc = mountain_graph(true);
    let text = serde_json::to_string(&doc).unwrap();
    let back: TerrainGraphDoc = serde_json::from_str(&text).unwrap();
    assert_eq!(back, doc);
    // A file from before any setting existed opens as the starter graph.
    let empty: TerrainGraphDoc = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, TerrainGraphDoc::starter());
}

#[test]
fn every_step_has_words() {
    for (_, op) in catalogue() {
        assert!(!op.title().is_empty());
        assert!(op.help().ends_with('.'), "{}", op.title());
        for p in op.inputs().iter().chain(op.outputs()) {
            assert!(p.help.ends_with('.'), "{}: {}", op.title(), p.name);
            assert!(!p.kind.word().is_empty());
        }
    }
}

#[test]
fn pictures_have_one_pixel_per_point() {
    let terrain = Heightmap::flat(65, 33, 1.0);
    let doc = mountain_graph(false);
    let mut eval = Evaluator::new();
    let frame = Frame::of_terrain(&terrain);
    eval.run(&doc.graph, frame, &terrain, 0);
    let f = eval.field(doc.ground().unwrap()).unwrap();
    let p = picture(f, PinKind::Height);
    assert_eq!((p.width, p.height), (65, 33));
    assert_eq!(p.rgba.len(), 65 * 33 * 4);
}

#[test]
fn a_slider_only_redoes_the_steps_after_it() {
    let terrain = Heightmap::flat(65, 65, 2.0);
    let mut doc = mountain_graph(false);
    let frame = Frame::of_terrain(&terrain);
    let mut eval = Evaluator::new();
    let all = eval.run(&doc.graph, frame, &terrain, 0);
    assert!(all.len() >= 5);
    let blur = doc
        .graph
        .nodes()
        .iter()
        .find(|n| matches!(n.kind, TerrainOp::Blur { .. }))
        .unwrap()
        .id;
    doc.graph.node_mut(blur).unwrap().kind = TerrainOp::Blur { radius: 12.0 };
    let redone = eval.run(&doc.graph, frame, &terrain, 0);
    assert_eq!(redone.len(), 2, "Blur and Ground only");
}

/// The largest terrain, with erosion. Slow, so it runs on request:
/// `cargo test -p tf_terrain_graph --release -- --ignored`.
#[test]
#[ignore]
fn a_4097_terrain_builds() {
    let terrain = Heightmap::flat(4097, 4097, 1.0);
    let doc = mountain_graph(true);
    let start = std::time::Instant::now();
    let built = build(&doc.graph, &terrain, &Progress::new()).unwrap();
    eprintln!(
        "4097 build with erosion: {:.1} s, {} steps, at most {} fields held",
        start.elapsed().as_secs_f32(),
        built.steps,
        built.peak_fields
    );
    assert_eq!(built.heights.width(), 4097);
    assert!(built.peak_fields <= 4);
}
