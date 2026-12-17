//! Send chosen Library objects to a Unity project in one go.
//!
//! Each object becomes one `.glb` file per detail level, and one entry in
//! `terraforge-library.json` that says how the TerraForge Companion package
//! should build a prefab with an LOD Group and a material from them.
//! The format is written up in the shared export notes, "Asset library".
//!
//! Everything goes under `Assets/TerraForge/Library` in the Unity project.
//! Sending again replaces the files of the same objects and keeps the rest,
//! so you can send a few objects at a time.

use crate::{AssetInfo, Category, MeshData, write_glb};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Where the library goes, inside the Unity project.
pub const LIBRARY_FOLDER: &str = "Assets/TerraForge/Library";
/// The list the Unity package reads, in [`LIBRARY_FOLDER`].
pub const MANIFEST_FILE: &str = "terraforge-library.json";
pub const FORMAT: &str = "terraforge.library";
/// Shader of the material the Unity package makes (the companion's
/// vertex-colour shader, also used for placed objects, with sway off).
pub const OBJECT_SHADER: &str = "TerraForge/Plants";
pub const OBJECT_MATERIAL: &str = "TerraForge Objects";

/// The list of sent objects. Field names stay as they are: the Unity package
/// reads them with `JsonUtility`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    pub axes: String,
    pub assets: Vec<ManifestAsset>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: 1,
            axes: "TerraForge axes: metres, +Y up, right-handed. The .glb files are glTF, \
                   so glTFast turns them for Unity (Unity = (-x, y, z)) with no extra step."
                .into(),
            assets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestAsset {
    /// Stable TerraForge key (`builtin:pine_tree`, `file:...`).
    pub key: String,
    pub name: String,
    /// Library section: Trees, Plants, Rocks or My models.
    pub category: String,
    pub folder: String,
    pub tags: Vec<String>,
    pub favourite: bool,
    /// Height of the full model in metres.
    pub height: f32,
    /// Where the Unity package saves the prefab, relative to the library folder.
    pub prefab: String,
    pub material: ManifestMaterial,
    /// Full detail first.
    pub lods: Vec<ManifestLod>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestMaterial {
    /// Name of the shared material the Unity package makes or reuses.
    pub name: String,
    pub shader: String,
    /// The colour is in the vertices (`COLOR_0`, linear).
    pub vertex_colours: bool,
    /// Draw both sides of each face, as the editor does.
    pub two_sided: bool,
    /// Wind sway for the shader's `_Sway`: 0 keeps the object still.
    pub sway: f32,
    /// A node-graph material exported from Materials mode, when one is
    /// assigned (relative to the Unity project). Empty for now.
    pub material_file: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestLod {
    /// The `.glb`, relative to the library folder.
    pub file: String,
    pub triangles: usize,
    pub keep_percent: f32,
    /// Unity's `LOD.screenRelativeTransitionHeight`: this level is drawn
    /// while the object is taller than this share of the screen (0..1).
    /// Below the last level's value Unity stops drawing it.
    pub screen_height: f32,
}

/// One object to send, with its detail levels already made.
pub struct SendItem {
    pub key: String,
    pub name: String,
    pub category: Category,
    pub info: AssetInfo,
    /// One mesh per level in `info.lod.levels`, full detail first.
    pub lods: Vec<MeshData>,
}

/// What a send will do, worked out before anything is written.
#[derive(Clone, Debug, PartialEq)]
pub struct SendPlan {
    /// The library folder inside the Unity project.
    pub dest: PathBuf,
    /// The manifest after the send: earlier objects plus these.
    pub manifest: Manifest,
    /// Keys of the objects being sent, in order.
    pub sending: Vec<String>,
    /// Files that will be written.
    pub files: Vec<PathBuf>,
    /// Of those, how many are there already and get replaced.
    pub replaced: usize,
    /// Files from an earlier send of the same objects that are no longer
    /// used (fewer levels, or a new folder or name), and will be removed.
    pub removed: Vec<PathBuf>,
}

impl SendPlan {
    /// One plain sentence for the Inspector, before sending.
    pub fn summary(&self) -> String {
        let n = self.sending.len();
        let mut s = format!(
            "Writes {} model{} as {} file{} to {}.",
            n,
            if n == 1 { "" } else { "s" },
            self.files.len() + 1,
            "s",
            self.dest.display()
        );
        if self.replaced > 0 {
            s.push_str(&format!(
                " {} file{} from an earlier send {} replaced.",
                self.replaced,
                if self.replaced == 1 { "" } else { "s" },
                if self.replaced == 1 { "is" } else { "are" }
            ));
        }
        if !self.removed.is_empty() {
            s.push_str(&format!(
                " {} old file{} of the same models {} removed.",
                self.removed.len(),
                if self.removed.len() == 1 { "" } else { "s" },
                if self.removed.len() == 1 { "is" } else { "are" }
            ));
        }
        s
    }
}

/// The Unity project a folder belongs to: the folder itself when it holds
/// `Assets` (and usually `ProjectSettings`), or the project above an
/// `Assets` folder or a folder inside it.
pub fn find_unity_project(folder: &Path) -> Result<PathBuf, String> {
    let is_project = |p: &Path| p.join("Assets").is_dir() && p.join("ProjectSettings").is_dir();
    let mut p = Some(folder);
    while let Some(dir) = p {
        if is_project(dir) {
            return Ok(dir.to_path_buf());
        }
        p = dir.parent();
    }
    if folder.join("Assets").is_dir() {
        return Ok(folder.to_path_buf());
    }
    Err(format!(
        "{} is not a Unity project: pick the folder that holds Assets and ProjectSettings",
        folder.display()
    ))
}

/// A file or folder name that works on Windows, macOS and Linux.
pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        "Model".into()
    } else {
        trimmed
    }
}

