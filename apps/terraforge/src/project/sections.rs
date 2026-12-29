//! What a scene file holds, one section per part of the editor.
//!
//! Each section writes its own entries (named `section/...`) and reads them
//! back. **A new feature adds itself by adding one [`Section`] to
//! [`SECTIONS`]** and a check to the round-trip test in `project/tests.rs`;
//! docs/PROJECT-FILES.md walks through it.

use super::file::SceneFile;
use crate::app::EditorApp;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// One part of the scene in the file.
pub struct Section {
    /// The section's name in the file. Never change it once released:
    /// files saved before would lose this part.
    pub key: &'static str,
    /// Plain words for messages, such as "lakes and rivers".
    pub what: &'static str,
    /// Write this part.
    pub save: fn(&EditorApp, &mut Out<'_>) -> Result<(), String>,
    /// Put the saved part into the scene. Runs in list order, after
    /// `reset` of every section, so an earlier section's part is in place.
    pub load: fn(&mut EditorApp, &In<'_>) -> Result<(), String>,
    /// Put this part back to how a new scene starts. Used by File > New
    /// scene, for files saved before the section existed, and when the
    /// part cannot be read.
    pub reset: fn(&mut EditorApp),
}

/// Every section, in the order they load. The terrain comes first because
/// objects, plants and water sit on it; the view comes last so it can frame
/// what was opened.
pub const SECTIONS: &[Section] = &[
    Section {
        key: "terrain",
        what: "the terrain and its paint",
        save: terrain::save,
        load: terrain::load,
        reset: terrain::reset,
    },
    Section {
        key: "materials",
        what: "materials",
        save: materials::save,
        load: materials::load,
        reset: no_reset,
    },
    Section {
        key: "textures",
        what: "textures",
        save: textures::save,
        load: textures::load,
        reset: no_reset,
    },
    Section {
        key: "objects",
        what: "placed objects and pools",
        save: objects::save,
        load: objects::load,
        reset: objects::reset,
    },
    Section {
        key: "plants",
        what: "painted plants",
        save: |app, out| out.json("map.json", &app.foliage),
        load: |app, i| {
            app.foliage = i.json("map.json")?;
            Ok(())
        },
        reset: |app| app.foliage = Default::default(),
    },
    Section {
        key: "weather",
        what: "sky and weather",
        save: |app, out| out.json("weather.json", &app.weather),
        load: |app, i| {
            app.weather = i.json("weather.json")?;
            Ok(())
        },
        reset: |app| app.weather = Default::default(),
    },
    Section {
        key: "look",
        what: "the scene look",
        save: |app, out| out.json("look.json", &app.look),
        load: |app, i| {
            app.look = i.json("look.json")?;
            Ok(())
        },
        reset: |app| app.look = Default::default(),
    },
    Section {
        key: "budgets",
        what: "the performance budgets",
        save: |app, out| out.json("budgets.json", &app.perf.budgets),
        load: |app, i| {
            app.perf.budgets = i.json("budgets.json")?;
            app.perf.after_undo();
            Ok(())
        },
        reset: |app| {
            app.perf.budgets = Default::default();
            app.perf.after_undo();
        },
    },
    Section {
        key: "build",
        what: "the Build tab's settings",
        save: |app, out| {
            out.json("settings.json", &app.build.settings)?;
            if let Some(icon) = &app.build.settings.icon {
                out.put("icon.png", icon.clone());
            }
            Ok(())
        },
        load: |app, i| {
            let mut s: crate::build_game::BuildSettings = i.json("settings.json")?;
            s.icon = i.get("icon.png").map(<[u8]>::to_vec);
            app.build.settings = s;
            app.build.after_undo();
            Ok(())
        },
        reset: |app| {
            app.build.settings = Default::default();
            app.build.after_undo();
        },
    },
    Section {
        key: "player",
        what: "the player",
        save: |app, out| out.json("player.json", &app.play.player),
        load: |app, i| {
            app.play.player = i.json("player.json")?;
            Ok(())
        },
        // Scenes saved before the player had a start spot played from the
        // camera; File > New scene starts at the spot (project/mod.rs).
        reset: |app| {
            app.play.player = crate::player::PlayerDoc {
                from_camera: true,
                ..Default::default()
            }
        },
    },
    Section {
        key: "prefabs",
        what: "the prefabs its copies come from",
        save: |app, out| {
            for g in &app.models.doc.groups.groups {
                let Some(p) = g.prefab.and_then(|id| app.prefabs.get(id)) else {
                    continue;
                };
                for (name, bytes) in p.to_file()?.entries {
                    out.put(&format!("{}/{name}", p.id), bytes);
                }
            }
            Ok(())
        },
        // A prefab the drawer lacks joins it, so its copies can follow it.
        load: |app, i| {
            let ids: std::collections::BTreeSet<u64> = i
                .starting_with("")
                .filter_map(|(name, _)| name.split_once('/')?.0.parse().ok())
                .collect();
            for id in ids {
                if app.prefabs.get(id).is_some() {
                    continue;
                }
                let mut f = SceneFile::default();
                let start = format!("{id}/");
                for (name, bytes) in i.starting_with(&start) {
                    f.put(name, bytes.to_vec());
                }
                let p = crate::prefabs::Prefab::from_file(&f)
                    .map_err(|e| format!("prefab {id}: {e}"))?;
                app.prefabs.keep(p)?;
            }
            Ok(())
        },
        reset: |_| {},
    },
    Section {
        key: "water",
        what: "lakes and rivers",
        save: |app, out| out.json("water.json", &app.water.doc),
        load: |app, i| {
            app.water.doc = i.json("water.json")?;
            Ok(())
        },
        reset: |app| app.water.doc = Default::default(),
    },
    // After objects: the record names the objects the rules placed.
    Section {
        key: "biomes",
        what: "biome rules",
        save: |app, out| {
            out.json("biomes.json", &app.biomes.doc)?;
            out.put("made.bin", app.biomes.made.to_bytes());
            Ok(())
        },
        load: |app, i| {
            let doc = i.json("biomes.json")?;
            let made = match i.get("made.bin") {
                Some(b) => tf_biome::Made::from_bytes(b)?,
                None => Default::default(),
            };
            app.biomes.opened(doc, made, &app.scatter.placements);
            Ok(())
        },
        reset: |app| {
            app.biomes.opened(
                Default::default(),
                Default::default(),
                &app.scatter.placements,
            )
        },
    },
    Section {
        key: "characters",
        what: "the character",
        save: characters::save,
        load: characters::load,
        reset: |app| {
            app.restore_characters(Default::default());
        },
    },
    Section {
        key: "models",
        what: "Model mode's models",
        save: models::save,
        load: models::load,
        reset: |app| app.models.doc = Default::default(),
    },
    Section {
        key: "physics",
        what: "physics settings",
        save: |app, out| out.json("objects.json", &app.physics.by_key),
        load: |app, i| {
            app.physics.by_key = i.json("objects.json")?;
            Ok(())
        },
        reset: |app| app.physics.by_key.clear(),
    },
    Section {
        key: "terrain_graph",
        what: "the terrain graph",
        save: |app, out| out.json("graph.json", &app.terrain_graph.doc),
        load: |app, i| {
            app.terrain_graph.doc = i.json("graph.json")?;
            app.terrain_graph.after_load();
            Ok(())
        },
        reset: |app| {
            app.terrain_graph.doc = Default::default();
            app.terrain_graph.after_load();
        },
    },
    Section {
        key: "ui",
        what: "the game's screens",
        save: |app, out| out.json("screens.json", &app.game_ui.doc),
        load: |app, i| {
            app.game_ui.doc = i.json("screens.json")?;
            app.game_ui.after_load();
            Ok(())
        },
        reset: |app| {
            app.game_ui.doc = Default::default();
            app.game_ui.after_load();
        },
    },
    Section {
        key: "logic",
        what: "game rules",
        save: |app, out| {
            out.json("behaviours.json", &app.logic.behaviours)?;
            out.json("controls.json", &app.logic.controls)?;
            out.json("layers.json", &app.logic.layers)
        },
        load: |app, i| {
            app.logic.behaviours = i.json("behaviours.json")?;
            // Scenes saved before controls existed have none.
            app.logic.controls = match i.get("controls.json") {
                Some(_) => i.json("controls.json")?,
                None => Vec::new(),
            };
            app.logic.layers = match i.get("layers.json") {
                Some(_) => i.json("layers.json")?,
                None => Default::default(),
            };
            app.logic
                .layers
                .names
                .resize(tf_physics::LAYERS as usize, String::new());
            app.logic.after_load();
            // Scripts from a file run only once the user says so.
            app.scripts = crate::csharp_ui::ScriptsState {
                untrusted: crate::csharp_ui::has_scripts(&app.logic.behaviours),
                ..Default::default()
            };
            Ok(())
        },
        reset: |app| {
            app.logic.behaviours.clear();
            app.logic.controls.clear();
            app.logic.layers = Default::default();
            app.logic.after_load();
            app.scripts = Default::default();
        },
    },
    Section {
        key: "painting",
        what: "painted textures on models",
        save: painting::save,
        load: painting::load,
        reset: |app| app.texpaint.clear_scene(),
    },
    Section {
        key: "effect",
        what: "the effect",
        save: |app, out| out.json("effect.json", &app.fx.effect),
        load: |app, i| {
            app.fx.effect = i.json("effect.json")?;
            Ok(())
        },
        reset: |app| app.fx.effect = Default::default(),
    },
    Section {
        key: "timeline",
        what: "the timeline",
        save: |app, out| out.json("sequence.json", &app.tl.seq),
        load: |app, i| {
            app.tl.seq = i.json("sequence.json")?;
            Ok(())
        },
        reset: |app| app.tl.seq = Default::default(),
    },
    Section {
        key: "sound",
        what: "the sound",
        save: sound::save,
        load: sound::load,
        reset: sound::reset,
    },
    Section {
        key: "view",
        what: "the camera and mode",
        save: view::save,
        load: view::load,
        reset: view::reset,
    },
];

/// Placed sounds, weather sound, the sound maker's sound, and every sound
/// file the scene uses (`sound/files/<name>`), so the scene opens anywhere.
mod sound {
    use super::*;

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        out.json("sound.json", &app.sound.doc)?;
        for name in app.used_sound_names() {
            if let Some(bytes) = app.sound.store.bytes(&name) {
                out.put(&format!("files/{name}"), bytes.to_vec());
            }
        }
        Ok(())
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        app.sound.doc = i.json("sound.json")?;
        let files: Vec<(String, Vec<u8>)> = i
            .starting_with("files/")
            .map(|(n, d)| (n.to_string(), d.to_vec()))
            .collect();
        for (name, bytes) in files {
            app.sound.store.insert(&name, bytes);
        }
        app.sound.after_history_step();
        Ok(())
    }

    pub fn reset(app: &mut EditorApp) {
        app.sound.silence(0.3);
        app.sound.doc = Default::default();
        app.sound.store.clear();
        app.sound.after_history_step();
        app.models.doc.picked_sounds.clear();
    }
}

/// For libraries shared by every scene (materials, textures): a scene that
/// does not hold them leaves the library as it is.
fn no_reset(_: &mut EditorApp) {}

/// Where a section writes its entries.
pub struct Out<'a> {
    pub(super) file: &'a mut SceneFile,
    pub(super) key: &'static str,
}

