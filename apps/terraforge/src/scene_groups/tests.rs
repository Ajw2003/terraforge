use super::*;
use crate::app::EditorApp;
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::settings::Settings;
use crate::things::Thing;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_core::glam::Vec3;
use tf_model::Primitive;
use tf_terrain::Heightmap;

const M1: Member = Member::Model(1);
const M2: Member = Member::Model(2);
const M3: Member = Member::Model(3);
const O1: Member = Member::Object(1);

fn all(_: Member) -> bool {
    true
}

// ---- The data, without the editor ---------------------------------------

#[test]
fn make_and_ungroup_keep_the_order() {
    let mut g = Groups::default();
    let a = g.make(&[M1, M2], "Balls").unwrap();
    assert_eq!(g.top, vec![a]);
    assert_eq!(g.get(a).unwrap().members, vec![M1, M2]);
    assert_eq!(g.holder(M2), Some(a));
    g.ungroup(a).unwrap();
    assert!(g.is_empty() && g.top.is_empty());
    assert!(!g.is_grouped(M1), "things at the top are in no group");
}

#[test]
fn a_group_made_inside_a_group_takes_the_first_members_place() {
    let mut g = Groups::default();
    let outer = g.make(&[M1, M2, M3, O1], "Outer").unwrap();
    let inner = g.make(&[O1, M2], "Inner").unwrap();
    assert_eq!(
        g.get(outer).unwrap().members,
        vec![M1, Member::Group(inner), M3],
        "the new group sits where M2 (the earlier of the two) was"
    );
    assert_eq!(g.get(inner).unwrap().members, vec![O1, M2]);
    assert_eq!(g.depth(inner), 2);
    // Ungrouping the inner one puts its things back in its place.
    g.ungroup(inner).unwrap();
    assert_eq!(g.get(outer).unwrap().members, vec![M1, O1, M2, M3]);
}

#[test]
fn grouping_a_group_and_its_own_things_keeps_just_the_group() {
    let mut g = Groups::default();
    let a = g.make(&[M1, M2], "A").unwrap();
    let b = g.make(&[Member::Group(a), M1, M3], "B").unwrap();
    assert_eq!(g.get(b).unwrap().members, vec![Member::Group(a), M3]);
    assert_eq!(g.get(a).unwrap().members, vec![M1, M2]);
    assert_eq!(g.top, vec![b]);
}

#[test]
fn a_group_cannot_go_inside_itself() {
    let mut g = Groups::default();
    let a = g.make(&[M1], "A").unwrap();
    let b = g.make(&[Member::Group(a)], "B").unwrap();
    let before = g.clone();
    assert!(g.move_to(&[Member::Group(b)], Target::Into(a)).is_err());
    assert!(g.move_to(&[Member::Group(b)], Target::Into(b)).is_err());
    assert_eq!(g, before, "a refused drop changes nothing");
}

#[test]
fn groups_go_eight_deep_at_most() {
    let mut g = Groups::default();
    let mut inner = g.make(&[M1], "1").unwrap();
    for i in 2..=MAX_DEPTH {
        inner = g.make(&[Member::Group(inner)], &i.to_string()).unwrap();
    }
    assert_eq!(g.height(inner), MAX_DEPTH);
    assert_eq!(
        g.make(&[Member::Group(inner)], "too deep").unwrap_err(),
        GROUP_DEPTH_NOTE
    );
    let other = g.make(&[M2], "other").unwrap();
    assert!(
        g.move_to(&[Member::Group(inner)], Target::Into(other))
            .is_err()
    );
}

