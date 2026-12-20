//! Show me how, done end to end by the app tester: build the problem, press
//! Show me how, then at every step press exactly what the outline sits on,
//! and check that the step ticked. If a control moves or is renamed without
//! the walk following it, the outline isn't found and this fails.

use super::fixes::{self, FIXES, TAKE_ME_BACK};
use super::{Sign, Spot};
use crate::app::EditorApp;
use crate::layout::Mode;
use crate::monkey::{Harness, Step as Press, Widget};
use tf_graph::{InPin, OutPin};
use tf_logic::Op;
use tf_ui::IssueKind;

fn harness(name: &str) -> Harness<EditorApp> {
    let dir = std::env::temp_dir().join(format!("tf_fix_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Harness::<EditorApp>::new(&dir)
}

fn wait(h: &mut Harness<EditorApp>, frames: u32) {
    h.step(&Press::Wait(frames));
}

fn press(h: &mut Harness<EditorApp>, line: &str) {
    let p: Press = line.parse().unwrap();
    assert!(h.step(&p), "can't find {line}");
}

/// The control the outline sits on: the one whose middle is inside the
/// outline and whose size is nearest to it.
fn outlined(h: &Harness<EditorApp>, want: Spot) -> Widget {
    let Some((spot, r)) = h.app.spot_seen else {
        panic!(
            "no outline on screen; the step wants {:?}. Bottom bar: {}",
            h.app.spot_now(),
            h.app.message
        );
    };
    assert_eq!(spot, want, "the outline is on the wrong thing");
    h.seen()
        .iter()
        .filter_map(|s| s.rect.map(|wr| (s, wr)))
        .filter(|(_, wr)| r.expand(2.0).contains(wr.center()))
        .min_by(|(_, a), (_, b)| {
            let d = |x: &eframe::egui::Rect| (x.area() - r.area()).abs();
            d(a).total_cmp(&d(b))
        })
        .map(|(s, _)| s.widget.clone())
        .unwrap_or_else(|| panic!("nothing pressable under the outline on {want:?}"))
}

fn press_outlined(h: &mut Harness<EditorApp>, want: Spot) {
    let w = outlined(h, want);
    assert!(h.step(&Press::Click(w.clone())), "couldn't press {w}");
    wait(h, 3);
}

fn step_now(h: &Harness<EditorApp>) -> Option<usize> {
    h.app.guide.as_ref().map(|g| g.step)
}

/// The owner's case: the HUD shows {Score} and a Health bar, and no rules
/// set either.
#[test]
fn show_me_how_walks_from_the_hud_to_a_set_variable_box_and_back() {
    let mut h = harness("score");
    h.app.set_mode(Mode::GameUi);
    assert!(h.app.game_ui.add_ready("HUD"));
    h.app.flush_game_ui_edits();
    let score = h.app.game_ui.doc.screens[0].clone();
    let score = tf_ui::model::walk(&score.elements)
        .into_iter()
        .find(|e| e.name == "Score")
        .map(|e| e.id);
    h.app.game_ui.picked = score;
    wait(&mut h, 3);
    press(&mut h, r#"click DisclosureTriangle "Things to check: 2""#);
    press(&mut h, r#"click Button "Show me how""#);
    wait(&mut h, 3);
    let g = h.app.guide.as_ref().expect("a walk is running");
    assert_eq!(g.id, fixes::VARIABLE.id);
    assert_eq!(h.app.guide_word("name"), "Score");

    // 1. Open Logic: the Logic tab is outlined.
    press_outlined(&mut h, Spot::ModeTab(Mode::Logic));
    assert_eq!(h.app.mode, Mode::Logic);
    assert_eq!(step_now(&h), Some(1), "Open Logic didn't tick");

    // 2. Add a behaviour.
    press_outlined(&mut h, Spot::Named("logic.add_behaviour"));
    assert_eq!(step_now(&h), Some(2), "Add a behaviour didn't tick");

    // 3. Set variable, in Variables, which opened by itself.
    press_outlined(&mut h, Spot::Named("logic.add.set_variable"));
    // 4. A new box is already called score (names ignore capitals), so
    // Name it Score ticks by itself.
    wait(&mut h, 2);
    assert_eq!(
        step_now(&h),
        Some(4),
        "Add a Set variable box and Name it Score didn't tick"
    );
    let tag = h.app.spot_now().map(|(_, t)| t);
    assert_eq!(tag.as_deref(), Some("Drag from Then to Go"));

    // 5. The link: what the canvas does when a pin is dragged.
    wait(&mut h, 2);
    assert!(
        matches!(h.app.spot_seen, Some((Spot::Named("logic.link"), _))),
        "the Set variable box isn't outlined"
    );
    let b = h.app.logic.current_mut().unwrap();
    let start = b
        .graph
        .nodes()
        .iter()
        .find(|n| n.kind.op == Op::PlayStarts)
        .unwrap()
        .id;
    let set = b
        .graph
        .nodes()
        .iter()
        .find(|n| n.kind.op == Op::SetVariable)
        .unwrap()
        .id;
    b.graph
        .connect(
            OutPin {
                node: start,
                pin: 0,
            },
            InPin { node: set, pin: 0 },
        )
        .unwrap();
    h.app.logic.label("Linked");
    wait(&mut h, 4);
    assert_eq!(step_now(&h), Some(5), "Link it didn't tick");

    // 6. Take me back.
    press_outlined(&mut h, Spot::Named(TAKE_ME_BACK));
    wait(&mut h, 3);
    assert_eq!(h.app.mode, Mode::GameUi);
    assert_eq!(h.app.game_ui.picked, score);
    assert!(h.app.guide.is_none(), "the walk should be finished");
    assert!(
        h.app.message.contains("1 thing left to check"),
        "{}",
        h.app.message
    );
    // Health is the one left. Its walk needs the name typed.
    let left = h.app.game_ui_issues();
    assert_eq!(left.len(), 1);
    assert!(matches!(&left[0].kind, IssueKind::NoVariable { name, bar: true } if name == "Health"));
    press(&mut h, r#"click Button "Show me how""#);
    wait(&mut h, 3);
    press_outlined(&mut h, Spot::ModeTab(Mode::Logic));
    // Rules 1 is open, so Add a behaviour ticks by itself.
    assert_eq!(
        step_now(&h),
        Some(2),
        "Add a behaviour should tick by itself"
    );
    press_outlined(&mut h, Spot::Named("logic.add.set_variable"));
    assert_eq!(step_now(&h), Some(3));
    // The outline is on the Variable list. Health isn't a variable yet, so
    // New variable..., then type it.
    press_outlined(&mut h, Spot::Named("logic.box_name"));
    press(&mut h, r#"click Button "New variable...""#);
    wait(&mut h, 3);
    let typed = h
        .seen()
        .iter()
        .find(|s| s.text && s.widget.label.starts_with("Variable name"))
        .map(|s| s.widget.clone())
        .expect("a box to type the new variable's name");
    assert!(h.step(&Press::Type(typed, "Health".into())));
    wait(&mut h, 4);
    assert_eq!(step_now(&h), Some(4), "Name it Health didn't tick");
}

/// A blank screen with one of each thing that can go wrong, and the walk
/// each starts.
fn problems(h: &mut Harness<EditorApp>) {
    h.app.set_mode(Mode::GameUi);
    h.app.game_ui.add_blank();
    for kind in ["Text", "Button", "Button", "Bar"] {
        h.app.game_ui.picked = None;
        h.app.game_ui.add(kind);
    }
    // Text too small and with nothing behind it, two buttons of one name,
    // and a bar that names no value.
    let s = h.app.game_ui.current_mut().unwrap();
    let mut buttons = 0;
    for e in &mut s.elements {
        match &mut e.kind {
            tf_ui::Kind::Text(t) => {
                t.style.size = 8.0;
                t.style.outline = false;
                t.style.shadow = false;
                if let tf_ui::model::Overflow::Shrink { smallest } = &mut t.style.overflow {
                    *smallest = 6.0;
                }
            }
            tf_ui::Kind::Button(_) => {
                buttons += 1;
                if buttons == 2 {
                    e.name = "Button".into();
                }
            }
            tf_ui::Kind::Bar(b) => b.value.clear(),
            _ => {}
        }
    }
    h.app.flush_game_ui_edits();
    wait(h, 3);
}

/// Every check on the problem screen gets a walk, and every step of it shows
/// its outline on screen when it is the current step.
#[test]
fn every_check_starts_its_walk_and_every_step_is_outlined() {
    let mut h = harness("every");
    problems(&mut h);
    let issues = h.app.game_ui_issues();
    let mut kinds: Vec<_> = issues.iter().map(|i| fixes::for_kind(&i.kind).id).collect();
    kinds.sort();
    kinds.dedup();
    assert!(
        kinds.len() >= 6,
        "the problem screen should give several kinds: {kinds:?}"
    );
    for issue in issues {
        let def = fixes::for_kind(&issue.kind);
        // Start it as the button does, from Menus and HUD.
        h.app.guide = None;
        h.app.set_mode(Mode::GameUi);
        wait(&mut h, 2);
        h.run_with_ctx(|app, ctx| app.show_me_how(ctx, &issue));
        wait(&mut h, 4);
        let g = h
            .app
            .guide
            .clone()
            .unwrap_or_else(|| panic!("{}: no walk", def.id));
        assert_eq!(g.id, def.id);
        // Steps that were already done ticked; the current one is outlined.
        let step = g.step;
        let want = h.app.spot_now();
        assert!(
            want.is_some(),
            "{} step {}: nothing to outline",
            def.id,
            step + 1
        );
        assert!(
            h.app.spot_seen.is_some(),
            "{} step {} ({:?}): the outline found nothing on screen. {}",
            def.id,
            step + 1,
            want,
            issue.message
        );
    }
}

/// Fixing an element's check with the outlined control finishes the walk.
#[test]
fn a_button_that_does_nothing_gets_an_action_from_the_outlined_button() {
    let mut h = harness("button");
    problems(&mut h);
    let issue = h
        .app
        .game_ui_issues()
        .into_iter()
        .find(|i| i.kind == IssueKind::DoesNothing)
        .expect("a button that does nothing");
    h.run_with_ctx(|app, ctx| app.show_me_how(ctx, &issue));
    wait(&mut h, 4);
    assert_eq!(
        step_now(&h),
        Some(1),
        "Pick it should tick: Show me how picked it"
    );
    press_outlined(&mut h, Spot::Named("game_ui.add_action"));
    wait(&mut h, 4);
    assert!(
        h.app.guide.is_none(),
        "the walk should finish when the check goes"
    );
}

#[test]
fn walks_are_short_and_plain() {
    let mut ids = std::collections::BTreeSet::new();
    for def in FIXES {
        assert!(ids.insert(def.id), "{} is used twice", def.id);
        assert!(
            super::ALL.iter().all(|g| g.id != def.id),
            "{} is also a guide",
            def.id
        );
        assert!((1..=6).contains(&def.steps.len()), "{}", def.id);
        for s in def.steps {
            let words = s.how.split_whitespace().count();
            assert!(words <= 45, "{} / {}: {words} words", def.id, s.name);
            assert!(
                !matches!(s.sign, Sign::You),
                "{} / {}: a walk's steps tick by themselves",
                def.id,
                s.name
            );
            assert!(
                s.place.is_some_and(|p| p.point.is_some()) || matches!(s.sign, Sign::Mode(_)),
                "{} / {}: every step outlines something",
                def.id,
                s.name
            );
        }
    }
}

#[test]
fn a_walk_is_not_kept_in_where_you_left_off() {
    let mut h = harness("left_off");
    problems(&mut h);
    let issue = h.app.game_ui_issues().remove(0);
    h.run_with_ctx(|app, ctx| app.show_me_how(ctx, &issue));
    assert!(h.app.guide.is_some());
    assert!(h.app.left_off_now().guide.is_none());
}

#[test]
fn the_outline_follows_the_setting() {
    let mut h = harness("setting");
    h.app.start_guide(&super::list::GAME_UI);
    wait(&mut h, 3);
    assert!(matches!(
        h.app.spot_seen,
        Some((Spot::ModeTab(Mode::GameUi), _))
    ));
    h.app.settings.outline_next = false;
    wait(&mut h, 2);
    assert!(h.app.spot_seen.is_none());
}
