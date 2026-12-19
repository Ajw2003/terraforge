//! The app tester's own tests, and the tests that run it on TerraForge.
//!
//! - `explore`: a short session on every `cargo test` (fixed seeds).
//! - `explore_more`: a long session for `cargo monkey` and CI.
//! - `repros`: replays every saved crash in `repros/`, which must pass.
//!
//! Sessions run in a child copy of this test program, started in a folder
//! of its own: TerraForge saves exports next to where it runs, and a step
//! that never ends can be stopped without stopping every other test.

use super::plan::Plan;
use super::run::{self, Options, Watch};
use super::{Step, Target, parse_steps};
use crate::app::EditorApp;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CHILD: &str = "monkey::tests::child";

fn env_num<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.trim().parse().ok()
}

fn repro_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/monkey/repros")
}

fn out_dir() -> PathBuf {
    std::env::var_os("MONKEY_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/monkey"))
}

/// Run a job in a child test program in a fresh folder, stop it if it
/// runs `limit` past its time, and fail with its report if it failed.
fn in_child(job: &str, envs: &[(&str, String)], limit: Duration) {
    let work = std::env::temp_dir().join(format!(
        "terraforge-monkey-{}-{}",
        std::process::id(),
        job.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
    ));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new(exe);
    cmd.args([
        CHILD,
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ])
    .current_dir(&work)
    .env("MONKEY_JOB", job)
    .env("MONKEY_OUT", out_dir())
    .env("RUST_BACKTRACE", "0");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("start the app tester");
    let begun = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if begun.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let _ = std::fs::remove_dir_all(&work);
    match status {
        Some(s) if s.success() => {}
        Some(s) => panic!("the app tester found a problem (exit {s}); its report is above"),
        None => panic!("the app tester took longer than {limit:?} and was stopped"),
    }
}

/// Options from MONKEY_* settings, with these defaults.
fn options(seed: u64, seconds: f64) -> Options {
    let dir = std::env::current_dir().unwrap().join("monkey-files");
    Options {
        seed: env_num("MONKEY_SEED").unwrap_or(seed),
        seconds: env_num("MONKEY_SECONDS").unwrap_or(seconds),
        max_runs: env_num("MONKEY_RUNS").unwrap_or(usize::MAX),
        steps: env_num("MONKEY_STEPS").unwrap_or(150),
        shrink_seconds: env_num("MONKEY_SHRINK_SECONDS").unwrap_or(180.0),
        dir,
        verbose: std::env::var_os("MONKEY_VERBOSE").is_some(),
        watch: None,
    }
}

/// Stops the whole child if one step runs longer than `limit`, printing
/// the run's steps so far, so a hang is reported like a crash.
fn start_watchdog(watch: Arc<Watch>, limit: Duration, seed: u64) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let s = watch.state.lock().unwrap();
            if let Some(t) = s.started
                && t.elapsed() > limit
            {
                println!(
                    "\nFAILED: one step took more than {} s (seed {seed}). The run so far:",
                    limit.as_secs()
                );
                for (i, step) in s.steps.iter().enumerate() {
                    println!("  {}. {step}", i + 1);
                }
                std::process::exit(3);
            }
        }
    });
}