fn read_manifest(dest: &Path) -> Result<Manifest, String> {
    let path = dest.join(MANIFEST_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let m: Manifest = serde_json::from_str(&text)
                .map_err(|e| format!("could not read {}: {e}", path.display()))?;
            if m.format != FORMAT {
                return Err(format!(
                    "{} is not a TerraForge library list",
                    path.display()
                ));
            }
            Ok(m)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Manifest::default()),
        Err(e) => Err(format!("could not read {}: {e}", path.display())),
    }
}

/// Work out what sending `items` to `project` will write, replace and remove.
pub fn plan_send(project: &Path, items: &[SendItem]) -> Result<SendPlan, String> {
    let dest = project.join(LIBRARY_FOLDER);
    let old = read_manifest(&dest)?;
    let sending: Vec<String> = items.iter().map(|i| i.key.clone()).collect();
    let mut manifest = Manifest {
        assets: old
            .assets
            .iter()
            .filter(|a| !sending.contains(&a.key))
            .cloned()
            .collect(),
        ..Manifest::default()
    };
    let mut used: BTreeSet<String> = manifest
        .assets
        .iter()
        .filter_map(|a| a.prefab.rsplit_once('/').map(|(d, _)| d.to_lowercase()))
        .collect();
    let mut files = Vec::new();
    for item in items {
        let name = safe_name(&item.name);
        let folder: Vec<String> = item
            .info
            .folder
            .split('/')
            .filter(|p| !p.is_empty())
            .map(safe_name)
            .collect();
        let base = folder
            .iter()
            .cloned()
            .chain([name.clone()])
            .collect::<Vec<_>>()
            .join("/");
        // Two objects with the same name in one folder get "2", "3"...
        let mut dir = base.clone();
        let mut n = 2;
        while !used.insert(dir.to_lowercase()) {
            dir = format!("{base} {n}");
            n += 1;
        }
        let stem = dir.rsplit('/').next().unwrap_or(&name).to_string();
        let levels = &item.info.lod.levels;
        let lods: Vec<ManifestLod> = item
            .lods
            .iter()
            .enumerate()
            .map(|(i, mesh)| {
                let level = levels.get(i).copied().unwrap_or(crate::LodLevel {
                    keep_percent: 100.0,
                    until_screen_percent: 1.0,
                });
                ManifestLod {
                    file: format!("{dir}/{stem}_LOD{i}.glb"),
                    triangles: mesh.triangle_count(),
                    keep_percent: level.keep_percent,
                    screen_height: level.until_screen_percent / 100.0,
                }
            })
            .collect();
        files.extend(lods.iter().map(|l| dest.join(&l.file)));
        manifest.assets.push(ManifestAsset {
            key: item.key.clone(),
            name: item.name.clone(),
            category: item.category.label().into(),
            folder: item.info.folder.clone(),
            tags: item.info.tags.clone(),
            favourite: item.info.favourite,
            height: item.lods.first().map_or(0.0, MeshData::height),
            prefab: format!("{dir}/{stem}.prefab"),
            material: ManifestMaterial {
                name: OBJECT_MATERIAL.into(),
                shader: OBJECT_SHADER.into(),
                vertex_colours: true,
                two_sided: true,
                sway: 0.0,
                material_file: String::new(),
            },
            lods,
        });
    }
    // Earlier files of these objects that this send no longer writes.
    let removed: Vec<PathBuf> = old
        .assets
        .iter()
        .filter(|a| sending.contains(&a.key))
        .flat_map(|a| a.lods.iter().map(|l| l.file.clone()))
        .filter(|f| f.ends_with(".glb") && !f.contains(".."))
        .map(|f| dest.join(f))
        .filter(|p| !files.contains(p) && p.is_file())
        .collect();
    let replaced = files.iter().filter(|p| p.is_file()).count()
        + usize::from(dest.join(MANIFEST_FILE).is_file());
    Ok(SendPlan {
        dest,
        manifest,
        sending,
        files,
        replaced,
        removed,
    })
}

