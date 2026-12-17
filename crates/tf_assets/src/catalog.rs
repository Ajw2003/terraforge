//! What you keep about each Library object: its folder, tags, whether it is a
//! favourite, its detail levels and its clean-up steps.
//!
//! Kept by the object's stable key (`builtin:pine_tree`, `file:...`), so it
//! survives restarts and works for any kind of library item. Saved as
//! `library.json` next to the models folder.

use crate::cleanup::CleanupStep;
use crate::lod::LodSettings;
use crate::{Asset, Category};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What is kept about one Library object.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssetInfo {
    /// Folder path with `/` between levels, such as `Plunderspell/Props`.
    /// Empty: no folder.
    pub folder: String,
    /// Tags in the order they were added. Compared without caring about case.
    pub tags: Vec<String>,
    pub favourite: bool,
    pub lod: LodSettings,
    /// Clean-up steps run on the model's own mesh, in order.
    pub cleanup: Vec<CleanupStep>,
}

impl AssetInfo {
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
    }
}

/// Every object's [`AssetInfo`], plus folders made before anything was put in them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub assets: BTreeMap<String, AssetInfo>,
    pub folders: BTreeSet<String>,
}

/// Turn what someone typed into a folder path: trimmed parts joined with `/`,
/// with no empty parts.
pub fn clean_folder(path: &str) -> String {
    path.split(['/', '\\'])
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect::<Vec<_>>()
        .join("/")
}

/// True when `folder` is `parent` or inside it.
pub fn in_folder(folder: &str, parent: &str) -> bool {
    folder == parent
        || folder
            .strip_prefix(parent)
            .is_some_and(|rest| rest.starts_with('/'))
}

impl Catalog {
    /// The object's info, or the defaults.
    pub fn info(&self, key: &str) -> AssetInfo {
        self.assets.get(key).cloned().unwrap_or_default()
    }

    pub fn get(&self, key: &str) -> Option<&AssetInfo> {
        self.assets.get(key)
    }

    /// The object's info, to change it.
    pub fn entry(&mut self, key: &str) -> &mut AssetInfo {
        self.assets.entry(key.to_string()).or_default()
    }

    /// Add a tag. Returns false if the object already had it or the tag is empty.
    pub fn add_tag(&mut self, key: &str, tag: &str) -> bool {
        let tag = tag.trim();
        let info = self.entry(key);
        if tag.is_empty() || info.has_tag(tag) {
            return false;
        }
        info.tags.push(tag.to_string());
        true
    }

    pub fn remove_tag(&mut self, key: &str, tag: &str) -> bool {
        let info = self.entry(key);
        let before = info.tags.len();
        info.tags.retain(|t| !t.eq_ignore_ascii_case(tag));
        info.tags.len() != before
    }

    /// Put an object in a folder (empty: no folder). The folder is made if new.
    pub fn set_folder(&mut self, key: &str, folder: &str) {
        let folder = clean_folder(folder);
        if !folder.is_empty() {
            self.folders.insert(folder.clone());
        }
        self.entry(key).folder = folder;
    }

    /// Make an empty folder. Returns the cleaned path, or None if empty.
    pub fn make_folder(&mut self, path: &str) -> Option<String> {
        let path = clean_folder(path);
        if path.is_empty() {
            return None;
        }
        self.folders.insert(path.clone());
        Some(path)
    }

    /// Rename a folder (and the folders inside it). Objects move with it.
    pub fn rename_folder(&mut self, old: &str, new: &str) -> usize {
        let new = clean_folder(new);
        let moved = |f: &str| format!("{new}{}", &f[old.len()..]);
        self.folders = std::mem::take(&mut self.folders)
            .into_iter()
            .map(|f| if in_folder(&f, old) { moved(&f) } else { f })
            .filter(|f| !f.is_empty())
            .collect();
        let mut n = 0;
        for info in self.assets.values_mut() {
            if in_folder(&info.folder, old) {
                info.folder = clean_folder(&moved(&info.folder));
                n += 1;
            }
        }
        n
    }

    /// Every folder that is made or used, with the folders above it, sorted.
    pub fn all_folders(&self) -> Vec<String> {
        let mut all = BTreeSet::new();
        for f in self
            .folders
            .iter()
            .chain(self.assets.values().map(|a| &a.folder))
        {
            let mut path = String::new();
            for part in f.split('/').filter(|p| !p.is_empty()) {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(part);
                all.insert(path.clone());
            }
        }
        all.into_iter().collect()
    }

    /// Every tag in use, with how many objects have it, sorted by name.
    pub fn all_tags(&self) -> Vec<(String, usize)> {
        let mut tags: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for info in self.assets.values() {
            for t in &info.tags {
                tags.entry(t.to_lowercase())
                    .or_insert_with(|| (t.clone(), 0))
                    .1 += 1;
            }
        }
        tags.into_values().collect()
    }

    /// Drop entries that hold nothing but defaults, so the file stays short.
    pub fn prune(&mut self) {
        self.assets.retain(|_, info| *info != AssetInfo::default());
    }

    pub fn to_json(&self) -> String {
        let mut c = self.clone();
        c.prune();
        let file = CatalogFile {
            format: FORMAT.into(),
            version: 1,
            catalog: c,
        };
        serde_json::to_string_pretty(&file).expect("catalog always serializes")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let file: CatalogFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if file.format != FORMAT {
            return Err(format!(
                "this is not a TerraForge library file ({})",
                file.format
            ));
        }
        Ok(file.catalog)
    }

    /// Read `path`. A missing file gives an empty catalog.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_json())
    }
}

const FORMAT: &str = "terraforge.library-catalog";

