//! Keeps the engine guide (docs/engine/) true as the code changes: every
//! file it names exists, every name it says to change is still in that file,
//! every page it links to is there, every crate is on its map, VS Code's
//! crate list matches the crates, and the shared JetBrains run configurations
//! in .run/ name packages and test files that exist. See docs/engine/README.md.

use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pages() -> Vec<(String, String)> {
    let dir = repo().join("docs/engine");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("docs/engine is there")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    out
}

/// Everything between backticks, outside fenced code blocks.
fn code_spans(text: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut parts = line.split('`');
        parts.next();
        while let Some(inside) = parts.next() {
            spans.push(inside.to_string());
            parts.next();
        }
    }
    spans
}

const ROOTS: [&str; 7] = [
    "crates/",
    "apps/",
    "scripting/",
    "docs/",
    ".vscode/",
    ".run/",
    ".github/",
];

fn is_path(s: &str) -> bool {
    ROOTS.iter().any(|r| s.starts_with(r)) && !s.contains(' ') && !s.contains('*')
}

#[test]
fn every_file_the_guide_names_exists() {
    let mut missing = Vec::new();
    for (page, text) in pages() {
        for span in code_spans(&text) {
            if is_path(&span) && !repo().join(&span).exists() {
                missing.push(format!("{page}: {span}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "the guide names files that aren't there: {missing:#?}"
    );
}

#[test]
fn every_page_the_guide_links_to_exists() {
    let mut missing = Vec::new();
    for (page, text) in pages() {
        for (i, _) in text.match_indices("](") {
            let rest = &text[i + 2..];
            let Some(end) = rest.find(')') else { continue };
            let target = &rest[..end];
            if target.starts_with("http") || target.starts_with('#') {
                continue;
            }
            let file = target.split('#').next().unwrap();
            if !repo().join("docs/engine").join(file).exists() {
                missing.push(format!("{page}: {target}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "the guide links to pages that aren't there: {missing:#?}"
    );
}

/// In the "To change" tables, a row whose second column names one file and
/// whose third column names things in it: each of those must still be there
/// (in that file, or in another file the third column names).
#[test]
fn every_name_the_guide_says_to_change_is_in_its_file() {
    let mut gone = Vec::new();
    for (page, text) in pages() {
        for line in text.lines().filter(|l| l.starts_with('|')) {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            // "| what | file | names |" splits into ["", what, file, names, ""].
            if cells.len() != 5 {
                continue;
            }
            let files: Vec<String> = code_spans(cells[2])
                .into_iter()
                .filter(|s| is_path(s))
                .collect();
            let [file] = files.as_slice() else { continue };
            // A name may also be in another file the same cell names.
            let mut source = String::new();
            for f in std::iter::once(file.clone())
                .chain(code_spans(cells[3]).into_iter().filter(|s| is_path(s)))
            {
                source += &fs::read_to_string(repo().join(&f)).unwrap_or_default();
            }
            if source.is_empty() {
                continue;
            }
            for name in code_spans(cells[3]) {
                if !found(&source, &name) {
                    gone.push(format!("{page}: `{name}` in {file}"));
                }
            }
        }
    }
    assert!(
        gone.is_empty(),
        "the guide names things that have moved: {gone:#?}"
    );
}

/// `impl Default for X` and plain text must appear as written; `Type::method`
/// needs both the type and `fn method`.
fn found(source: &str, name: &str) -> bool {
    if is_path(name) {
        return true;
    }
    if let Some((ty, method)) = name.split_once("::")
        && !ty.contains(' ')
        && method.chars().all(|c| c.is_ascii_lowercase() || c == '_')
    {
        return source.contains(ty) && source.contains(&format!("fn {method}"));
    }
    source.contains(name)
}

fn crate_folders() -> Vec<String> {
    let mut names = Vec::new();
    for root in ["crates", "apps"] {
        for e in fs::read_dir(repo().join(root))
            .unwrap()
            .filter_map(|e| e.ok())
        {
            if e.path().join("Cargo.toml").exists() {
                names.push(format!("{root}/{}", e.file_name().to_string_lossy()));
            }
        }
    }
    names.sort();
    names
}

#[test]
fn every_crate_is_on_the_map() {
    let map = fs::read_to_string(repo().join("docs/engine/README.md")).unwrap();
    let missing: Vec<String> = crate_folders()
        .into_iter()
        .filter(|c| {
            // On the map, with a link to the page that explains it.
            !map.lines()
                .any(|l| l.starts_with(&format!("| `{c}` |")) && l.contains("]("))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "add these to the map in docs/engine/README.md, with a link to their page: {missing:?}"
    );
}

#[test]
fn vscode_offers_every_library_crate() {
    let launch = fs::read_to_string(repo().join(".vscode/launch.json")).unwrap();
    let missing: Vec<String> = crate_folders()
        .into_iter()
        .filter_map(|c| c.strip_prefix("crates/").map(str::to_string))
        .filter(|c| !launch.contains(&format!("\"{c}\"")))
        .collect();
    assert!(
        missing.is_empty(),
        "add these to the crate list in .vscode/launch.json: {missing:?}"
    );
}

/// The value of `<option name="{name}" value="..." />` in a run configuration.
fn option<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("name=\"{name}\" value=\"");
    let at = xml.find(&key)? + key.len();
    let end = xml[at..].find('"')?;
    Some(&xml[at..at + end])
}

#[test]
fn jetbrains_run_configurations_point_at_real_things() {
    let mut names = Vec::new();
    let mut wrong = Vec::new();
    let dir = repo().join(".run");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect(".run is there")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    files.sort();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if !file.ends_with(".run.xml") {
            wrong.push(format!("{file}: only .run.xml files belong in .run/"));
            continue;
        }
        let xml = fs::read_to_string(&path).unwrap();
        if !xml.starts_with("<component name=\"ProjectRunConfigurationManager\">") {
            wrong.push(format!("{file}: not a run configuration"));
        }
        let key = "<configuration default=\"false\" name=\"";
        let Some(at) = xml.find(key) else {
            wrong.push(format!("{file}: has no name"));
            continue;
        };
        let rest = &xml[at + key.len()..];
        names.push(rest[..rest.find('"').unwrap()].to_string());
        if xml.contains("type=\"CargoCommandRunConfiguration\"") {
            let command = option(&xml, "command").unwrap_or_default();
            let words: Vec<&str> = command.split_whitespace().collect();
            let after = |flag: &str| {
                words
                    .iter()
                    .position(|w| *w == flag)
                    .and_then(|i| words.get(i + 1))
                    .copied()
            };
            let package = after("--package").unwrap_or_default();
            let folder = if package == "terraforge" {
                "apps/terraforge".to_string()
            } else {
                format!("crates/{package}")
            };
            if !repo().join(&folder).join("Cargo.toml").exists() {
                wrong.push(format!("{file}: no crate called `{package}`"));
            }
            if let Some(test) = after("--test")
                && !repo()
                    .join(&folder)
                    .join(format!("tests/{test}.rs"))
                    .exists()
            {
                wrong.push(format!("{file}: no {folder}/tests/{test}.rs"));
            }
            if let Some(profile) = after("--profile") {
                let cargo = fs::read_to_string(repo().join("Cargo.toml")).unwrap();
                if !cargo.contains(&format!("[profile.{profile}]")) {
                    wrong.push(format!("{file}: no `{profile}` profile in Cargo.toml"));
                }
            }
        } else if xml.contains("type=\"ShConfigurationType\"") {
            if !option(&xml, "SCRIPT_TEXT").is_some_and(|t| t.starts_with("cargo ")) {
                wrong.push(format!("{file}: a terminal configuration should run cargo"));
            }
        } else {
            wrong.push(format!(
                "{file}: a kind of configuration the guide doesn't explain"
            ));
        }
    }
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != names.len() {
        wrong.push(format!("two configurations share a name: {names:?}"));
    }
    let page = fs::read_to_string(repo().join("docs/engine/RIDER.md")).unwrap();
    for name in &names {
        if !page.contains(&format!("**{name}**")) {
            wrong.push(format!("docs/engine/RIDER.md doesn't explain **{name}**"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
