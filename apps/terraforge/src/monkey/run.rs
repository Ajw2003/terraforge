//! Exploring: many runs of random steps, each from a fresh app, then
//! cutting a crashing run down to the fewest steps that still crash.

use super::rng::Rng;
use super::{Harness, Seen, Step, Target, Widget, catch};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long and how hard to look.
#[derive(Clone)]
pub struct Options {
    /// The same seed makes the same steps (see docs/TESTING.md).
    pub seed: u64,
    /// Stop after this many seconds of exploring.
    pub seconds: f64,
    /// Stop after this many runs, if sooner.
    pub max_runs: usize,
    /// Steps in each run before starting again from a fresh app.
    pub steps: usize,
    /// Seconds to spend cutting a crash down.
    pub shrink_seconds: f64,
    /// Where the app's files go while testing.
    pub dir: PathBuf,
    /// Print each step as it happens.
    pub verbose: bool,
    /// Kept up to date for the hang watchdog.
    pub watch: Option<Arc<Watch>>,
}

/// What the hang watchdog reads: when the current step started, and the
/// steps of this run so far.
#[derive(Default)]
pub struct Watch {
    pub state: Mutex<WatchState>,
}

#[derive(Default)]
pub struct WatchState {
    pub started: Option<Instant>,
    pub steps: Vec<String>,
}

impl Watch {
    fn begin_run(&self) {
        let mut s = self.state.lock().unwrap();
        s.steps.clear();
        s.started = Some(Instant::now());
    }

    fn begin_step(&self, step: &Step) {
        let mut s = self.state.lock().unwrap();
        s.steps.push(step.to_string());
        s.started = Some(Instant::now());
    }

    fn idle(&self) {
        self.state.lock().unwrap().started = None;
    }
}

/// A crash or a failed check, with the steps that led to it.
#[derive(Clone, Debug)]
pub struct Failure {
    pub seed: u64,
    pub message: String,
    /// Every step of the run that failed.
    pub steps: Vec<Step>,
    /// The fewest steps found that fail the same way.
    pub shrunk: Vec<Step>,
}

impl Failure {
    /// The shrunk steps as a file that the replay test and
    /// `MONKEY_REPLAY` read.
    pub fn repro_file(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "# Found by the app tester (MONKEY_SEED={}).\n",
            self.seed
        ));
        for line in self.message.lines() {
            s.push_str(&format!("# Failure: {line}\n"));
        }
        s.push_str("# Replay: MONKEY_REPLAY=<this file> cargo monkey\n");
        s.push_str("# Keep it as a test: put it in apps/terraforge/src/monkey/repros/\n");
        for step in &self.shrunk {
            s.push_str(&step.to_string());
            s.push('\n');
        }
        s
    }
}

/// What a session of exploring did.
#[derive(Default)]
pub struct Report {
    pub runs: usize,
    pub steps: usize,
    pub skipped: usize,
    pub frames: u64,
    pub seconds: f64,
    /// How often each control was pressed or set.
    pub pressed: HashMap<Widget, u32>,
    /// Runs that began from each starting state.
    pub starts: Vec<(String, usize)>,
    /// The slowest steps: (time, step).
    pub slowest: Vec<(Duration, String)>,
    pub failure: Option<Failure>,
}

impl Report {
    pub fn summary(&self, seed: u64) -> String {
        let mut s = format!(
            "App tester: {} runs, {} steps ({} skipped), {} frames in {:.0} s, seed {seed}.\n",
            self.runs, self.steps, self.skipped, self.frames, self.seconds
        );
        s.push_str(&format!(
            "Pressed or set {} different controls.\n",
            self.pressed.len()
        ));
        let starts: Vec<String> = self
            .starts
            .iter()
            .map(|(name, n)| format!("{name} ({n})"))
            .collect();
        s.push_str(&format!("Starting states: {}.\n", starts.join(", ")));
        if !self.slowest.is_empty() {
            s.push_str("Slowest steps:\n");
            for (d, step) in &self.slowest {
                s.push_str(&format!("  {:.2} s  {step}\n", d.as_secs_f64()));
            }
        }
        match &self.failure {
            None => s.push_str("No crashes and no failed checks.\n"),
            Some(f) => {
                s.push_str(&format!("FAILED: {}\n", f.message));
                s.push_str(&format!(
                    "The run had {} steps; these {} fail the same way:\n",
                    f.steps.len(),
                    f.shrunk.len()
                ));
                for (i, step) in f.shrunk.iter().enumerate() {
                    s.push_str(&format!("  {}. {step}\n", i + 1));
                }
            }
        }
        s
    }
}

