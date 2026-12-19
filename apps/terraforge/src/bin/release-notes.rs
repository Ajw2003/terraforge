//! `cargo release-notes 0.8.0 "One sentence about this version."`
//!
//! Gathers the lines in release-notes/next/ into release-notes/0.8.0.md,
//! sorted into New, Better, Fixed and Good to know, and empties next/.
//! `--date 2026-12-20` sets the day instead of today. release-notes/README.md
//! has the whole story.

#[allow(dead_code, unused_imports)]
#[path = "../release_notes.rs"]
mod release_notes;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("release-notes: {e}");
            eprintln!(
                "Usage: cargo release-notes 0.8.0 \"One sentence about this version.\" [--date 2026-12-20]"
            );
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<String, String> {
    let mut words = Vec::new();
    let mut date = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--date" {
            let text = args.next().ok_or("--date needs a day like 2026-12-20")?;
            date = Some(read_date(&text)?);
        } else {
            words.push(arg);
        }
    }
    let [version, summary] = <[String; 2]>::try_from(words)
        .map_err(|_| "give the version and one sentence about it".to_string())?;
    let version = version.trim_start_matches(['v', 'V']).to_string();
    if release_notes::version_key(&version).is_none() {
        return Err(format!("\"{version}\" is not a version like 0.8.0"));
    }
    let date = date.unwrap_or_else(today);

    let folder = top().join("release-notes");
    let target = folder.join(format!("{version}.md"));
    if target.exists() {
        return Err(format!("{} is already there", shown(&target)));
    }
    let next = folder.join("next");
    let mut files: Vec<(String, PathBuf)> = std::fs::read_dir(&next)
        .map_err(|e| format!("could not read {}: {e}", shown(&next)))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .filter(|p| {
            p.file_stem()
                .is_none_or(|s| !s.eq_ignore_ascii_case("README"))
        })
        .filter_map(|p| Some((p.file_name()?.to_str()?.to_string(), p)))
        .collect();
    files.sort();
    let mut texts = Vec::new();
    for (name, path) in &files {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
        texts.push((name.clone(), text));
    }
    let notes = release_notes::gathering::gather(&version, date, &summary, &texts)?;
    std::fs::write(&target, notes)
        .map_err(|e| format!("could not write {}: {e}", shown(&target)))?;
    for (_, path) in &files {
        std::fs::remove_file(path).map_err(|e| format!("could not remove {}: {e}", shown(path)))?;
    }
    Ok(format!(
        "Wrote {} from {} file(s) in release-notes/next/. Read it through and tidy the words before you merge.",
        shown(&target),
        files.len()
    ))
}

/// The top of the repository.
fn top() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

fn shown(path: &Path) -> String {
    path.strip_prefix(top())
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Today, in UTC.
fn today() -> (i64, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    release_notes::gathering::day_from_unix_days(seconds.div_euclid(86_400))
}

/// "2026-12-20" as (year, month, day).
fn read_date(text: &str) -> Result<(i64, u32, u32), String> {
    let bad = || format!("\"{text}\" is not a day like 2026-12-20");
    let mut parts = text.split('-');
    let year = parts.next().and_then(|p| p.parse().ok()).ok_or_else(bad)?;
    let month: u32 = parts.next().and_then(|p| p.parse().ok()).ok_or_else(bad)?;
    let day: u32 = parts.next().and_then(|p| p.parse().ok()).ok_or_else(bad)?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(bad());
    }
    Ok((year, month, day))
}