impl Out<'_> {
    pub fn put(&mut self, name: &str, data: Vec<u8>) {
        self.file.put(format!("{}/{name}", self.key), data);
    }

    pub fn json<T: Serialize + ?Sized>(&mut self, name: &str, value: &T) -> Result<(), String> {
        let data = serde_json::to_vec(value).map_err(|e| e.to_string())?;
        self.put(name, data);
        Ok(())
    }
}

/// A section's entries, to read back.
pub struct In<'a> {
    pub(super) file: &'a SceneFile,
    pub(super) key: &'static str,
}

impl In<'_> {
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.file.get(&format!("{}/{name}", self.key))
    }

    /// An entry that must be there.
    pub fn need(&self, name: &str) -> Result<&[u8], String> {
        self.get(name).ok_or_else(|| format!("{name} is missing"))
    }

    pub fn json<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        serde_json::from_slice(self.need(name)?).map_err(|e| format!("{name}: {e}"))
    }

    /// Entries whose names start with `start`, without it.
    pub fn starting_with<'s>(
        &'s self,
        start: &'s str,
    ) -> impl Iterator<Item = (&'s str, &'s [u8])> {
        self.file
            .section(self.key)
            .filter_map(move |(n, d)| n.strip_prefix(start).map(|rest| (rest, d)))
    }
}