/// Texts typed into text boxes: ordinary words, empty, very long, odd
/// letters and things that look like paths or numbers.
const TEXTS: &[&str] = &[
    "",
    "a",
    "New name",
    "   ",
    "0",
    "-1",
    "1e9",
    "NaN",
    "../up",
    "C:\\Windows",
    "a/b",
    "é ü 漢字 😀",
    "x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x",
];

/// Numbers tried in number boxes that have no lowest or highest value.
const NUMBERS: &[f64] = &[0.0, 1.0, -1.0, 0.5, 2.0, 10.0, 100.0, 1e4, -1e4, 1e9];

fn skipped<A: Target>(w: &Widget) -> bool {
    A::plan().skip.iter().any(|s| match s.strip_suffix('*') {
        Some(prefix) => w.label.starts_with(prefix),
        None => w.label == *s,
    })
}

/// Choose the next step from what is on screen. Controls pressed less
/// often so far are more likely, so runs spread over the whole app.
fn next_step<A: Target>(rng: &mut Rng, seen: &[Seen], pressed: &HashMap<Widget, u32>) -> Step {
    let plan = A::plan();
    let novelty = |w: &Widget| 1.0 / (1.0 + f64::from(*pressed.get(w).unwrap_or(&0)));
    let pick = |rng: &mut Rng, list: &[&Seen]| -> Option<Widget> {
        let weights: Vec<f64> = list.iter().map(|s| novelty(&s.widget)).collect();
        rng.weighted(&weights).map(|i| list[i].widget.clone())
    };
    let clicks: Vec<&Seen> = seen
        .iter()
        .filter(|s| s.click && !skipped::<A>(&s.widget))
        .collect();
    let numbers: Vec<&Seen> = seen
        .iter()
        .filter(|s| s.number.is_some() && !skipped::<A>(&s.widget))
        .collect();
    let texts: Vec<&Seen> = seen
        .iter()
        .filter(|s| s.text && !skipped::<A>(&s.widget))
        .collect();
    let kind = rng
        .weighted(&[0.59, 0.14, 0.04, 0.15, 0.03, 0.02, 0.03])
        .unwrap_or(0);
    match kind {
        1 if !numbers.is_empty() => {
            let i = rng
                .weighted(
                    &numbers
                        .iter()
                        .map(|s| novelty(&s.widget))
                        .collect::<Vec<_>>(),
                )
                .unwrap_or(0);
            let s = numbers[i];
            let v = match s.number {
                Some((Some(lo), Some(hi))) => match rng.below(5) {
                    0 => lo,
                    1 => hi,
                    2 => (lo + hi) / 2.0,
                    _ => lo + (hi - lo) * rng.unit(),
                },
                _ => *rng.pick(NUMBERS).unwrap(),
            };
            Step::Set(s.widget.clone(), v)
        }
        2 if !texts.is_empty() => {
            let w = pick(rng, &texts).unwrap();
            Step::Type(w, (*rng.pick(TEXTS).unwrap()).to_owned())
        }
        3 if !plan.keys.is_empty() => Step::Key((*rng.pick(plan.keys).unwrap()).to_owned()),
        4 => Step::Wait(1 + rng.below(90) as u32),
        5 if !plan.setups.is_empty() => Step::Setup(rng.pick(plan.setups).unwrap().name.into()),
        6 => {
            let targets: Vec<&Seen> = clicks
                .iter()
                .copied()
                .filter(|s| s.rect.is_some())
                .collect();
            match pick(rng, &targets) {
                Some(w) => Step::RightClick(w),
                None => Step::Wait(1),
            }
        }
        _ => match pick(rng, &clicks) {
            Some(w) => Step::Click(w),
            None => Step::Key((*rng.pick(plan.keys).unwrap_or(&"escape")).to_owned()),
        },
    }
}