#[test]
fn moving_rows_in_out_and_between() {
    let mut g = Groups::default();
    let a = g.make(&[M1, M2, M3], "A").unwrap();
    let b = g.make(&[], "B").unwrap();
    // Down within A: M1 to after M3.
    g.move_to(
        &[M1],
        Target::At {
            parent: Some(a),
            index: 3,
        },
    )
    .unwrap();
    assert_eq!(g.get(a).unwrap().members, vec![M2, M3, M1]);
    // Into B, then out of every group.
    g.move_to(&[M2, M3], Target::Into(b)).unwrap();
    assert_eq!(g.get(b).unwrap().members, vec![M2, M3]);
    g.move_to(&[M3], Target::Loose).unwrap();
    assert!(!g.is_grouped(M3));
    // A thing dropped between top groups is in no group.
    g.move_to(
        &[M2],
        Target::At {
            parent: None,
            index: 0,
        },
    )
    .unwrap();
    assert!(!g.is_grouped(M2));
    // Groups can be put in order at the top, and inside each other.
    g.move_to(
        &[Member::Group(b)],
        Target::At {
            parent: None,
            index: 0,
        },
    )
    .unwrap();
    assert_eq!(g.top, vec![b, a]);
    g.move_to(&[Member::Group(b)], Target::Into(a)).unwrap();
    assert_eq!(g.top, vec![a]);
    assert_eq!(g.get(a).unwrap().members, vec![M1, Member::Group(b)]);
}

#[test]
fn hiding_a_group_keeps_each_things_own_state() {
    let mut g = Groups::default();
    let inner = g.make(&[M1], "Inner").unwrap();
    let outer = g.make(&[Member::Group(inner), M2], "Outer").unwrap();
    assert!(g.shows(M1) && g.shows(M2) && g.shows(M3));
    g.set_shown(outer, false).unwrap();
    assert!(!g.shows(M1) && !g.shows(M2) && g.shows(M3));
    assert_eq!(
        g.hidden_ids(|m| match m {
            Member::Model(id) => Some(id),
            _ => None,
        }),
        [1, 2].into()
    );
    g.set_shown(inner, false).unwrap();
    g.set_shown(outer, true).unwrap();
    assert!(!g.shows(M1), "the inner group is still hidden");
    assert!(g.shows(M2));
}

#[test]
fn deleted_things_leave_and_emptied_groups_go() {
    let mut g = Groups::default();
    let a = g.make(&[M1, M2], "A").unwrap();
    let empty = g.make(&[], "Made empty").unwrap();
    let gone = |m: Member| m != M1 && m != M2;
    assert!(!g.is_listed(a, &gone));
    assert!(
        g.is_listed(empty, &gone),
        "a group made empty on purpose stays"
    );
    assert!(g.prune(&gone));
    assert!(g.get(a).is_none());
    assert!(g.get(empty).is_some());
    assert!(!g.prune(&gone), "nothing more to clear");
}

#[test]
fn names_come_from_what_the_group_holds() {
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        shared_start(&names(&[
            "Ball (even triangles) 3",
            "Ball (even triangles) 14"
        ])),
        Some("Ball (even triangles)".into())
    );
    assert_eq!(
        shared_start(&names(&["Ball 3", "Ball 4"])),
        Some("Ball".into())
    );
    assert_eq!(shared_start(&names(&["Rock", "Tree"])), None);
    assert_eq!(shared_start(&names(&["Rock"])), None);
    let mut g = Groups::default();
    assert_eq!(g.name_for(&names(&["Rock", "Tree"])), "Group 1");
    g.make(&[M1], "Group 1").unwrap();
    assert_eq!(g.name_for(&[]), "Group 2");
    g.make(&[M2], "Ball group").unwrap();
    assert_eq!(g.name_for(&names(&["Ball 1", "Ball 2"])), "Ball group 2");
}

#[test]
fn rows_list_groups_then_what_they_hold() {
    let mut g = Groups::default();
    let inner = g.make(&[M2], "Inner").unwrap();
    let outer = g.make(&[M1, Member::Group(inner)], "Outer").unwrap();
    let rows: Vec<(Member, usize)> = g
        .rows(&BTreeSet::new(), &all)
        .into_iter()
        .map(|(m, d, _)| (m, d))
        .collect();
    assert_eq!(
        rows,
        vec![
            (Member::Group(outer), 0),
            (M1, 1),
            (Member::Group(inner), 1),
            (M2, 2)
        ]
    );
    let shut: BTreeSet<u64> = [inner].into();
    assert_eq!(g.rows(&shut, &all).len(), 3, "a shut group takes one row");
}