/// Little-endian numbers in a byte list.
fn read_f32s(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if !bytes.len().is_multiple_of(4) {
        return Err("a list of numbers is cut off".into());
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect())
}

fn read_u16s(bytes: &[u8]) -> Result<Vec<u16>, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err("a list of numbers is cut off".into());
    }
    Ok(bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes(c.try_into().unwrap()))
        .collect())
}

mod terrain {
    use super::*;
    use serde::Deserialize;
    use tf_terrain::{Heightmap, PaintLayer, PaintLayers};

    /// The grid's shape and paint layer names; the numbers are in .bin entries.
    #[derive(Serialize, Deserialize)]
    struct Grid {
        width: usize,
        depth: usize,
        spacing: f32,
        layers: Vec<(String, [u8; 3])>,
        /// Each layer's fixed id, in the same order as `layers`. Scenes saved
        /// before layers had ids have none; their layers get 1, 2, 3...
        #[serde(default)]
        layer_ids: Vec<u32>,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let (h, p) = (&app.terrain, &app.paint);
        out.json(
            "grid.json",
            &Grid {
                width: h.width(),
                depth: h.depth(),
                spacing: h.spacing(),
                layers: p
                    .layers()
                    .iter()
                    .map(|l| (l.name.clone(), l.color))
                    .collect(),
                layer_ids: p.layers().iter().map(|l| l.id).collect(),
            },
        )?;
        out.put(
            "heights.bin",
            h.heights().iter().flat_map(|v| v.to_le_bytes()).collect(),
        );
        let mut weights = Vec::with_capacity(h.heights().len() * 2 * p.layers().len());
        for i in 0..p.layers().len() {
            weights.extend(p.layer_weights(i).iter().flat_map(|w| w.to_le_bytes()));
        }
        out.put("paint.bin", weights);
        Ok(())
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let grid: Grid = i.json("grid.json")?;
        let heights = read_f32s(i.need("heights.bin")?)?;
        let terrain = Heightmap::from_heights(grid.width, grid.depth, grid.spacing, heights)
            .ok_or("the height grid does not match its size")?;
        let layers: Vec<PaintLayer> = grid
            .layers
            .into_iter()
            .enumerate()
            .map(|(i, (name, color))| {
                let mut layer = PaintLayer::new(name, color);
                // A missing id stays 0, and from_parts then numbers them all.
                layer.id = grid.layer_ids.get(i).copied().unwrap_or(0);
                layer
            })
            .collect();
        let all = read_u16s(i.need("paint.bin")?)?;
        let n = grid.width * grid.depth;
        let weights: Vec<Vec<u16>> = all.chunks(n.max(1)).map(<[u16]>::to_vec).collect();
        let paint = PaintLayers::from_parts(grid.width, grid.depth, layers, weights)
            .ok_or("the ground paint does not match the terrain")?;
        app.terrain = terrain;
        app.paint = paint;
        app.keep_paint_layer_in_range();
        Ok(())
    }