/// Run the plan's checks.
fn check<A: Target>(app: &A) -> Result<(), String> {
    for c in A::plan().checks {
        (c.run)(app).map_err(|e| format!("check \"{}\" failed: {e}", c.name))?;
    }
    Ok(())
}

/// Do `steps` on a fresh app. Some(message) if it crashed or a check failed.
pub fn replay<A: Target>(steps: &[Step], dir: &Path) -> Option<String> {
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::create_dir_all(dir.join("dialogs"));
    crate::file_dialog::answer_from(Some(dir.join("dialogs")));
    let result = catch(|| {
        let mut h = Harness::<A>::new(dir);
        for step in steps {
            h.step(step);
            check(&h.app)?;
        }
        Ok(())
    });
    crate::file_dialog::answer_from(None);
    match result {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(panic) => Some(format!("crashed: {panic}")),
    }
}

/// Two failures are the same if they crash at the same place, or the
/// same check fails.
fn same_failure(a: &str, b: &str) -> bool {
    fn key(s: &str) -> &str {
        match s.rfind("(at ") {
            Some(i) => &s[i..],
            None => s.split(':').next().unwrap_or(s),
        }
    }
    key(a) == key(b)
}

/// Cut `steps` down to fewer steps that still fail like `message`:
/// remove halves, then quarters and so on (delta debugging), then single
/// steps, then make waits short.
pub fn shrink<A: Target>(steps: &[Step], message: &str, dir: &Path, seconds: f64) -> Vec<Step> {
    let deadline = Instant::now() + Duration::from_secs_f64(seconds);
    let mut attempt = 0u32;
    let mut fails = |cand: &[Step]| -> bool {
        attempt += 1;
        let d = dir.join(format!("shrink-{attempt}"));
        let r = replay::<A>(cand, &d);
        let _ = std::fs::remove_dir_all(&d);
        r.is_some_and(|m| same_failure(&m, message))
    };
    let mut best = steps.to_vec();
    let mut n = 2usize;
    while best.len() >= 2 && Instant::now() < deadline {
        let chunk = best.len().div_ceil(n);
        let mut cut = false;
        let mut start = 0;
        while start < best.len() && Instant::now() < deadline {
            let end = (start + chunk).min(best.len());
            let cand: Vec<Step> = best[..start].iter().chain(&best[end..]).cloned().collect();
            if !cand.is_empty() && fails(&cand) {
                best = cand;
                cut = true;
            } else {
                start = end;
            }
        }
        if cut {
            n = n.saturating_sub(1).max(2);
        } else if n >= best.len() {
            break;
        } else {
            n = (n * 2).min(best.len());
        }
    }
    // Shorter waits read more easily.
    for i in 0..best.len() {
        if Instant::now() >= deadline {
            break;
        }
        if let Step::Wait(w) = best[i]
            && w > 1
        {
            let mut cand = best.clone();
            cand[i] = Step::Wait(1);
            if fails(&cand) {
                best = cand;
            }
        }
    }
    best
}

