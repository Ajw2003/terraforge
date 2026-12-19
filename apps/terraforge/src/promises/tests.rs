//! The promise tests: every promise is kept, every control on screen has a
//! promise, and the settings Play gets are the ones the Inspector shows.

use super::stage::{Owner, Stage, cube};
use super::{Keep, Promise, all};
use std::collections::BTreeSet;

/// Run every promise's check, a few at a time, and report the broken ones
/// by name, with what it says and what happened instead.
///
/// `PROMISES=Moves cargo test -p terraforge promises` runs only the
/// promises whose name has "Moves" in it.
#[test]
fn every_promise_is_kept() {
    let filter = std::env::var("PROMISES").unwrap_or_default();
    let promises: Vec<Promise> = all()
        .into_iter()
        .filter(|p| filter.is_empty() || p.name().contains(&filter) || p.says.contains(&filter))
        .collect();
    let checks: Vec<(usize, &Promise)> = promises
        .iter()
        .enumerate()
        .filter(|(_, p)| !matches!(p.keep, Keep::NotYet(_)))
        .collect();
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .min(8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((n, p)) = checks.get(i) else { break };
                    let f = match &p.keep {
                        Keep::Check(f) | Keep::KnownBroken(f, _) => f,
                        Keep::NotYet(_) => continue,
                    };
                    let t = std::time::Instant::now();
                    let r = crate::monkey::catch(f).and_then(|r| r);
                    results.lock().unwrap().push((*n, r, t.elapsed()));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.0);
    let mut broken = Vec::new();
    let mut known = Vec::new();
    for (n, r, took) in &results {
        let p = &promises[*n];
        match (r, &p.keep) {
            (Ok(()), Keep::KnownBroken(..)) => {
                println!("FIXED    {}", p.name());
                broken.push(format!(
                    "{}\n    is listed as known to be broken, but it is kept now: \
                     change its KnownBroken to Check so it stays kept",
                    p.name()
                ));
            }
            (Ok(()), _) => println!("kept     {} ({:.1} s)", p.name(), took.as_secs_f32()),
            (Err(why), Keep::KnownBroken(_, what)) => {
                println!("known    {}", p.name());
                known.push(format!(
                    "{}\n    it says: {}\n    known: {}\n    today: {}",
                    p.name(),
                    p.says,
                    what,
                    why
                ));
            }
            (Err(why), _) => {
                println!("BROKEN   {}", p.name());
                broken.push(format!(
                    "{}\n    it says: {}\n    but: {}",
                    p.name(),
                    p.says,
                    why
                ));
            }
        }
    }
    let not_yet: Vec<String> = promises
        .iter()
        .filter_map(|p| match p.keep {
            Keep::NotYet(why) => Some(format!(
                "{}\n    it says: {}\n    not yet: {}",
                p.name(),
                p.says,
                why
            )),
            Keep::Check(_) | Keep::KnownBroken(..) => None,
        })
        .collect();
    if !known.is_empty() {
        println!(
            "\n{} promise(s) are known to be broken (each needs its own fix):\n\n{}\n",
            known.len(),
            known.join("\n\n")
        );
    }
    if !not_yet.is_empty() {
        println!(
            "\n{} setting(s) say something Play doesn't do yet:\n\n{}\n",
            not_yet.len(),
            not_yet.join("\n\n")
        );
    }
    println!(
        "{} promises kept, {} broken, {} known to be broken, {} not done in Play yet.",
        results.len() - broken.len() - known.len(),
        broken.len(),
        known.len(),
        not_yet.len()
    );
    assert!(
        broken.is_empty(),
        "\n{} promise(s) broken: a setting doesn't do what it says in Play.\n\n{}\n\n\
         Fix the code, or if the setting really changed, change its words and its promise \
         together (apps/terraforge/src/promises/, docs/PROMISES.md).\n",
        broken.len(),
        broken.join("\n\n")
    );
}

/// The words of every control on screen now.
fn labels(s: &Stage) -> BTreeSet<String> {
    s.h.seen()
        .iter()
        .filter(|w| !w.widget.label.is_empty())
        .map(|w| w.widget.label.clone())
        .collect()
}

/// Controls of the Physics section for an owner: what is on screen with the
/// section open and not with it shut, after trying every button in it once
/// (some rows only show for some choices, such as Weight for Pushed by
/// physics).
fn physics_controls(owner: Owner) -> BTreeSet<String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(8.0);
    let p = s.add(owner, cube(), at, 0.0);
    s.pick(&p);
    let shut = labels(&s);
    s.open_physics().expect("a Physics section");
    let mut found: BTreeSet<String> = labels(&s).difference(&shut).cloned().collect();
    let mut tried = BTreeSet::new();
    while let Some(next) = found
        .iter()
        .find(|l| {
            !tried.contains(*l)
                && s.find(l)
                    .iter()
                    .any(|w| w.click && w.widget.role == "Button")
        })
        .cloned()
    {
        tried.insert(next.clone());
        let _ = s.click(&next);
        found.extend(labels(&s).difference(&shut).cloned());
    }
    found
}

/// Every control in a promised place has a promise, so a new setting can't
/// be added without one. The failure names the control and where to add it.
#[test]
fn every_control_has_a_promise() {
    let promised: BTreeSet<&str> = all().iter().map(|p| p.control).collect();
    let mut missing = Vec::new();
    for owner in Owner::ALL {
        for label in physics_controls(owner) {
            if !promised.contains(label.as_str()) {
                missing.push(format!(
                    "Inspector > Physics on {}: \"{label}\" (add it in promises/physics.rs)",
                    owner.words()
                ));
            }
        }
    }
    // How you play, in the top bar.
    let mut s = Stage::new();
    let combo =
        s.h.seen()
            .iter()
            .find(|w| w.widget.label.starts_with("How you play"))
            .map(|w| w.widget.label.clone())
            .expect("the How you play list");
    let shut = labels(&s);
    s.click(&combo).unwrap();
    for label in labels(&s).difference(&shut) {
        if !promised.contains(label.as_str()) {
            missing.push(format!(
                "Top bar > How you play: \"{label}\" (add it in promises/play.rs)"
            ));
        }
    }
    // The strip while playing, paused and not.
    let mut s = Stage::new();
    s.start_player(1.7);
    let before = labels(&s);
    s.play().unwrap();
    let mut strip: BTreeSet<String> = labels(&s).difference(&before).cloned().collect();
    s.click("Pause").unwrap();
    strip.extend(labels(&s).difference(&before).cloned());
    for label in strip {
        if !promised.contains(label.as_str()) {
            missing.push(format!(
                "Play strip: \"{label}\" (add it in promises/play.rs)"
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "\nThese controls have no promise, so nothing checks that they do what they say \
         in Play:\n\n  {}\n\nEach control needs a promise that plays the game and \
         checks it (docs/PROMISES.md).\n",
        missing.join("\n  ")
    );
}

/// Every Logic box in the box list has a promise. (`check` in logic.rs is an
/// exhaustive match, so a new box doesn't build without one; this checks the
/// list on screen says the same.)
#[test]
fn every_logic_box_has_a_promise() {
    let promised: BTreeSet<&str> = all().iter().map(|p| p.control).collect();
    let missing: Vec<&str> = tf_logic::Op::ALL
        .iter()
        .map(|op| op.word().title)
        .filter(|t| !promised.contains(t))
        .collect();
    assert!(
        missing.is_empty(),
        "Logic boxes with no promise: {missing:?}"
    );
}