#[derive(Serialize, Deserialize)]
struct CatalogFile {
    format: String,
    version: u32,
    #[serde(flatten)]
    catalog: Catalog,
}

/// What the Library drawer shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryFilter {
    /// Words to look for in names, tags, folders and sections. Every word must match.
    pub text: String,
    pub category: Option<Category>,
    /// A folder (its sub-folders count too). `Some("")`: objects in no folder.
    pub folder: Option<String>,
    pub tag: Option<String>,
    pub favourites_only: bool,
}

impl LibraryFilter {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn matches(&self, asset: &Asset, info: Option<&AssetInfo>) -> bool {
        let default = AssetInfo::default();
        let info = info.unwrap_or(&default);
        if self.category.is_some_and(|c| c != asset.category)
            || (self.favourites_only && !info.favourite)
            || self.tag.as_deref().is_some_and(|t| !info.has_tag(t))
        {
            return false;
        }
        match self.folder.as_deref() {
            Some("") if !info.folder.is_empty() => return false,
            Some(f) if !f.is_empty() && !in_folder(&info.folder, f) => return false,
            _ => {}
        }
        let haystack = format!(
            "{} {} {} {}",
            asset.name,
            info.tags.join(" "),
            info.folder,
            asset.category.label()
        )
        .to_lowercase();
        self.text
            .to_lowercase()
            .split_whitespace()
            .all(|word| haystack.contains(word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;

    #[test]
    fn tags_ignore_case_and_blanks() {
        let mut c = Catalog::default();
        assert!(c.add_tag("k", "Pirate"));
        assert!(!c.add_tag("k", "pirate"));
        assert!(!c.add_tag("k", "  "));
        assert!(c.add_tag("j", "pirate "));
        let tags = c.all_tags();
        assert_eq!(tags.len(), 1);
        assert!(tags[0].0.eq_ignore_ascii_case("pirate") && tags[0].1 == 2);
        assert!(c.remove_tag("k", "PIRATE"));
        assert!(!c.info("k").has_tag("pirate"));
    }

    #[test]
    fn folders_nest_and_rename() {
        let mut c = Catalog::default();
        c.set_folder("a", " Plunderspell / Props/ ");
        c.make_folder("Rock Skipping");
        assert_eq!(c.info("a").folder, "Plunderspell/Props");
        assert_eq!(
            c.all_folders(),
            vec!["Plunderspell", "Plunderspell/Props", "Rock Skipping"]
        );
        assert!(in_folder("Plunderspell/Props", "Plunderspell"));
        assert!(!in_folder("Plunderspell2", "Plunderspell"));
        assert_eq!(c.rename_folder("Plunderspell", "Plunder"), 1);
        assert_eq!(c.info("a").folder, "Plunder/Props");
        assert!(c.all_folders().contains(&"Plunder".to_string()));
        assert_eq!(clean_folder("../a//b\\c"), "a/b/c");
    }

    #[test]
    fn filter_finds_by_name_tag_folder_and_favourite() {
        let lib = Library::with_builtins();
        let mut c = Catalog::default();
        let pine = lib.by_key("builtin:pine_tree").unwrap();
        let rock = lib.by_key("builtin:boulder").unwrap();
        c.add_tag(&pine.key, "Plunderspell");
        c.set_folder(&rock.key, "Rock Skipping/Shore");
        c.entry(&rock.key).favourite = true;

        let count = |f: &LibraryFilter| lib.iter().filter(|a| f.matches(a, c.get(&a.key))).count();
        let mut f = LibraryFilter {
            text: "pine".into(),
            ..Default::default()
        };
        assert_eq!(count(&f), 1);
        f.text = "plunder".into();
        assert_eq!(count(&f), 1);
        f.text = "shore".into();
        assert_eq!(count(&f), 1);
        f.text = "rocks".into(); // section name
        assert_eq!(count(&f), 2);
        f = LibraryFilter {
            favourites_only: true,
            ..Default::default()
        };
        assert_eq!(count(&f), 1);
        f = LibraryFilter {
            folder: Some("Rock Skipping".into()),
            ..Default::default()
        };
        assert_eq!(count(&f), 1);
        f.folder = Some(String::new());
        assert_eq!(count(&f), lib.len() - 1);
        f = LibraryFilter {
            tag: Some("plunderspell".into()),
            ..Default::default()
        };
        assert_eq!(count(&f), 1);
        assert_eq!(count(&LibraryFilter::default()), lib.len());
    }

    #[test]
    fn saves_and_loads() {
        let mut c = Catalog::default();
        c.add_tag("builtin:bush", "green");
        c.entry("builtin:bush")
            .cleanup
            .push(CleanupStep::MERGE_DEFAULT);
        c.entry("builtin:bush").lod = LodSettings::preset(crate::LodPreset::FarScenery);
        c.entry("empty"); // only defaults: not written
        c.make_folder("Later");
        let text = c.to_json();
        assert!(!text.contains("\"empty\""));
        let back = Catalog::from_json(&text).unwrap();
        assert_eq!(back.info("builtin:bush"), c.info("builtin:bush"));
        assert!(back.folders.contains("Later"));
        assert!(Catalog::from_json("{\"format\":\"other\",\"version\":1}").is_err());

        let dir = std::env::temp_dir().join(format!("tf_catalog_{}", std::process::id()));
        let path = dir.join("library.json");
        assert_eq!(Catalog::load(&path).unwrap(), Catalog::default());
        c.save(&path).unwrap();
        assert_eq!(
            Catalog::load(&path).unwrap().info("builtin:bush"),
            c.info("builtin:bush")
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
