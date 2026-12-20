use super::paths::PATHS;
use super::*;
use crate::layout::Mode;
use std::collections::HashSet;

#[test]
fn steps_are_marked_done_now_and_next() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    assert!(g.next());
    assert_eq!(g.state_of(0), StepState::Done);
    assert_eq!(g.state_of(1), StepState::Current);
    assert_eq!(g.state_of(2), StepState::Next);
    g.seen.push(1);
    assert!(g.next());
    assert_eq!(g.state_of(1), StepState::Seen);
}

#[test]
fn next_stops_at_the_last_step() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    let last = NEW_TERRAIN.steps.len() - 1;
    for _ in 0..last {
        assert!(g.next());
    }
    assert!(g.is_last_step());
    assert!(!g.next());
    assert_eq!(g.step, last);
}

#[test]
fn back_never_goes_below_the_first_step_and_holds_the_step() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    g.back();
    assert_eq!(g.step, 0);
    assert!(g.held);
    assert!(g.next());
    assert!(!g.held);
}

#[test]
fn unknown_guide_is_not_found() {
    assert!(find("no_such_guide").is_none());
    assert!(find("new_terrain").is_some());
}

/// A "where you left off" note from before guides had paths still loads.
#[test]
fn an_old_left_off_guide_still_loads() {
    let g: RunningGuide = serde_json::from_str(r#"{"id":"biomes","step":2}"#).unwrap();
    assert_eq!(g.step, 2);
    assert_eq!(g.path, None);
    assert!(g.seen.is_empty());
}

#[test]
fn ids_are_unique_and_every_guide_is_listed_once() {
    let mut ids = HashSet::new();
    for g in ALL {
        assert!(ids.insert(g.id), "two guides are called {}", g.id);
    }
}

/// Short guides fit in the Guide panel without scrolling, and short
/// steps are quick to read.
#[test]
fn guides_and_steps_are_short() {
    for g in ALL {
        let n = g.steps.len();
        assert!(
            (3..=6).contains(&n),
            "{} has {n} steps; a guide has 3 to 6",
            g.title
        );
        for s in g.steps {
            let words = s.how.split_whitespace().count();
            assert!(
                words <= 45,
                "\"{}\" in {} has {words} words; keep a step to 45",
                s.name,
                g.title
            );
            assert!(
                s.name.split_whitespace().count() <= 7,
                "{}: name too long",
                s.name
            );
        }
    }
}

/// Most steps tick by themselves: at most two per guide wait for Next step.
#[test]
fn most_steps_tick_by_themselves() {
    for g in ALL {
        let manual = g
            .steps
            .iter()
            .filter(|s| matches!(s.sign, Sign::You))
            .count();
        assert!(
            manual <= 2,
            "{} has {manual} steps TerraForge can't see; find a sign for some",
            g.title
        );
    }
}

/// A Show me where place uses a tool its mode has.
#[test]
fn places_name_a_tool_of_their_mode() {
    for g in ALL {
        for s in g.steps {
            if let Some(Place {
                mode,
                tool: Some(tool),
                ..
            }) = s.place
            {
                assert!(
                    mode.tools().contains(&tool),
                    "{} / {}: {} mode has no {}",
                    g.title,
                    s.name,
                    mode.label(),
                    tool.label()
                );
            }
            if let Sign::Tool(t) = s.sign {
                assert!(
                    s.place.is_some_and(|p| p.tool == Some(t)),
                    "{} / {}: a tool step shows where its tool is",
                    g.title,
                    s.name
                );
            }
        }
    }
}

/// Features still being built. Each gets its guide when it lands; until
/// then it is listed here with its issue.
const WAITING: &[(&str, &str)] = &[];

/// Every mode and every tool is in a guide: named by a step's place or
/// sign, or in the words of a step. A new mode or tool fails this until it
/// has a guide, or a line in WAITING.
#[test]
fn every_mode_and_tool_is_in_a_guide() {
    let mut missing = Vec::new();
    let waiting = |name: &str| WAITING.iter().any(|(n, _)| *n == name);
    let steps = || ALL.into_iter().flat_map(|g| g.steps.iter());
    for mode in Mode::ALL {
        let covered = steps().any(|s| {
            s.place.is_some_and(|p| p.mode == mode) || matches!(s.sign, Sign::Mode(m) if m == mode)
        });
        if !covered && !waiting(mode.label()) {
            missing.push(format!("mode {}", mode.label()));
        }
        for &tool in mode.tools() {
            if tool == crate::app::Tool::Look {
                continue;
            }
            let covered = steps().any(|s| {
                s.place.is_some_and(|p| p.tool == Some(tool))
                    || matches!(s.sign, Sign::Tool(t) if t == tool)
                    || s.how.contains(tool.label())
            });
            if !covered && !waiting(tool.label()) {
                missing.push(format!("tool {} in {}", tool.label(), mode.label()));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "no guide covers: {missing:?}");
}

#[test]
fn paths_are_short_and_name_real_guides() {
    let mut ids = HashSet::new();
    for p in PATHS {
        assert!(ids.insert(p.id));
        assert!((2..=6).contains(&p.guides.len()), "{}", p.title);
        for g in p.guides {
            assert!(
                find(g.id).is_some(),
                "{} names {}, which is not in ALL",
                p.title,
                g.id
            );
        }
        assert!(paths::find(p.id).is_some());
    }
}