/// The child: does the job named in MONKEY_JOB.
#[test]
#[ignore = "started by the other app tester tests, in a folder of its own"]
fn child() {
    let Ok(job) = std::env::var("MONKEY_JOB") else {
        return;
    };
    let mut ok = true;
    if job == "replays" {
        ok = replay_all();
    } else if let Some(path) = job.strip_prefix("replay:") {
        ok = replay_one(Path::new(path));
    } else {
        let (seed, seconds) = match job.as_str() {
            "explore" => (1, 20.0),
            _ => (random_seed(), 300.0),
        };
        let mut opts = options(seed, seconds);
        let watch = Arc::new(Watch::default());
        opts.watch = Some(watch.clone());
        let step_limit = env_num("MONKEY_STEP_SECONDS").unwrap_or(120);
        start_watchdog(watch, Duration::from_secs(step_limit), opts.seed);
        println!(
            "App tester: seed {}, up to {:.0} s, {} steps a run. MONKEY_SEED={} repeats this session.",
            opts.seed, opts.seconds, opts.steps, opts.seed
        );
        let report = run::explore::<EditorApp>(&opts);
        println!("\n{}", report.summary(opts.seed));
        if let Some(f) = &report.failure {
            ok = false;
            let out = out_dir();
            let _ = std::fs::create_dir_all(&out);
            let path = out.join(format!("repro-{}.txt", opts.seed));
            match std::fs::write(&path, f.repro_file()) {
                Ok(()) => println!("Saved the steps to {}", path.display()),
                Err(e) => println!("Could not save the steps: {e}"),
            }
            println!("\n--- steps file ---\n{}---", f.repro_file());
        }
        let _ = std::fs::remove_dir_all(&opts.dir);
    }
    if !ok {
        std::process::exit(1);
    }
}

fn random_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64 % 1_000_000)
        .unwrap_or(1)
}

fn replay_one(path: &Path) -> bool {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            println!("Could not read {}: {e}", path.display());
            return false;
        }
    };
    let steps = match parse_steps(&text) {
        Ok(s) => s,
        Err(e) => {
            println!("{}: {e}", path.display());
            return false;
        }
    };
    let dir = std::env::current_dir().unwrap().join("replay");
    let result = run::replay::<EditorApp>(&steps, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    match result {
        None => {
            println!("ok  {} ({} steps)", path.display(), steps.len());
            true
        }
        Some(m) => {
            println!("FAILED  {}: {m}", path.display());
            false
        }
    }
}

fn replay_all() -> bool {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repro_dir())
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "txt"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut ok = true;
    for f in files {
        ok &= replay_one(&f);
    }
    ok
}

/// A short session on every `cargo test`: about 20 seconds from every
/// starting state in turn, always with the same seed.
#[test]
fn explore() {
    let seconds: f64 = env_num("MONKEY_SECONDS").unwrap_or(20.0);
    let shrink: f64 = env_num("MONKEY_SHRINK_SECONDS").unwrap_or(180.0);
    let limit = Duration::from_secs_f64(seconds + shrink + 300.0);
    in_child("explore", &[], limit);
}

/// The long session: `cargo monkey`. A new seed each time unless
/// MONKEY_SEED is set; MONKEY_REPLAY=<steps file> replays a saved run.
#[test]
#[ignore = "long; run with `cargo monkey`"]
fn explore_more() {
    if let Some(path) = std::env::var_os("MONKEY_REPLAY") {
        // A path from the workspace folder (as `cargo monkey` is run) or
        // from apps/terraforge (where cargo runs the tests).
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = std::fs::canonicalize(&path)
            .or_else(|_| std::fs::canonicalize(root.join(&path)))
            .unwrap_or_else(|_| PathBuf::from(path));
        in_child(
            &format!("replay:{}", path.display()),
            &[],
            Duration::from_secs(600),
        );
        return;
    }
    let seconds: f64 = env_num("MONKEY_SECONDS").unwrap_or(300.0);
    let shrink: f64 = env_num("MONKEY_SHRINK_SECONDS").unwrap_or(180.0);
    let limit = Duration::from_secs_f64(seconds + shrink + 300.0);
    in_child("explore_more", &[], limit);
}

/// Every crash the tester has found, kept as a list of steps, stays fixed.
#[test]
fn repros() {
    in_child("replays", &[], Duration::from_secs(600));
}

// ---- The tester's own tests -------------------------------------------------