    pub fn reset(app: &mut EditorApp) {
        app.terrain = crate::app::hilly_terrain(257);
        app.paint = PaintLayers::for_heightmap(&app.terrain);
        app.paint.auto_paint(&app.terrain);
        app.keep_paint_layer_in_range();
    }
}

mod materials {
    use super::*;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize)]
    pub struct Saved {
        /// File name without its extension; it is also the material's key
        /// in `uses.json`.
        pub file: String,
        pub material: tf_material::Material,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let list: Vec<Saved> = app
            .materials
            .library
            .iter()
            .map(|e| Saved {
                file: crate::material_uses::material_key(e),
                material: e.material.clone(),
            })
            .collect();
        out.json("library.json", &list)?;
        out.json("uses.json", &app.materials.uses.map)
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let list: Vec<Saved> = i.json("library.json")?;
        let uses: crate::material_uses::MaterialUses = i.json("uses.json")?;
        let problems = app
            .materials
            .merge_from_scene(list.into_iter().map(|s| (s.file, s.material)).collect());
        app.notices.extend(problems);
        app.materials.uses.map.extend(uses);
        Ok(())
    }
}

mod textures {
    use super::*;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize)]
    struct Saved {
        file: String,
        doc: tf_texture::TextureDoc,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let t = &app.textures;
        let list: Vec<Saved> = t
            .library
            .iter()
            .map(|e| Saved {
                file: file_stem(&e.file),
                doc: e.doc.clone(),
            })
            .collect();
        out.json("library.json", &list)?;
        // Painted layers live in picture files beside the texture; keep a
        // copy so the scene opens with them on another computer too.
        for e in &t.library {
            let dir = crate::textures::painted_dir(t.folder(), &e.doc.name);
            let Ok(files) = std::fs::read_dir(&dir) else {
                continue;
            };
            for f in files.flatten() {
                let path = f.path();
                if path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("png"))
                    && let Ok(bytes) = std::fs::read(&path)
                {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    out.put(&format!("painted/{}/{name}", file_stem(&e.file)), bytes);
                }
            }
        }
        Ok(())
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let list: Vec<Saved> = i.json("library.json")?;
        let mut painted = Vec::new();
        for s in &list {
            let dir = crate::textures::painted_dir(app.textures.folder(), &s.doc.name);
            let start = format!("painted/{}/", s.file);
            for (name, data) in i.starting_with(&start) {
                if !name.contains(['/', '\\']) && !name.starts_with('.') {
                    painted.push((dir.join(name), data.to_vec()));
                }
            }
        }
        let mut problems = Vec::new();
        for (path, data) in painted {
            let same = std::fs::read(&path).is_ok_and(|old| old == data);
            if !same {
                let r = path
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|_| std::fs::write(&path, data));
                if let Err(e) = r {
                    problems.push(format!("Could not write {}: {e}", path.display()));
                }
            }
        }
        problems.extend(
            app.textures
                .merge_from_scene(list.into_iter().map(|s| (s.file, s.doc)).collect()),
        );
        app.notices.extend(problems);
        Ok(())
    }

    fn file_stem(p: &std::path::Path) -> String {
        p.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

mod objects {
    use super::*;
    use serde::Deserialize;
    use std::collections::HashMap;
    use tf_scatter::{Placements, Pool};

    /// Placed objects and pools point at the `objects` list by index; the
    /// list holds Library keys, which stay the same from run to run.
    #[derive(Serialize, Deserialize)]
    struct Saved {
        objects: Vec<String>,
        placements: Placements,
        pools: Vec<Pool>,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let s = &app.scatter;
        let mut keys: Vec<String> = Vec::new();
        let mut index: HashMap<u32, u32> = HashMap::new();
        let mut slot = |id: u32| -> u32 {
            *index.entry(id).or_insert_with(|| {
                let key = s
                    .library
                    .get(tf_assets::AssetId(id))
                    .map(|a| a.key.clone())
                    .unwrap_or_default();
                keys.push(key);
                (keys.len() - 1) as u32
            })
        };
        let mut placements = s.placements.clone();
        placements.retain_mut(|i| {
            i.object = slot(i.object);
            true
        });
        let mut pools = s.pools.clone();
        for p in &mut pools {
            for e in &mut p.entries {
                e.object = slot(e.object);
            }
        }
        // Keep a copy of every model file the scene uses.
        for (n, key) in keys.iter().enumerate() {
            if let Some(path) = key.strip_prefix("file:")
                && let Ok(bytes) = std::fs::read(path)
            {
                let name = std::path::Path::new(path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                out.put(&format!("files/{n}/{name}"), bytes);
            }
        }
        out.json(
            "objects.json",
            &Saved {
                objects: keys,
                placements,
                pools,
            },
        )
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let saved: Saved = i.json("objects.json")?;
        let mut ids: Vec<Option<u32>> = Vec::with_capacity(saved.objects.len());
        let mut missing = Vec::new();
        for (n, key) in saved.objects.iter().enumerate() {
            let id = find_or_bring_back(app, i, n, key);
            if id.is_none() {
                missing.push(key.strip_prefix("file:").unwrap_or(key).to_string());
            }
            ids.push(id);
        }
        let map = |o: u32| ids.get(o as usize).copied().flatten();
        let mut placements = saved.placements;
        let before = placements.len();
        placements.retain_mut(|inst| match map(inst.object) {
            Some(id) => {
                inst.object = id;
                true
            }
            None => false,
        });
        let mut pools = saved.pools;
        for p in &mut pools {
            p.entries.retain_mut(|e| match map(e.object) {
                Some(id) => {
                    e.object = id;
                    true
                }
                None => false,
            });
        }
        let dropped = before - placements.len();
        if !missing.is_empty() {
            app.notices.push(format!(
                "Could not find these models, so {dropped} placed object{} using them were left out: {}.",
                if dropped == 1 { "" } else { "s" },
                missing.join(", ")
            ));
        }
        app.scatter.placements = placements;
        app.scatter.pools = pools;
        Ok(())
    }

    /// The Library id for `key`. A model file that is not in the Library is
    /// read from where it was, or from the copy in the scene file.
    fn find_or_bring_back(app: &mut EditorApp, i: &In<'_>, n: usize, key: &str) -> Option<u32> {
        if let Some(a) = app.scatter.library.by_key(key) {
            return Some(a.id.0);
        }
        let path = std::path::Path::new(key.strip_prefix("file:")?);
        if path.exists() {
            return app.scatter.import(path).ok().map(|id| id.0);
        }
        let start = format!("files/{n}/");
        let (name, data) = i.starting_with(&start).next()?;
        let name = std::path::Path::new(name).file_name()?;
        let target = app
            .project
            .work_dir
            .join(crate::scatter::MODELS_DIR)
            .join(name);
        if !target.exists() {
            std::fs::create_dir_all(target.parent()?).ok()?;
            std::fs::write(&target, data).ok()?;
        }
        app.scatter.import(&target).ok().map(|id| id.0)
    }

    pub fn reset(app: &mut EditorApp) {
        app.scatter.placements = Placements::default();
        app.scatter.pools = crate::scatter::starter_pools(&app.scatter.library);
    }
}

mod characters {
    use super::*;
    use crate::characters::{CharacterDoc, CharacterPlace, RigStep};
    use serde::Deserialize;
    use std::sync::Arc;
    use tf_anim::{Character, Markers, Pose};

    #[derive(Serialize, Deserialize)]
    struct Saved {
        character: Option<Character>,
        markers: Option<Markers>,
        pose: Option<Pose>,
        step: RigStep,
        skeleton_from_file: bool,
        /// Files saved before characters had a place have none.
        #[serde(default)]
        place: Option<CharacterPlace>,
        /// IK or FK per arm, leg and back. Older files start all in IK.
        #[serde(default)]
        chain_modes: tf_anim::controls::ChainModes,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let d = &app.chars.doc;
        out.json(
            "character.json",
            &Saved {
                character: d.character.as_deref().cloned(),
                markers: d.markers.clone(),
                pose: d.pose.clone(),
                step: d.step,
                skeleton_from_file: d.skeleton_from_file,
                place: d.place,
                chain_modes: d.chain_modes,
            },
        )
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let s: Saved = i.json("character.json")?;
        app.restore_characters(CharacterDoc {
            character: s.character.map(Arc::new),
            markers: s.markers,
            pose: s.pose,
            step: s.step,
            skeleton_from_file: s.skeleton_from_file,
            place: s.place,
            chain_modes: s.chain_modes,
        });
        Ok(())
    }
}

mod models {
    use super::*;
    use crate::modeling::ModelDoc;
    use crate::scene_groups::{Groups, GroupsView};
    use serde::Deserialize;
    use tf_model::ModelList;

    #[derive(Serialize, Deserialize)]
    struct Saved {
        list: ModelList,
        active: Option<u64>,
        /// Groups in the In the scene list. Files from before groups have none.
        #[serde(default, skip_serializing_if = "Groups::is_empty")]
        groups: Groups,
        /// Groups shut in the list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        shut_groups: Vec<u64>,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        let d = &app.models.doc;
        let groups = app.groups_for_saving();
        let shut_groups = app
            .models
            .groups_view
            .shut
            .iter()
            .copied()
            .filter(|g| groups.get(*g).is_some())
            .collect();
        out.json(
            "models.json",
            &Saved {
                list: d.list.clone(),
                active: d.active,
                groups,
                shut_groups,
            },
        )
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let s: Saved = i.json("models.json")?;
        let active = s.active.filter(|id| s.list.get(*id).is_some());
        app.models.doc = ModelDoc {
            list: s.list,
            active,
            groups: s.groups,
            ..Default::default()
        };
        app.models.groups_view = GroupsView {
            shut: s.shut_groups.into_iter().collect(),
            ..Default::default()
        };
        Ok(())
    }
}

/// Each painted model's layers and planes, under `<model id>/`, in the same
/// files "Save painting" writes.
mod painting {
    use super::*;
    use std::collections::BTreeSet;

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        for (id, project) in &app.texpaint.doc.projects {
            for (name, bytes) in tf_paint::save::to_files(project)? {
                out.put(&format!("{id}/{name}"), bytes);
            }
        }
        Ok(())
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let ids: BTreeSet<u64> = i
            .starting_with("")
            .filter_map(|(name, _)| name.split_once('/')?.0.parse().ok())
            .collect();
        for id in ids {
            let project =
                tf_paint::save::from_files(|n| i.get(&format!("{id}/{n}")).map(<[u8]>::to_vec))
                    .map_err(|e| format!("the painting of model {id}: {e}"))?;
            app.texpaint.doc.projects.insert(id, project);
        }
        Ok(())
    }
}

mod view {
    use super::*;
    use crate::layout::Mode;
    use serde::Deserialize;
    use tf_core::glam::Vec3;

    #[derive(Serialize, Deserialize)]
    struct Saved {
        mode: Mode,
        position: Vec3,
        yaw: f32,
        pitch: f32,
        fov_y: f32,
        speed: f32,
    }

    pub fn save(app: &EditorApp, out: &mut Out<'_>) -> Result<(), String> {
        // While looking through a shot camera, keep the free camera.
        let c = app.tl.free_camera.as_ref().unwrap_or(&app.camera);
        out.json(
            "view.json",
            &Saved {
                mode: app.mode,
                position: c.position,
                yaw: c.yaw,
                pitch: c.pitch,
                fov_y: c.fov_y,
                speed: c.speed,
            },
        )
    }

    pub fn load(app: &mut EditorApp, i: &In<'_>) -> Result<(), String> {
        let s: Saved = i.json("view.json")?;
        reset(app);
        app.set_mode(s.mode);
        let c = &mut app.camera;
        if s.position.is_finite() && s.yaw.is_finite() && s.pitch.is_finite() {
            c.position = s.position;
            c.yaw = s.yaw;
            c.pitch = s.pitch;
        }
        if (1.0..179.0).contains(&s.fov_y.to_degrees()) {
            c.fov_y = s.fov_y;
        }
        if s.speed.is_finite() && s.speed > 0.0 {
            c.speed = s.speed;
        }
        Ok(())
    }

    pub fn reset(app: &mut EditorApp) {
        app.tl.free_camera = None;
        crate::app::frame_camera(&mut app.camera, &app.terrain);
    }
}
