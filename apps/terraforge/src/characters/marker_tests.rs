//! Move joint markers, driven through the 3D view's real mouse handling:
//! pressing, dragging and letting go in egui frames, as a person would.

use super::{CharacterDoc, Preview, RigStep};
use crate::app::{EditorApp, Tool};
use crate::gizmo;
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::settings::Settings;
use eframe::egui::{self, Event, Key, PointerButton, Pos2, RawInput, Rect, vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_anim::rig::{FitOptions, MarkerId};
use tf_anim::weights::WeightOptions;
use tf_anim::{BodyType, Markers};
use tf_core::glam::Vec3;
use tf_terrain::Heightmap;

const SCREEN: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2::new(1000.0, 700.0),
};

/// An editor in Characters mode with the practice person, looked at from
/// the front, and Move joint markers picked. Mirror is off so one dot moves.
fn editor(name: &str) -> EditorApp {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_markers_{}_{}_{}",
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
    a.terrain = Heightmap::flat(65, 65, 1.0);
    let ch = tf_anim::samples::Sample::Person.build();
    a.restore_characters(CharacterDoc {
        character: Some(Arc::new(ch)),
        step: RigStep::Body,
        ..Default::default()
    });
    a.chars.body_choice = BodyType::TwoLegs;
    a.set_mode(Mode::Characters);
    a.tool = Tool::Markers;
    a.chars.mirror = false;
    a
}

fn fitted(a: &EditorApp) -> Markers {
    let ch = a.chars.doc.character.as_ref().unwrap();
    tf_anim::rig::fit_markers(&ch.mesh, BodyType::TwoLegs, FitOptions::default())
}

/// The editor with its markers kept, on "Check the joint markers".
fn with_markers(name: &str) -> EditorApp {
    let mut a = editor(name);
    let m = fitted(&a);
    a.chars.doc.markers = Some(m);
    a.chars.doc.step = RigStep::Markers;
    a.chars.touched();
    a
}

/// One frame of the 3D view's mouse handling. Returns the view's rect.
fn frame(ctx: &egui::Context, a: &mut EditorApp, events: Vec<Event>) -> Rect {
    let input = RawInput {
        screen_rect: Some(SCREEN),
        events,
        ..Default::default()
    };
    let mut rect = Rect::NOTHING;
    let mut out = ctx.run_ui(input, |ui| {
        rect = ui.max_rect();
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        a.character_input(ui, &response);
    });
    out.textures_delta.clear();
    rect
}

/// A context with the camera on the character, and the view's rect.
fn start(a: &mut EditorApp) -> (egui::Context, Rect) {
    let ctx = egui::Context::default();
    let rect = frame(&ctx, a, vec![]);
    a.frame_character();
    (ctx, rect)
}

fn aspect(rect: Rect) -> f32 {
    rect.width() / rect.height()
}

fn button(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

/// Press at `from`, move by `by` in a few steps and, with `release`, let go.
fn drag(ctx: &egui::Context, a: &mut EditorApp, from: Pos2, by: egui::Vec2, release: bool) {
    frame(ctx, a, vec![Event::PointerMoved(from)]);
    frame(ctx, a, vec![button(from, true)]);
    for i in 1..=4 {
        frame(
            ctx,
            a,
            vec![Event::PointerMoved(from + by * (i as f32 / 4.0))],
        );
    }
    if release {
        frame(ctx, a, vec![button(from + by, false)]);
        frame(ctx, a, vec![]);
    }
}

fn click(ctx: &egui::Context, a: &mut EditorApp, at: Pos2) {
    frame(ctx, a, vec![Event::PointerMoved(at)]);
    frame(ctx, a, vec![button(at, true)]);
    frame(ctx, a, vec![button(at, false)]);
    frame(ctx, a, vec![]);
}

/// Where marker `id` of `m` shows on screen.
fn on_screen(a: &EditorApp, rect: Rect, m: &Markers, id: MarkerId) -> Pos2 {
    let screen = a.model_screen(rect, aspect(rect));
    screen
        .project(a.character_placement().transform_point3(m.get(id)))
        .unwrap()
}

/// The dot with the most room around it on screen, so a press finds it.
fn lonely_dot(a: &EditorApp, rect: Rect, m: &Markers) -> MarkerId {
    let spots: Vec<(MarkerId, Pos2)> = m
        .handles()
        .into_iter()
        .map(|(id, _, _)| (id, on_screen(a, rect, m, id)))
        .filter(|(_, p)| rect.shrink(150.0).contains(*p))
        .collect();
    spots
        .iter()
        .map(|(id, p)| {
            let room = spots
                .iter()
                .filter(|(o, _)| o != id)
                .map(|(_, q)| p.distance(*q))
                .fold(f32::MAX, f32::min);
            (*id, room)
        })
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(id, _)| id)
        .unwrap()
}

