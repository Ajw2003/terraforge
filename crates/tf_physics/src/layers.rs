//! Layers, as Unity's: every thing is on one of 32 layers, the project
//! names them and says which pairs don't touch (Unity's layer collision
//! matrix), and rays and overlaps can look at some layers only.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// How many layers there are, as in Unity.
pub const LAYERS: u8 = 32;
/// Unity's Ignore Raycast layer: rays don't see it unless asked to.
pub const IGNORE_RAYCAST: u8 = 2;
/// Unity's `Physics.DefaultRaycastLayers`: every layer but Ignore Raycast.
pub const DEFAULT_RAYCAST: u32 = !(1 << IGNORE_RAYCAST);
/// Unity's `Physics.AllLayers`.
pub const ALL_LAYERS: u32 = u32::MAX;

/// The project's layer names and which layers don't touch each other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    /// One name per layer, 32 of them; an empty name is an unused layer.
    pub names: Vec<String>,
    /// Pairs of layers that pass through each other, smaller first.
    pub ignore: BTreeSet<(u8, u8)>,
}

impl Default for Layers {
    /// Unity's built-in layers.
    fn default() -> Self {
        let mut names = vec![String::new(); LAYERS as usize];
        for (i, n) in [
            (0, "Default"),
            (1, "TransparentFX"),
            (2, "Ignore Raycast"),
            (4, "Water"),
            (5, "UI"),
        ] {
            names[i] = n.into();
        }
        Self {
            names,
            ignore: BTreeSet::new(),
        }
    }
}

impl Layers {
    /// Unity's built-in layers can't be renamed.
    pub fn built_in(layer: u8) -> bool {
        matches!(layer, 0 | 1 | 2 | 4 | 5)
    }

    /// The layer's name, or "" for an unused or unknown layer.
    pub fn name(&self, layer: u8) -> &str {
        self.names.get(layer as usize).map_or("", String::as_str)
    }

    /// Unity's `LayerMask.NameToLayer`: the layer with this name.
    pub fn layer(&self, name: &str) -> Option<u8> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        (0..LAYERS).find(|&l| self.name(l).eq_ignore_ascii_case(name))
    }

    /// Unity's `LayerMask.GetMask`: the layers with these names, as bits.
    /// Unknown names add nothing.
    pub fn mask<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> u32 {
        names
            .into_iter()
            .filter_map(|n| self.layer(n))
            .fold(0, |m, l| m | 1 << l)
    }

    /// Whether things on layers `a` and `b` touch.
    pub fn touch(&self, a: u8, b: u8) -> bool {
        !self.ignore.contains(&(a.min(b), a.max(b)))
    }

    /// Unity's `Physics.IgnoreLayerCollision`.
    pub fn set_ignore(&mut self, a: u8, b: u8, ignore: bool) {
        if a >= LAYERS || b >= LAYERS {
            return;
        }
        let pair = (a.min(b), a.max(b));
        if ignore {
            self.ignore.insert(pair);
        } else {
            self.ignore.remove(&pair);
        }
    }

    /// The layers a thing on `layer` touches, as bits.
    pub fn touches(&self, layer: u8) -> u32 {
        (0..LAYERS)
            .filter(|&o| self.touch(layer, o))
            .fold(0, |m, o| m | 1 << o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unitys_layers_names_and_masks() {
        let mut l = Layers::default();
        assert_eq!(l.layer("Water"), Some(4));
        assert_eq!(l.layer("ignore raycast"), Some(2));
        assert_eq!(l.layer("Nope"), None);
        l.names[8] = "Enemy".into();
        assert_eq!(l.mask(["Default", "Enemy", "Nope"]), 1 | 1 << 8);
        assert_eq!(DEFAULT_RAYCAST & 1 << 2, 0);
        assert!(l.touch(8, 0));
        l.set_ignore(8, 0, true);
        assert!(!l.touch(0, 8) && !l.touch(8, 0));
        assert_eq!(l.touches(8), !1);
        l.set_ignore(0, 8, false);
        assert!(l.touch(8, 0));
    }
}
