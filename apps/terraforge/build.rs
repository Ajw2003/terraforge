//! Puts the release notes (release-notes/ at the top of the repository) into
//! the app, so Help > What's new works with no internet. See
//! src/release_notes.rs.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    // apps/terraforge -> the top of the repository.
    let top = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("apps/terraforge is two folders down");
    let dir = top.join("release-notes");
    let next = dir.join("next");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", next.display());

    let mut released: Vec<((u64, u64, u64), String, PathBuf)> = md_files(&dir)
        .into_iter()
        .filter_map(|(stem, path)| version_key(&stem).map(|key| (key, stem, path)))
        .collect();
    released.sort_by_key(|r| std::cmp::Reverse(r.0));

    let mut next_files: Vec<(String, PathBuf)> = md_files(&next)
        .into_iter()
        .filter(|(stem, _)| !stem.eq_ignore_ascii_case("README"))
        .collect();
    next_files.sort();

    let mut out = String::new();
    out.push_str("/// (version, text), newest first.\n");
    out.push_str("pub static RELEASED_FILES: &[(&str, &str)] = &[\n");
    for (_, version, path) in &released {
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(out, "    ({version:?}, include_str!({:?})),", abs(path)).unwrap();
    }
    out.push_str("];\n/// (file name, text), in name order.\n");
    out.push_str("pub static NEXT_FILES: &[(&str, &str)] = &[\n");
    for (stem, path) in &next_files {
        println!("cargo:rerun-if-changed={}", path.display());
        let name = format!("{stem}.md");
        writeln!(out, "    ({name:?}, include_str!({:?})),", abs(path)).unwrap();
    }
    out.push_str("];\n");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out_dir.join("release_notes_files.rs"), out).unwrap();
}

/// (name without `.md`, path) of each Markdown file in `dir`.
fn md_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .collect()
}

fn abs(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn version_key(name: &str) -> Option<(u64, u64, u64)> {
    let mut parts = name.split('.');
    let key = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(key)
}