fn shown(a: &EditorApp) -> Markers {
    a.chars.shown_markers().unwrap().clone()
}

#[test]
fn a_dot_drags_while_the_ghost_markers_show() {
    let mut a = editor("ghost");
    a.preview_markers();
    assert!(matches!(a.chars.preview, Some(Preview::Markers(_))));
    let (ctx, rect) = start(&mut a);
    let before = shown(&a);
    let id = lonely_dot(&a, rect, &before);
    let at = on_screen(&a, rect, &before, id);
    let steps = a.history.recent().count();
    drag(&ctx, &mut a, at, vec2(40.0, 0.0), true);
    let after = shown(&a);
    assert!(
        after.get(id).x > before.get(id).x + 0.01,
        "the ghost dot moved right: {:?} -> {:?}",
        before.get(id),
        after.get(id)
    );
    assert!(a.chars.doc.markers.is_none(), "nothing is kept yet");
    assert_eq!(a.history.recent().count(), steps, "no History line yet");
    // Place these markers keeps the moved dot.
    a.apply_character_preview();
    assert_eq!(a.chars.doc.markers.as_ref().unwrap().get(id), after.get(id));
}

#[test]
fn dragging_a_dot_keeps_where_it_was_grabbed() {
    let mut a = with_markers("grab");
    let (ctx, rect) = start(&mut a);
    let before = shown(&a);
    let id = lonely_dot(&a, rect, &before);
    let centre = on_screen(&a, rect, &before, id);
    // Grab the dot 6 points off its middle and move 30 points right.
    let grab = centre + vec2(0.0, 6.0);
    drag(&ctx, &mut a, grab, vec2(30.0, 0.0), true);
    let now = on_screen(&a, rect, &shown(&a), id);
    assert!(
        (now - (centre + vec2(30.0, 0.0))).length() < 1.5,
        "the dot moved by the mouse's move, not to the mouse: {centre:?} -> {now:?}"
    );
}

#[test]
fn a_picked_dot_has_move_handles_and_the_up_arrow_moves_it_only_up() {
    let mut a = with_markers("arrow");
    let (ctx, rect) = start(&mut a);
    let before = shown(&a);
    let id = lonely_dot(&a, rect, &before);
    let dot = on_screen(&a, rect, &before, id);
    click(&ctx, &mut a, dot);
    assert_eq!(a.chars.selected_marker, Some(id));
    // A point on the up arrow, most of the way along it.
    let screen = a.model_screen(rect, aspect(rect));
    let pivot = a.character_placement().transform_point3(before.get(id));
    let len = gizmo::SIZE * screen.metres_per_point(pivot, a.camera.fov_y);
    let on_arrow = screen.project(pivot + Vec3::Y * len * 0.8).unwrap();
    assert_eq!(
        a.marker_gizmo_hit(&screen, aspect(rect), on_arrow),
        Some(gizmo::Handle::MoveAxis(gizmo::Axis3::Y))
    );
    let steps = a.history.recent().count();
    // Drag up and to the side: only the up part counts.
    drag(&ctx, &mut a, on_arrow, vec2(25.0, -30.0), true);
    let (was, now) = (before.get(id), shown(&a).get(id));
    assert!(now.y > was.y + 0.01, "it went up: {was:?} -> {now:?}");
    assert!((now.x - was.x).abs() < 1e-4 && (now.z - was.z).abs() < 1e-4);
    assert_eq!(a.history.recent().count(), steps + 1, "one History line");
    a.undo();
    assert_eq!(shown(&a).get(id), was);
}

#[test]
fn esc_during_a_drag_puts_the_dot_back() {
    let mut a = with_markers("esc");
    let (ctx, rect) = start(&mut a);
    let before = shown(&a);
    let id = lonely_dot(&a, rect, &before);
    let at = on_screen(&a, rect, &before, id);
    let steps = a.history.recent().count();
    drag(&ctx, &mut a, at, vec2(40.0, 0.0), false);
    assert_ne!(shown(&a).get(id), before.get(id), "it moved while dragged");
    frame(&ctx, &mut a, vec![key(Key::Escape)]);
    frame(&ctx, &mut a, vec![button(at + vec2(40.0, 0.0), false)]);
    assert_eq!(shown(&a), before);
    assert_eq!(a.history.recent().count(), steps);
}