#[test]
fn steps_read_back_as_written() {
    let text = r#"
        # a comment
        setup "Terrain mode"
        click Button "New clip from the pose"
        click Button "Delete" #2
        set Slider "Radius" 12.5
        type TextInput "Name" "say \"hi\""
        key ctrl+shift+Z
        wait 30
    "#;
    let steps = parse_steps(text).unwrap();
    assert_eq!(steps.len(), 7);
    let again: Vec<String> = steps.iter().map(ToString::to_string).collect();
    assert_eq!(parse_steps(&again.join("\n")).unwrap(), steps);
    assert_eq!(again[2], "click Button \"Delete\" #2");
}

#[test]
fn every_planned_key_is_a_real_key() {
    for k in EditorApp::plan().keys {
        assert!(super::key_events(k, "").is_some(), "unknown key {k}");
    }
}

#[test]
fn every_saved_repro_reads() {
    for e in std::fs::read_dir(repro_dir()).unwrap().flatten() {
        if e.path().extension().is_none_or(|x| x != "txt") {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap();
        let steps = parse_steps(&text).unwrap_or_else(|err| panic!("{err}"));
        for s in &steps {
            if let Step::Setup(name) = s {
                assert!(
                    EditorApp::plan().setups.iter().any(|x| x.name == name),
                    "{}: no setup named {name}",
                    e.path().display()
                );
            }
        }
    }
}

/// A tiny app with the same mistake as the New clip from the pose crash:
/// it reads its list, a button adds to the list, then it looks up the new
/// item in the list it read before.
#[derive(Default)]
struct Buggy {
    items: Vec<String>,
    picked: Option<usize>,
    ticked: bool,
}

impl eframe::App for Buggy {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.checkbox(&mut self.ticked, "Something else");
            if ui.button("Clear").clicked() {
                self.items.clear();
                self.picked = None;
            }
            let _ = ui.button("Does nothing");
            let items = self.items.clone();
            if ui.button("Add").clicked() {
                self.items.push("new".into());
                self.picked = Some(self.items.len() - 1);
            }
            if let Some(i) = self.picked {
                ui.label(&items[i]); // the stale list: crashes
            }
        });
    }
}

impl Target for Buggy {
    fn start(_dir: &Path) -> Self {
        Self::default()
    }

    fn plan() -> &'static Plan<Self> {
        static P: Plan<Buggy> = Plan {
            setups: &[],
            checks: &[],
            keys: &["Escape"],
            skip: &[],
            screen: egui::vec2(400.0, 300.0),
        };
        &P
    }
}

/// The tester finds the planted crash and cuts it down to the one click
/// that causes it.
#[test]
fn finds_and_shrinks_a_stale_list_crash() {
    let dir = std::env::temp_dir().join(format!("tf_monkey_selftest_{}", std::process::id()));
    let opts = Options {
        seed: 5,
        seconds: 60.0,
        max_runs: 50,
        steps: 40,
        shrink_seconds: 30.0,
        dir: dir.clone(),
        verbose: false,
        watch: None,
    };
    let report = run::explore::<Buggy>(&opts);
    let _ = std::fs::remove_dir_all(&dir);
    let f = report.failure.expect("the tester should find the crash");
    assert!(f.message.contains("index out of bounds"), "{}", f.message);
    let shrunk: Vec<String> = f.shrunk.iter().map(ToString::to_string).collect();
    assert_eq!(
        shrunk,
        ["click Button \"Add\""],
        "from {} steps",
        f.steps.len()
    );
}

/// A list of steps replays the same crash, and a fixed app passes it.
#[test]
fn replays_a_crash() {
    let dir = std::env::temp_dir().join(format!("tf_monkey_replay_{}", std::process::id()));
    let steps = parse_steps("click Button \"Add\"").unwrap();
    let m = run::replay::<Buggy>(&steps, &dir).expect("crashes");
    assert!(m.contains("index out of bounds"), "{m}");
    let none = parse_steps("click Button \"Does nothing\"\nkey Escape").unwrap();
    assert_eq!(run::replay::<Buggy>(&none, &dir), None);
    let _ = std::fs::remove_dir_all(&dir);
}