/// Explore: runs of random steps until the time or runs are used up or
/// something fails. A failure is cut down before it is reported.
pub fn explore<A: Target>(opts: &Options) -> Report {
    let plan = A::plan();
    let begun = Instant::now();
    let mut report = Report::default();
    let mut starts: Vec<(String, usize)> = plan
        .setups
        .iter()
        .filter(|s| s.start)
        .map(|s| (s.name.to_owned(), 0))
        .collect();
    // MONKEY_START=Play,Logic starts runs only from setups with one of
    // these words in their names (the Checks workflow does this for the
    // parts of the app a pull request changes).
    if let Ok(only) = std::env::var("MONKEY_START") {
        let words: Vec<String> = only
            .split(',')
            .map(|w| w.trim().to_lowercase())
            .filter(|w| !w.is_empty())
            .collect();
        let picked: Vec<(String, usize)> = starts
            .iter()
            .filter(|(name, _)| words.iter().any(|w| name.to_lowercase().contains(w)))
            .cloned()
            .collect();
        if !picked.is_empty() {
            starts = picked;
        }
    }
    if starts.is_empty() {
        starts.push((String::new(), 0));
    }
    let mut rng = Rng::new(opts.seed);
    let mut slow: Vec<(Duration, String)> = Vec::new();
    for run in 0..opts.max_runs {
        if begun.elapsed().as_secs_f64() >= opts.seconds {
            break;
        }
        // Take the starting states in turn, so every mode gets runs.
        let start_ix = run % starts.len();
        starts[start_ix].1 += 1;
        let mut steps: Vec<Step> = Vec::new();
        if !starts[start_ix].0.is_empty() {
            steps.push(Step::Setup(starts[start_ix].0.clone()));
        }
        let dir = opts.dir.join(format!("run-{run}"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("dialogs"));
        crate::file_dialog::answer_from(Some(dir.join("dialogs")));
        if let Some(w) = &opts.watch {
            w.begin_run();
        }
        if opts.verbose {
            println!("-- run {run} --");
        }
        let outcome = catch(|| {
            let mut h = Harness::<A>::new(&dir);
            let mut i = 0;
            // Controls a right-click just brought up (its menu), tried next.
            let mut menu: Vec<Widget> = Vec::new();
            loop {
                let step = if i < steps.len() {
                    steps[i].clone()
                } else if steps.len() < opts.steps {
                    let s = match std::mem::take(&mut menu) {
                        m if !m.is_empty() && rng.below(5) != 0 => {
                            Step::Click(m[rng.below(m.len())].clone())
                        }
                        _ => next_step::<A>(&mut rng, h.seen(), &report.pressed),
                    };
                    steps.push(s.clone());
                    s
                } else {
                    break;
                };
                let before: Option<std::collections::HashSet<Widget>> =
                    matches!(step, Step::RightClick(_))
                        .then(|| h.seen().iter().map(|s| s.widget.clone()).collect());
                i += 1;
                if let Some(w) = &opts.watch {
                    w.begin_step(&step);
                }
                if opts.verbose {
                    println!("{step}");
                }
                let t = Instant::now();
                let done = h.step(&step);
                if let Some(before) = before {
                    menu = h
                        .seen()
                        .iter()
                        .filter(|s| {
                            s.click && !before.contains(&s.widget) && !skipped::<A>(&s.widget)
                        })
                        .map(|s| s.widget.clone())
                        .collect();
                }
                let took = t.elapsed();
                if took > Duration::from_millis(200) {
                    slow.push((took, step.to_string()));
                }
                report.steps += 1;
                if done {
                    match &step {
                        Step::Click(w)
                        | Step::RightClick(w)
                        | Step::Set(w, _)
                        | Step::Type(w, _) => {
                            *report.pressed.entry(w.clone()).or_default() += 1;
                        }
                        _ => {}
                    }
                } else {
                    report.skipped += 1;
                }
                if let Err(e) = check(&h.app) {
                    report.frames += h.frames;
                    return Err(e);
                }
            }
            report.frames += h.frames;
            Ok(())
        });
        crate::file_dialog::answer_from(None);
        if let Some(w) = &opts.watch {
            w.idle();
        }
        report.runs += 1;
        let failed = match outcome {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e),
            Err(panic) => Some(format!("crashed: {panic}")),
        };
        let _ = std::fs::remove_dir_all(&dir);
        if let Some(message) = failed {
            let shrunk = shrink::<A>(&steps, &message, &opts.dir, opts.shrink_seconds);
            report.failure = Some(Failure {
                seed: opts.seed,
                message,
                steps,
                shrunk,
            });
            break;
        }
    }
    slow.sort_by_key(|s| std::cmp::Reverse(s.0));
    slow.truncate(5);
    report.slowest = slow;
    report.starts = starts;
    report.seconds = begun.elapsed().as_secs_f64();
    report
}