#[test]
fn moving_a_dot_after_the_skeleton_is_made_makes_it_again() {
    let mut a = with_markers("rigged");
    let markers = shown(&a);
    a.chars
        .doc
        .character_mut()
        .unwrap()
        .rig(&markers, WeightOptions::default());
    a.chars.doc.pose = a.chars.doc.character.as_ref().unwrap().rest_pose();
    a.chars.doc.step = RigStep::Pose;
    a.chars.touched();
    let (ctx, rect) = start(&mut a);
    let id = lonely_dot(&a, rect, &markers);
    let bone_was = a.chars.doc.skeleton().unwrap().clone();
    let at = on_screen(&a, rect, &markers, id);
    let steps = a.history.recent().count();
    drag(&ctx, &mut a, at, vec2(40.0, 0.0), true);
    let moved = shown(&a);
    assert_ne!(moved.get(id), markers.get(id));
    let skel = a.chars.doc.skeleton().unwrap();
    assert_eq!(
        *skel,
        tf_anim::rig::build_skeleton(&moved),
        "the skeleton is made from the moved dots"
    );
    assert_ne!(*skel, bone_was);
    assert!(a.chars.doc.is_rigged(), "the skin is made again too");
    assert_eq!(a.history.recent().count(), steps + 1);
    assert!(
        a.message.contains("made the skeleton again"),
        "{}",
        a.message
    );
    a.undo();
    assert_eq!(*a.chars.doc.skeleton().unwrap(), bone_was);
}

#[test]
fn the_ghost_skeleton_follows_a_moved_dot() {
    let mut a = with_markers("ghost_skeleton");
    a.chars.doc.step = RigStep::Skin;
    a.preview_skeleton();
    let (ctx, rect) = start(&mut a);
    let before = shown(&a);
    let id = lonely_dot(&a, rect, &before);
    let dot = on_screen(&a, rect, &before, id);
    drag(&ctx, &mut a, dot, vec2(40.0, 0.0), true);
    let moved = shown(&a);
    assert_ne!(moved.get(id), before.get(id));
    match &a.chars.preview {
        Some(Preview::Skeleton(s)) => assert_eq!(*s, tf_anim::rig::build_skeleton(&moved)),
        other => panic!("the ghost skeleton is still shown: {other:?}"),
    }
}

#[test]
fn refit_keeps_changed_clips_and_remakes_unchanged_starter_clips() {
    let a = with_markers("refit");
    let markers = shown(&a);
    let mut ch = (**a.chars.doc.character.as_ref().unwrap()).clone();
    ch.rig(&markers, WeightOptions::default());
    ch.clips[1].length += 1.0; // a clip someone changed
    let changed = ch.clips[1].clone();
    let mut moved = markers.clone();
    let first = moved.handles()[0].0;
    moved.set(first, moved.get(first) + Vec3::new(0.0, 0.05, 0.0), false);
    ch.refit(&moved, WeightOptions::default());
    let fresh = tf_anim::library::starter_clips(ch.skeleton.as_ref().unwrap(), BodyType::TwoLegs);
    assert_eq!(
        ch.clips[0], fresh[0],
        "an unchanged starter clip is made again"
    );
    assert_eq!(ch.clips[1], changed, "a changed clip is kept as it is");
    assert_eq!(ch.clips.len(), fresh.len());
}

#[test]
fn a_click_on_a_dot_under_a_handle_picks_that_dot() {
    let mut a = with_markers("click_under");
    let (ctx, rect) = start(&mut a);
    let m = shown(&a);
    let screen = a.model_screen(rect, aspect(rect));
    // A picked dot whose handles lie over another dot, as a knee's X arrow
    // lies over the other knee.
    let ids: Vec<MarkerId> = m.handles().into_iter().map(|(id, _, _)| id).collect();
    let (picked, under) = ids
        .iter()
        .find_map(|&p| {
            a.chars.selected_marker = Some(p);
            ids.iter()
                .copied()
                .filter(|&o| o != p)
                .find(|&o| {
                    let at = on_screen(&a, rect, &m, o);
                    at.distance(on_screen(&a, rect, &m, p)) > 20.0
                        && a.marker_gizmo_hit(&screen, aspect(rect), at).is_some()
                })
                .map(|o| (p, o))
        })
        .expect("some dot lies under another's handles");
    a.chars.selected_marker = Some(picked);
    let at = on_screen(&a, rect, &m, under);
    click(&ctx, &mut a, at);
    assert_eq!(a.chars.selected_marker, Some(under));
    assert_eq!(shown(&a), m, "a click moves nothing");
}