/// What a send did.
#[derive(Clone, Debug, PartialEq)]
pub struct SendReport {
    pub models: usize,
    pub files_written: usize,
    pub files_removed: usize,
    pub manifest: PathBuf,
}

/// Write the files `plan` lists. `items` must be the ones the plan was made from.
pub fn send(plan: &SendPlan, items: &[SendItem]) -> Result<SendReport, String> {
    let io = |p: &Path, e: std::io::Error| format!("could not write {}: {e}", p.display());
    let mut written = 0;
    for item in items {
        let entry = plan
            .manifest
            .assets
            .iter()
            .find(|a| a.key == item.key)
            .ok_or_else(|| format!("{} was not in the plan", item.name))?;
        for (lod, mesh) in entry.lods.iter().zip(&item.lods) {
            let path = plan.dest.join(&lod.file);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
            }
            let stem = Path::new(&lod.file)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            std::fs::write(&path, write_glb(mesh, &stem)).map_err(|e| io(&path, e))?;
            written += 1;
        }
    }
    let mut removed = 0;
    for p in &plan.removed {
        if std::fs::remove_file(p).is_ok() {
            removed += 1;
            // Unity's note about the file goes with it.
            let mut meta = p.clone().into_os_string();
            meta.push(".meta");
            std::fs::remove_file(meta).ok();
        }
    }
    std::fs::create_dir_all(&plan.dest).map_err(|e| io(&plan.dest, e))?;
    let manifest = plan.dest.join(MANIFEST_FILE);
    let text = serde_json::to_string_pretty(&plan.manifest).expect("manifest serializes");
    std::fs::write(&manifest, text).map_err(|e| io(&manifest, e))?;
    Ok(SendReport {
        models: items.len(),
        files_written: written + 1,
        files_removed: removed,
        manifest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, LodPreset, LodSettings, build_lods};

    struct TempProject(PathBuf);
    impl TempProject {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("tf_unity_{name}_{}", std::process::id()));
            std::fs::remove_dir_all(&p).ok();
            std::fs::create_dir_all(p.join("Assets")).unwrap();
            std::fs::create_dir_all(p.join("ProjectSettings")).unwrap();
            Self(p)
        }
    }
    impl Drop for TempProject {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn item(lib: &Library, key: &str, folder: &str, preset: LodPreset) -> SendItem {
        let a = lib.by_key(key).unwrap();
        let info = AssetInfo {
            folder: folder.into(),
            tags: vec!["test".into()],
            lod: LodSettings::preset(preset),
            ..Default::default()
        };
        SendItem {
            key: a.key.clone(),
            name: a.name.clone(),
            category: a.category,
            lods: build_lods(&a.mesh, &info.lod),
            info,
        }
    }

    #[test]
    fn finds_the_project_from_inside_it() {
        let p = TempProject::new("find");
        std::fs::create_dir_all(p.0.join("Assets/Art")).unwrap();
        assert_eq!(find_unity_project(&p.0.join("Assets/Art")).unwrap(), p.0);
        assert_eq!(find_unity_project(&p.0).unwrap(), p.0);
        assert!(find_unity_project(&std::env::temp_dir().join("no_such_place_tf")).is_err());
    }

    #[test]
    fn sends_files_and_a_list_unity_can_read() {
        let p = TempProject::new("send");
        let lib = Library::with_builtins();
        let items = vec![
            item(
                &lib,
                "builtin:pine_tree",
                "Plunderspell/Trees",
                LodPreset::Balanced,
            ),
            item(&lib, "builtin:boulder", "", LodPreset::OneLevel),
        ];
        let plan = plan_send(&p.0, &items).unwrap();
        assert_eq!(plan.files.len(), 4);
        assert_eq!(plan.replaced, 0);
        assert!(plan.summary().starts_with("Writes 2 models as 5 files"));
        let report = send(&plan, &items).unwrap();
        assert_eq!(report.files_written, 5);

        let dest = p.0.join(LIBRARY_FOLDER);
        let pine0 = dest.join("Plunderspell/Trees/Pine tree/Pine tree_LOD0.glb");
        assert!(pine0.is_file());
        assert!(dest.join("Boulder/Boulder_LOD0.glb").is_file());
        // The glb reads back with the triangle count the list gives.
        let m = read_manifest(&dest).unwrap();
        let pine = m
            .assets
            .iter()
            .find(|a| a.key == "builtin:pine_tree")
            .unwrap();
        assert_eq!(pine.prefab, "Plunderspell/Trees/Pine tree/Pine tree.prefab");
        assert_eq!(pine.lods.len(), 3);
        assert!(
            pine.lods
                .windows(2)
                .all(|w| w[1].triangles < w[0].triangles)
        );
        assert!(
            pine.lods
                .windows(2)
                .all(|w| w[1].screen_height < w[0].screen_height)
        );
        assert_eq!(pine.material.shader, OBJECT_SHADER);
        let back = crate::import_gltf(&dest.join(&pine.lods[1].file)).unwrap();
        assert_eq!(back.triangle_count(), pine.lods[1].triangles);

        // Every name the Unity side reads is there, spelled the same.
        let text = std::fs::read_to_string(dest.join(MANIFEST_FILE)).unwrap();
        for field in [
            "\"format\"",
            "\"assets\"",
            "\"key\"",
            "\"prefab\"",
            "\"material\"",
            "\"shader\"",
            "\"two_sided\"",
            "\"sway\"",
            "\"lods\"",
            "\"file\"",
            "\"triangles\"",
            "\"screen_height\"",
        ] {
            assert!(text.contains(field), "{field} missing");
        }
    }

    #[test]
    fn sending_again_replaces_and_tidies_old_files() {
        let p = TempProject::new("again");
        let lib = Library::with_builtins();
        let first = vec![
            item(&lib, "builtin:pine_tree", "Trees", LodPreset::FarScenery),
            item(&lib, "builtin:bush", "", LodPreset::Balanced),
        ];
        send(&plan_send(&p.0, &first).unwrap(), &first).unwrap();
        let dest = p.0.join(LIBRARY_FOLDER);
        assert!(dest.join("Trees/Pine tree/Pine tree_LOD3.glb").is_file());

        // Fewer levels for the pine now: its old fourth file goes; the bush stays listed.
        let again = vec![item(
            &lib,
            "builtin:pine_tree",
            "Trees",
            LodPreset::Balanced,
        )];
        let plan = plan_send(&p.0, &again).unwrap();
        assert_eq!(plan.replaced, 4); // three .glb files and the list
        assert_eq!(plan.removed.len(), 1);
        send(&plan, &again).unwrap();
        assert!(!dest.join("Trees/Pine tree/Pine tree_LOD3.glb").exists());
        let m = read_manifest(&dest).unwrap();
        assert_eq!(m.assets.len(), 2);
        assert!(m.assets.iter().any(|a| a.key == "builtin:bush"));
    }

    #[test]
    fn same_names_get_their_own_folder() {
        let p = TempProject::new("names");
        let lib = Library::with_builtins();
        let mut a = item(&lib, "builtin:pine_tree", "", LodPreset::OneLevel);
        let mut b = item(&lib, "builtin:leafy_tree", "", LodPreset::OneLevel);
        a.name = "Tree: big?".into();
        b.name = "Tree: big?".into();
        let plan = plan_send(&p.0, &[a, b]).unwrap();
        let prefabs: Vec<&str> = plan
            .manifest
            .assets
            .iter()
            .map(|a| a.prefab.as_str())
            .collect();
        assert_eq!(
            prefabs,
            vec![
                "Tree_ big_/Tree_ big_.prefab",
                "Tree_ big_ 2/Tree_ big_ 2.prefab"
            ]
        );
        assert_eq!(safe_name("  ..  "), "Model");
    }
}