#[test]
fn export_parents_come_before_the_groups_inside_them() {
    let mut g = Groups::default();
    let inner = g.make(&[M2, M3], "Back row").unwrap();
    g.make(&[M1, Member::Group(inner)], "Balls").unwrap();
    let things = [
        (M1, Vec3::new(0.0, 0.0, 0.0)),
        (M2, Vec3::new(2.0, 0.0, 0.0)),
        (M3, Vec3::new(4.0, 0.0, 0.0)),
    ];
    let (parents, of_thing) = g.export_tree(&things);
    assert_eq!(parents[0].0, "Balls");
    assert_eq!(parents[0].2, None);
    assert_eq!(parents[1].0, "Back row");
    assert_eq!(parents[1].2, Some(0));
    assert!((parents[0].1 - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5);
    assert!((parents[1].1 - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-5);
    assert_eq!(of_thing, vec![Some(0), Some(1), Some(1)]);
}

#[test]
fn a_drop_on_a_group_row_goes_in_and_beside_it_goes_next_to_it() {
    use eframe::egui::{Rect, pos2};
    let mut g = Groups::default();
    let a = g.make(&[M1], "A").unwrap();
    let row = |y: f32, member, parent| list::RowSpot {
        rect: Rect::from_min_max(pos2(0.0, y), pos2(200.0, y + 24.0)),
        member,
        parent,
    };
    let spots = [
        row(0.0, Member::Group(a), None),
        row(24.0, M1, Some(a)),
        row(48.0, M2, None),
    ];
    let at = |y: f32| list::drop_target(&g, &spots, None, pos2(50.0, y)).map(|t| t.0);
    assert_eq!(at(12.0), Some(Target::Into(a)));
    assert_eq!(
        at(2.0),
        Some(Target::At {
            parent: None,
            index: 0
        })
    );
    assert_eq!(
        at(22.0),
        Some(Target::At {
            parent: None,
            index: 1
        })
    );
    assert_eq!(
        at(28.0),
        Some(Target::At {
            parent: Some(a),
            index: 0
        })
    );
    assert_eq!(
        at(44.0),
        Some(Target::At {
            parent: Some(a),
            index: 1
        })
    );
    assert_eq!(at(60.0), Some(Target::Loose), "onto a thing in no group");
    assert_eq!(at(300.0), None);
}

// ---- In the editor ---------------------------------------------------------

fn editor(name: &str) -> EditorApp {
    let dir = temp_dir(name);
    let mut a = EditorApp::start(
        dir,
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    );
    a.set_mode(Mode::Model);
    a.terrain = Heightmap::flat(65, 65, 1.0);
    a
}

fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_groups_{}_{}_{}",
        name,
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Add `n` balls in a row; returns their ids.
fn balls(a: &mut EditorApp, n: usize) -> Vec<u64> {
    let ball = Primitive::presets()
        .into_iter()
        .find(|(name, _)| name.starts_with("Ball"))
        .unwrap()
        .1;
    (0..n)
        .map(|i| {
            a.add_shape("Ball", ball);
            let id = a.models.doc.active.unwrap();
            a.models.doc.list.get_mut(id).unwrap().transform.translation =
                Vec3::new(10.0 + i as f32 * 2.0, 1.0, 10.0);
            a.models.committed = a.models.doc.clone();
            a.models.touch();
            id
        })
        .collect()
}

fn place_tree(a: &mut EditorApp, x: f32) -> u64 {
    let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
    a.scatter.placements.extend([tf_scatter::Instance {
        id: 0,
        object: pine,
        x,
        z: 12.0,
        sink: 0.0,
        yaw: 0.0,
        follow_slope: 0.0,
        scale: 1.0,
    }])[0]
}

fn places(a: &EditorApp) -> Vec<Vec3> {
    a.models
        .doc
        .list
        .models
        .iter()
        .map(|m| m.transform.translation)
        .collect()
}

fn pick_models(a: &mut EditorApp, ids: &[u64]) {
    a.pick_thing(Some(Thing::Model(ids[0])), false, false);
    for id in &ids[1..] {
        a.pick_thing(Some(Thing::Model(*id)), true, false);
    }
}

#[test]
fn ctrl_g_groups_the_picked_things_in_one_step_and_moves_nothing() {
    let mut a = editor("ctrl_g");
    let ids = balls(&mut a, 3);
    let tree = place_tree(&mut a, 20.0);
    pick_models(&mut a, &ids);
    a.pick_thing(Some(Thing::Object(tree)), true, false);
    let before = places(&a);
    let lines = a.history.recent().count();
    a.group_picked();
    assert_eq!(a.history.recent().count(), lines + 1, "one History line");
    let line = a.history.recent().next().unwrap().to_string();
    assert!(
        line.starts_with("Grouped 3 models and 1 object as"),
        "{line}"
    );
    assert_eq!(places(&a), before, "grouping moves nothing");
    let g = a.models.doc.groups.top[0];
    assert_eq!(a.group_name(g), "Group 1");
    assert_eq!(a.picked_group(), Some(g));
    a.undo();
    assert!(a.models.doc.groups.is_empty());
}

#[test]
fn a_group_of_balls_is_named_after_them() {
    let mut a = editor("named");
    let ids = balls(&mut a, 2);
    pick_models(&mut a, &ids);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    assert_eq!(a.group_name(g), "Ball group");
}

#[test]
fn clicking_a_group_picks_everything_in_it() {
    let mut a = editor("pick");
    let ids = balls(&mut a, 4);
    let tree = place_tree(&mut a, 20.0);
    pick_models(&mut a, &ids[..2]);
    a.pick_thing(Some(Thing::Object(tree)), true, false);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.pick_thing(Some(Thing::Model(ids[3])), false, false);
    assert_eq!(a.picked_group(), None);
    a.pick_group(g, false);
    let picked = a.picked_things();
    assert_eq!(picked.len(), 3);
    assert!(picked.contains(&Thing::Object(tree)));
    assert!(!picked.contains(&Thing::Model(ids[3])));
    assert_eq!(a.picked_group(), Some(g));
    // Shift+click on one of them in the 3D view picks the group too.
    a.pick_thing(Some(Thing::Model(ids[3])), false, false);
    assert!(a.pick_group_of(Thing::Model(ids[0])));
    assert_eq!(a.picked_things().len(), 4, "added to what was picked");
    assert!(
        !a.pick_group_of(Thing::Model(ids[3])),
        "a thing in no group"
    );
}

#[test]
fn shift_click_climbs_to_the_group_around() {
    let mut a = editor("climb");
    let ids = balls(&mut a, 3);
    pick_models(&mut a, &ids[..2]);
    a.group_picked();
    let inner = a.models.doc.groups.top[0];
    a.pick_group(inner, false);
    a.pick_thing(Some(Thing::Model(ids[2])), true, false);
    a.group_picked();
    let outer = a.models.doc.groups.top[0];
    assert_ne!(inner, outer);
    a.pick_nothing();
    a.pick_group_of(Thing::Model(ids[0]));
    assert_eq!(a.picked_group(), Some(inner));
    a.pick_group_of(Thing::Model(ids[0]));
    assert_eq!(a.picked_group(), Some(outer));
    assert_eq!(a.picked_things().len(), 3);
}

#[test]
fn hiding_a_group_takes_its_things_out_of_the_view() {
    let mut a = editor("hide");
    let ids = balls(&mut a, 2);
    let tree = place_tree(&mut a, 20.0);
    pick_models(&mut a, &ids);
    a.pick_thing(Some(Thing::Object(tree)), true, false);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    assert_eq!(a.models.world_meshes().len(), 2);
    a.set_group_shown(g, false);
    assert!(a.models.world_meshes().is_empty());
    a.sync_group_hiding();
    assert!(a.scatter.hidden_by_groups.contains(&tree));
    assert!(
        a.models.doc.list.models.iter().all(|m| m.visible),
        "each model's own Shown is untouched"
    );
    a.undo();
    a.sync_group_hiding();
    assert_eq!(a.models.world_meshes().len(), 2);
    assert!(a.scatter.hidden_by_groups.is_empty());
}

#[test]
fn deleting_a_group_deletes_what_it_holds_and_undo_brings_it_back() {
    let mut a = editor("delete");
    let ids = balls(&mut a, 2);
    let other = balls(&mut a, 1);
    let tree = place_tree(&mut a, 20.0);
    pick_models(&mut a, &ids);
    a.pick_thing(Some(Thing::Object(tree)), true, false);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.delete_group(g);
    assert_eq!(a.models.doc.list.models.len(), 1);
    assert_eq!(a.models.doc.list.models[0].id, other[0]);
    assert!(a.scatter.placements.get(tree).is_none());
    assert!(a.models.doc.groups.is_empty());
    a.undo();
    assert_eq!(a.models.doc.list.models.len(), 3);
    assert!(a.scatter.placements.get(tree).is_some());
    assert_eq!(a.models.doc.groups.holder(Member::Object(tree)), Some(g));
}

#[test]
fn a_deleted_ball_leaves_its_group_and_comes_back_with_undo() {
    let mut a = editor("leave");
    let ids = balls(&mut a, 2);
    pick_models(&mut a, &ids);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.pick_thing(Some(Thing::Model(ids[0])), false, false);
    a.delete_models();
    let ex = a.existing_things();
    assert_eq!(a.models.doc.groups.things_in(g, &|m| ex.has(m)).len(), 1);
    a.undo();
    let ex = a.existing_things();
    assert_eq!(a.models.doc.groups.things_in(g, &|m| ex.has(m)).len(), 2);
}

#[test]
fn duplicating_a_group_is_one_step_with_a_new_group() {
    let mut a = editor("duplicate");
    let ids = balls(&mut a, 2);
    pick_models(&mut a, &ids);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    let lines = a.history.recent().count();
    a.duplicate_group(g);
    assert_eq!(a.history.recent().count(), lines + 1, "one History line");
    assert_eq!(
        a.history.recent().next(),
        Some("Duplicated Ball group as Ball group 2")
    );
    assert_eq!(a.models.doc.list.models.len(), 4);
    assert_eq!(a.models.doc.groups.top.len(), 2);
    let copy = a.models.doc.groups.top[1];
    assert_eq!(a.group_name(copy), "Ball group 2");
    assert_eq!(a.models.doc.groups.get(copy).unwrap().members.len(), 2);
    a.undo();
    assert_eq!(a.models.doc.list.models.len(), 2);
    assert_eq!(a.models.doc.groups.top, vec![g]);
}

#[test]
fn moving_rows_is_one_step_each() {
    let mut a = editor("drop");
    let ids = balls(&mut a, 3);
    pick_models(&mut a, &ids[..2]);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.move_group_rows(&[Member::Model(ids[2])], Target::Into(g));
    assert_eq!(a.history.recent().next(), Some("Put 1 model in Ball group"));
    assert_eq!(a.models.doc.groups.get(g).unwrap().members.len(), 3);
    a.move_group_rows(&[Member::Model(ids[0])], Target::Loose);
    assert!(!a.models.doc.groups.is_grouped(Member::Model(ids[0])));
    a.undo();
    assert!(a.models.doc.groups.is_grouped(Member::Model(ids[0])));
}

#[test]
fn groups_and_shut_groups_are_saved_with_the_scene() {
    let mut a = editor("save");
    let ids = balls(&mut a, 2);
    pick_models(&mut a, &ids);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.rename_group(g, "Balls");
    a.models.groups_view.shut.insert(g);
    let path = temp_dir("save_file").join("groups.tfscene");
    assert!(a.save_scene_to(&path));
    let mut b = editor("load");
    assert!(b.open_scene(&path));
    assert_eq!(b.models.doc.groups, a.models.doc.groups);
    assert_eq!(b.group_name(g), "Balls");
    assert!(b.models.groups_view.shut.contains(&g));
}

#[test]
fn a_scene_without_groups_opens_with_none() {
    let mut a = editor("none");
    balls(&mut a, 1);
    let path = temp_dir("none_file").join("plain.tfscene");
    assert!(a.save_scene_to(&path));
    let mut b = editor("none_load");
    assert!(b.open_scene(&path));
    assert!(b.models.doc.groups.is_empty());
}

// ---- Picking several rows ---------------------------------------------------

fn picked_models(a: &EditorApp) -> Vec<u64> {
    let mut v: Vec<u64> = a
        .picked_things()
        .into_iter()
        .filter_map(|t| match t {
            Thing::Model(id) => Some(id),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn ctrl_click_adds_a_row_and_a_second_ctrl_click_takes_it_out() {
    let mut a = editor("ctrl");
    let ids = balls(&mut a, 3);
    a.pick_row(Member::Model(ids[0]), Click::Only);
    a.pick_row(Member::Model(ids[2]), Click::Toggle);
    assert_eq!(picked_models(&a), vec![ids[0], ids[2]]);
    assert_eq!(
        a.active_thing(),
        Some(Thing::Model(ids[2])),
        "the one added shows in the Inspector"
    );
    a.pick_row(Member::Model(ids[0]), Click::Toggle);
    assert_eq!(picked_models(&a), vec![ids[2]]);
    a.undo();
    assert_eq!(
        picked_models(&a),
        vec![ids[0], ids[2]],
        "each click is one undo step"
    );
}

#[test]
fn shift_click_picks_the_run_of_rows_from_the_last_click() {
    let mut a = editor("range");
    let ids = balls(&mut a, 5);
    a.pick_row(Member::Model(ids[1]), Click::Only);
    a.pick_row(Member::Model(ids[3]), Click::Range);
    assert_eq!(picked_models(&a), ids[1..=3].to_vec());
    // The run starts at the row clicked last without Shift, up or down.
    a.pick_row(Member::Model(ids[0]), Click::Range);
    assert_eq!(picked_models(&a), ids[0..=1].to_vec());
    // Ctrl+click moves where the next run starts.
    a.pick_row(Member::Model(ids[4]), Click::Toggle);
    a.pick_row(Member::Model(ids[2]), Click::Range);
    assert_eq!(picked_models(&a), ids[2..=4].to_vec());
}

#[test]
fn a_run_of_rows_brings_what_a_group_row_holds() {
    let mut a = editor("range_group");
    let ids = balls(&mut a, 4);
    pick_models(&mut a, &ids[..2]);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.models.groups_view.shut.insert(g);
    // Rows: the group (shut), then ids[2], ids[3].
    assert_eq!(
        a.list_order(),
        vec![
            Member::Group(g),
            Member::Model(ids[2]),
            Member::Model(ids[3])
        ]
    );
    a.pick_row(Member::Group(g), Click::Only);
    a.pick_row(Member::Model(ids[2]), Click::Range);
    assert_eq!(picked_models(&a), ids[..3].to_vec());
}

#[test]
fn ctrl_click_on_a_group_row_adds_it_and_again_takes_it_out() {
    let mut a = editor("ctrl_group");
    let ids = balls(&mut a, 3);
    pick_models(&mut a, &ids[..2]);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.pick_row(Member::Model(ids[2]), Click::Only);
    a.pick_row(Member::Group(g), Click::Toggle);
    assert_eq!(picked_models(&a), ids.clone());
    a.pick_row(Member::Group(g), Click::Toggle);
    assert_eq!(picked_models(&a), vec![ids[2]]);
}

#[test]
fn ctrl_click_picks_one_thing_inside_a_group() {
    let mut a = editor("ctrl_in_group");
    let ids = balls(&mut a, 3);
    pick_models(&mut a, &ids[..2]);
    a.group_picked();
    a.pick_row(Member::Model(ids[2]), Click::Only);
    a.pick_row(Member::Model(ids[0]), Click::Toggle);
    assert_eq!(
        picked_models(&a),
        vec![ids[0], ids[2]],
        "not the whole group"
    );
}

// ---- Hiding with the eye ----------------------------------------------------

#[test]
fn the_eye_hides_a_model_while_editing_and_play_still_has_it() {
    let mut a = editor("eye_model");
    let ids = balls(&mut a, 2);
    a.set_thing_shown(Thing::Model(ids[0]), false);
    assert!(!a.thing_shown(Thing::Model(ids[0])));
    let drawn: Vec<u64> = a.models.world_meshes().iter().map(|(id, _)| *id).collect();
    assert_eq!(drawn, vec![ids[1]], "left out of the 3D view");
    assert_eq!(a.models.play_meshes().len(), 2, "Play still has it");
    a.undo();
    assert!(a.thing_shown(Thing::Model(ids[0])));
}

#[test]
fn the_eye_hides_a_placed_object_and_its_clicks() {
    let mut a = editor("eye_object");
    let tree = place_tree(&mut a, 20.0);
    let top = Vec3::new(20.0, 30.0, 12.0);
    assert!(
        a.object_or_character_hit(top, -Vec3::Y).is_some(),
        "the ray finds the tree"
    );
    a.set_thing_shown(Thing::Object(tree), false);
    a.sync_group_hiding();
    assert!(a.scatter.hidden_by_groups.contains(&tree));
    assert!(!a.thing_shown(Thing::Object(tree)));
    assert!(
        a.object_or_character_hit(top, -Vec3::Y).is_none(),
        "a hidden object can't be clicked"
    );
    a.set_thing_shown(Thing::Object(tree), true);
    a.sync_group_hiding();
    assert!(a.object_or_character_hit(top, -Vec3::Y).is_some());
}

#[test]
fn showing_a_group_leaves_things_hidden_on_their_own_hidden() {
    let mut a = editor("eye_both");
    let trees = [place_tree(&mut a, 20.0), place_tree(&mut a, 30.0)];
    a.pick_thing(Some(Thing::Object(trees[0])), false, false);
    a.pick_thing(Some(Thing::Object(trees[1])), true, false);
    a.group_picked();
    let g = a.models.doc.groups.top[0];
    a.set_thing_shown(Thing::Object(trees[0]), false);
    a.set_group_shown(g, false);
    a.set_group_shown(g, true);
    assert!(!a.thing_shown(Thing::Object(trees[0])));
    assert!(a.thing_shown(Thing::Object(trees[1])));
}

#[test]
fn h_hides_what_is_picked_and_alt_h_shows_everything() {
    let mut a = editor("h_key");
    let ids = balls(&mut a, 3);
    let tree = place_tree(&mut a, 20.0);
    pick_models(&mut a, &ids[..2]);
    a.pick_thing(Some(Thing::Object(tree)), true, false);
    a.hide_picked();
    assert!(!a.thing_shown(Thing::Model(ids[0])));
    assert!(!a.thing_shown(Thing::Object(tree)));
    assert!(a.thing_shown(Thing::Model(ids[2])));
    assert_eq!(a.history.recent().next(), Some("Hid 2 models and 1 object"));
    let g = {
        a.pick_row(Member::Model(ids[2]), Click::Only);
        a.group_picked();
        a.models.doc.groups.top[0]
    };
    a.set_group_shown(g, false);
    a.show_everything();
    for id in &ids {
        assert!(a.thing_shown(Thing::Model(*id)));
    }
    assert!(a.thing_shown(Thing::Object(tree)));
    a.undo();
    assert!(
        !a.thing_shown(Thing::Model(ids[2])),
        "one undo step brings it all back"
    );
}

#[test]
fn hidden_things_are_saved_with_the_scene() {
    let mut a = editor("eye_save");
    balls(&mut a, 1);
    let tree = place_tree(&mut a, 20.0);
    a.set_thing_shown(Thing::Object(tree), false);
    let path = temp_dir("eye_save_file").join("hidden.tfscene");
    assert!(a.save_scene_to(&path));
    let mut b = editor("eye_load");
    assert!(b.open_scene(&path));
    assert!(!b.thing_shown(Thing::Object(tree)));
}

#[test]
fn a_hidden_object_is_not_in_a_box_pick() {
    let mut a = editor("eye_box");
    let trees = [place_tree(&mut a, 20.0), place_tree(&mut a, 22.0)];
    a.set_thing_shown(Thing::Object(trees[0]), false);
    a.sync_group_hiding();
    a.camera.yaw = 0.0;
    a.camera.pitch = -1.2;
    a.camera.position = Vec3::new(21.0, 40.0, 30.0);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    a.box_pick(rect, rect, 800.0 / 600.0, false, false);
    let objects: Vec<Thing> = a
        .picked_things()
        .into_iter()
        .filter(|t| matches!(t, Thing::Object(_)))
        .collect();
    assert_eq!(objects, vec![Thing::Object(trees[1])]);
}
