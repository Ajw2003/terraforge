//! A material asset: its graph plus how the surface is drawn. Saved as a
//! small text file (RON) with the `.tfmat` extension.

use crate::nodes::{MatNode, Op};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tf_graph::{Graph, InPin, NodeId, OutPin};

pub const FILE_EXTENSION: &str = "tfmat";

/// How the surface treats Opacity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceMode {
    /// Fully solid; Opacity is ignored.
    #[default]
    Solid,
    /// Blends with what is behind it (glass, water, smoke).
    SeeThrough,
    /// Either fully solid or fully gone, cut where Opacity is below the cut-out level (leaves, fences).
    CutOut,
}

impl SurfaceMode {
    pub const ALL: [SurfaceMode; 3] = [Self::Solid, Self::SeeThrough, Self::CutOut];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::SeeThrough => "See-through",
            Self::CutOut => "Cut out",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Solid => "Fully solid. Opacity is ignored. The fastest to draw.",
            Self::SeeThrough => {
                "Blends with what is behind it, using Opacity. For glass, water and smoke."
            }
            Self::CutOut => {
                "Each point is either solid or gone: gone where Opacity is below the cut-out level. For leaves, grass and fences."
            }
        }
    }
}

/// Who does the lighting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lighting {
    /// Lit like Unity URP's Lit shader: sun, sky, shine.
    #[default]
    Lit,
    /// Base colour plus Emissive is shown as it is: your nodes do the light,
    /// for example with Light on surface and Painted colours by light.
    Painted,
}

impl Lighting {
    pub const ALL: [Lighting; 2] = [Self::Lit, Self::Painted];

    pub fn label(self) -> &'static str {
        match self {
            Self::Lit => "Lit",
            Self::Painted => "Painted",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Lit => "Lit by the sun and sky like Unity's Lit shader. Right for most things.",
            Self::Painted => {
                "Shows Base colour plus Emissive as they are, so your nodes decide light and shade. For toon and painted materials."
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    pub name: String,
    pub graph: Graph<MatNode>,
    pub surface: SurfaceMode,
    /// Draw the back of faces too (leaves, paper, cloth).
    pub two_sided: bool,
    /// For Cut out: Opacity below this is cut away.
    pub cutout_level: f32,
    /// Lit like URP Lit, or Painted (the graph does its own light).
    pub lighting: Lighting,
}

impl Default for Material {
    fn default() -> Self {
        Self::new("New material")
    }
}

impl Material {
    /// A material with its output and a colour already linked to Base colour,
    /// so there is something to change straight away.
    pub fn new(name: &str) -> Self {
        let mut graph = Graph::new();
        let out = graph.add(MatNode::new(Op::Output), [0.0, 0.0]);
        let colour = graph.add(
            MatNode::new(Op::Colour {
                rgb: [0.6, 0.45, 0.3],
                unity_setting: Some("Colour".into()),
            }),
            [-260.0, 0.0],
        );
        graph
            .connect(
                OutPin {
                    node: colour,
                    pin: 0,
                },
                InPin { node: out, pin: 0 },
            )
            .expect("fresh nodes link");
        Self {
            name: name.to_string(),
            graph,
            surface: SurfaceMode::Solid,
            two_sided: false,
            cutout_level: 0.5,
            lighting: Lighting::Lit,
        }
    }

    /// The Material output node. Added back if a hand-edited file lost it.
    pub fn output(&mut self) -> NodeId {
        if let Some(id) = self.output_id() {
            return id;
        }
        self.graph.add(MatNode::new(Op::Output), [0.0, 0.0])
    }

    pub fn output_id(&self) -> Option<NodeId> {
        self.graph
            .nodes()
            .iter()
            .find(|n| n.kind.op == Op::Output)
            .map(|n| n.id)
    }

    /// True if anything in the material changes over time.
    pub fn moves(&self) -> bool {
        self.graph.nodes().iter().any(|n| n.kind.op.moves())
    }

    pub fn to_text(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .expect("materials always serialise")
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut m: Material = ron::from_str(text).map_err(|e| e.to_string())?;
        m.graph.repair();
        m.output();
        Ok(m)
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
            .map_err(|e| format!("{} is not a material file: {e}", path.display()))
    }
}

/// A file name made from a material name: letters, digits, spaces become `_`.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "material".into() } else { s }
}

/// Every material in a folder, sorted by name. Files that cannot be read are
/// returned as errors so the editor can say which.
pub fn load_folder(dir: &Path) -> Vec<(PathBuf, Result<Material, String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == FILE_EXTENSION))
        .map(|p| {
            let m = Material::load(&p);
            (p, m)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_text() {
        let m = Material::new("Wet stone");
        let back = Material::from_text(&m.to_text()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn loading_adds_a_missing_output() {
        let mut m = Material::new("x");
        let text = m.to_text();
        let out = m.output_id().unwrap();
        // A hand-edited file without the output node still loads.
        let mut g = m.graph.clone();
        g.nodes_mut().iter_mut().for_each(|n| {
            if n.id == out {
                n.kind = MatNode::new(Op::Time { speed: 1.0 });
            }
        });
        m.graph = g;
        let back = Material::from_text(&m.to_text()).unwrap();
        assert!(back.output_id().is_some());
        assert!(Material::from_text(&text).is_ok());
    }

    #[test]
    fn file_stems_are_safe() {
        assert_eq!(file_stem("Wet stone / v2"), "Wet_stone___v2");
        assert_eq!(file_stem("  "), "material");
    }
}
