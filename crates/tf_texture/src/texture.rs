//! A texture as saved: its name, its size when baked and its node graph.

use crate::nodes::{TexNode, TexOp};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tf_graph::{Graph, NodeId};

/// Texture files end in this.
pub const FILE_EXTENSION: &str = "tftex";

/// Sizes a texture can be baked at, in pixels across (and down).
pub const RESOLUTIONS: [u32; 5] = [256, 512, 1024, 2048, 4096];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureDoc {
    pub name: String,
    /// Pixels across and down when baked and exported.
    pub resolution: u32,
    pub graph: Graph<TexNode>,
}

impl TextureDoc {
    /// A texture with only its Texture output.
    pub fn new(name: &str) -> Self {
        let mut graph = Graph::new();
        graph.add(TexNode::new(TexOp::output()), [600.0, 0.0]);
        Self {
            name: name.to_string(),
            resolution: 1024,
            graph,
        }
    }

    pub fn output_id(&self) -> Option<NodeId> {
        self.graph
            .nodes()
            .iter()
            .find(|n| n.kind.is_output())
            .map(|n| n.id)
    }

    /// Names of the painted layers this texture reads.
    pub fn painted_layers(&self) -> Vec<String> {
        self.graph
            .nodes()
            .iter()
            .filter_map(|n| match &n.kind.op {
                TexOp::PaintedLayer { name } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn to_text(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .expect("textures always turn into text")
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut t: TextureDoc = ron::from_str(text).map_err(|e| e.to_string())?;
        t.graph.repair();
        // Every texture needs exactly one output.
        if t.output_id().is_none() {
            t.graph.add(TexNode::new(TexOp::output()), [600.0, 0.0]);
        }
        if !RESOLUTIONS.contains(&t.resolution) {
            t.resolution = 1024;
        }
        Ok(t)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
        }
        std::fs::write(path, self.to_text())
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        Self::from_text(&text)
    }
}

/// A file-name-safe version of a name: letters, digits and underscores.
pub fn file_stem(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "texture".into() } else { s }
}

/// Every texture file in `dir` (made if missing), sorted by name.
pub fn load_folder(dir: &Path) -> Vec<(PathBuf, Result<TextureDoc, String>)> {
    let _ = std::fs::create_dir_all(dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == FILE_EXTENSION))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let t = TextureDoc::load(&p);
            (p, t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_and_keeps_one_output() {
        let t = crate::presets::build(crate::presets::Preset::Wood, "Oak floor");
        let back = TextureDoc::from_text(&t.to_text()).unwrap();
        assert_eq!(back, t);
        let mut empty = TextureDoc::new("x");
        let out = empty.output_id().unwrap();
        // Force-remove the output by rebuilding the graph without it.
        empty.graph = Graph::new();
        let back = TextureDoc::from_text(&empty.to_text()).unwrap();
        assert!(back.output_id().is_some());
        let _ = out;
    }

    #[test]
    fn stems_are_file_safe() {
        assert_eq!(file_stem("Mossy stone / wet"), "Mossy_stone_wet");
        assert_eq!(file_stem("***"), "texture");
    }
}
