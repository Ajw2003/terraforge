//! One model's painting, and the paintings of every model.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::bake::BakeSettings;
use crate::brush::StrokeDiff;
use crate::channel::Channel;
use crate::fill::FillSource;
use crate::layer::{Fill, Layer, LayerKind, Values};
use crate::plane::Plane;

/// Texture sizes on offer, texels across.
pub const RESOLUTIONS: [usize; 4] = [512, 1024, 2048, 4096];

/// Which plane of a layer: one of its channels, or its mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Channel(Channel),
    Mask,
}

impl Part {
    pub fn comps(self) -> usize {
        match self {
            Part::Channel(c) => c.comps(),
            Part::Mask => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Texels across the square texture.
    pub resolution: usize,
    /// Bottom first.
    pub layers: Vec<Layer>,
    pub next_id: u64,
    /// The layer the brush paints on.
    pub active: Option<u64>,
    /// Paint on the active layer's mask instead of its channels.
    pub on_mask: bool,
    /// How strongly painted height bumps show in the normal map.
    pub bump_depth: f32,
    pub bake: BakeSettings,
}

impl Project {
    /// A new painting: a plain grey base fill and an empty paint layer on it.
    pub fn new(resolution: usize) -> Self {
        let mut p = Self {
            resolution,
            layers: Vec::new(),
            next_id: 0,
            active: None,
            on_mask: false,
            bump_depth: 1.0,
            bake: BakeSettings::default(),
        };
        let base = Fill {
            source: FillSource::Plain,
            values: Values {
                base_colour: [0.55, 0.55, 0.55],
                roughness: 0.6,
                ..Values::default()
            },
            ..Fill::default()
        };
        p.add_layer(Layer::fill("Base", base));
        p.add_layer(Layer::paint("Paint"));
        p
    }

    /// Put a layer above the active one (or on top) and make it active.
    /// Returns its id.
    pub fn add_layer(&mut self, mut layer: Layer) -> u64 {
        self.next_id += 1;
        layer.id = self.next_id;
        let at = self
            .active
            .and_then(|a| self.index_of(a))
            .map_or(self.layers.len(), |i| i + 1);
        self.layers.insert(at, layer);
        self.active = Some(self.next_id);
        self.on_mask = false;
        self.next_id
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    pub fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: u64) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    pub fn active_layer(&self) -> Option<&Layer> {
        self.active.and_then(|id| self.layer(id))
    }

    /// Take a layer out. The one below (or above) becomes active.
    pub fn remove_layer(&mut self, id: u64) -> Option<Layer> {
        let i = self.index_of(id)?;
        let l = self.layers.remove(i);
        if self.active == Some(id) {
            self.active = self
                .layers
                .get(i.saturating_sub(1))
                .or(self.layers.first())
                .map(|l| l.id);
            self.on_mask = false;
        }
        Some(l)
    }

    /// Move a layer one place up (towards the top) or down.
    pub fn move_layer(&mut self, id: u64, up: bool) -> bool {
        let Some(i) = self.index_of(id) else {
            return false;
        };
        let j = if up { i + 1 } else { i.wrapping_sub(1) };
        if j >= self.layers.len() {
            return false;
        }
        self.layers.swap(i, j);
        true
    }

    /// A copy of a layer above it, with its own planes.
    pub fn duplicate_layer(&mut self, id: u64) -> Option<u64> {
        let mut copy = self.layer(id)?.clone();
        copy.name = format!("{} copy", copy.name);
        self.active = Some(id);
        Some(self.add_layer(copy))
    }

    /// Change the texture size. Painted planes are stretched to fit.
    pub fn set_resolution(&mut self, size: usize) {
        if size == self.resolution {
            return;
        }
        self.resolution = size;
        for l in &mut self.layers {
            resize_planes(l, size);
        }
    }

    /// Add a layer copied from a project of `from` texels across (this one
    /// or another model's), above the active layer. Its painted planes are
    /// stretched to this project's size. Returns its new id.
    pub fn paste_layer(&mut self, mut layer: Layer, from: usize) -> u64 {
        if from != self.resolution {
            resize_planes(&mut layer, self.resolution);
        }
        self.add_layer(layer)
    }

    /// The plane behind `part` of layer `id`, if it has been made.
    pub fn plane(&self, id: u64, part: Part) -> Option<&Arc<Plane>> {
        let l = self.layer(id)?;
        match part {
            Part::Channel(c) => match &l.kind {
                LayerKind::Paint { planes } => planes.get(&c),
                LayerKind::Fill(_) => None,
            },
            Part::Mask => l.mask.as_ref()?.painted.as_ref(),
        }
    }

    /// Swap the plane behind `part` of layer `id` (None takes it away).
    /// Returns what was there. Does nothing for a fill layer's channels or
    /// a layer without a mask.
    pub fn replace_plane(
        &mut self,
        id: u64,
        part: Part,
        plane: Option<Arc<Plane>>,
    ) -> Option<Arc<Plane>> {
        let l = self.layer_mut(id)?;
        match part {
            Part::Channel(c) => match &mut l.kind {
                LayerKind::Paint { planes } => match plane {
                    Some(p) => planes.insert(c, p),
                    None => planes.remove(&c),
                },
                LayerKind::Fill(_) => None,
            },
            Part::Mask => {
                let m = l.mask.as_mut()?;
                std::mem::replace(&mut m.painted, plane)
            }
        }
    }

    /// Names of layers, top first, for lists.
    pub fn names(&self) -> Vec<String> {
        self.layers.iter().rev().map(|l| l.name.clone()).collect()
    }
}

/// The paintings of every model, by model id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintDoc {
    pub projects: BTreeMap<u64, Project>,
}

/// What undo keeps for a painting change: the whole paint document for
/// layer and setting changes (planes are shared, so this is cheap), or
/// just the tiles a brush stroke changed.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintUndo {
    Whole(Box<PaintDoc>),
    Stroke { model: u64, diff: StrokeDiff },
}

impl PaintUndo {
    /// Put this back into `doc`, and return what undoes that.
    pub fn swap(self, doc: &mut PaintDoc) -> PaintUndo {
        match self {
            PaintUndo::Whole(d) => PaintUndo::Whole(Box::new(std::mem::replace(doc, *d))),
            PaintUndo::Stroke { model, mut diff } => {
                if let Some(p) = doc.projects.get_mut(&model) {
                    diff.swap(p);
                }
                PaintUndo::Stroke { model, diff }
            }
        }
    }

    /// The one model a stroke changed (None: maybe all of them).
    pub fn model(&self) -> Option<u64> {
        match self {
            PaintUndo::Whole(_) => None,
            PaintUndo::Stroke { model, .. } => Some(*model),
        }
    }
}

/// Stretch the painted planes and painted mask of `l` to `size` texels.
fn resize_planes(l: &mut Layer, size: usize) {
    if let LayerKind::Paint { planes } = &mut l.kind {
        for p in planes.values_mut() {
            *p = Arc::new(p.resized(size));
        }
    }
    if let Some(m) = &mut l.mask
        && let Some(p) = &mut m.painted
    {
        *p = Arc::new(p.resized(size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_add_above_the_active_one() {
        let mut p = Project::new(64);
        assert_eq!(p.layers.len(), 2);
        let base = p.layers[0].id;
        p.active = Some(base);
        let id = p.add_layer(Layer::paint("Middle"));
        assert_eq!(p.index_of(id), Some(1));
        assert_eq!(p.active, Some(id));
        assert!(p.move_layer(id, true));
        assert_eq!(p.index_of(id), Some(2));
        assert!(!p.move_layer(id, true));
        p.remove_layer(id);
        assert_eq!(p.layers.len(), 2);
        assert!(p.active.is_some());
    }

    #[test]
    fn a_pasted_layer_fits_the_other_projects_size() {
        let mut from = Project::new(8);
        let paint = from.layers[1].id;
        from.replace_plane(
            paint,
            Part::Channel(Channel::Roughness),
            Some(Arc::new(Plane::new(8, 1))),
        );
        let copied = from.layer(paint).unwrap().clone();
        let mut to = Project::new(32);
        let before = to.layers.len();
        let id = to.paste_layer(copied, from.resolution);
        assert_eq!(to.layers.len(), before + 1);
        assert_eq!(to.active, Some(id));
        assert_eq!(
            to.plane(id, Part::Channel(Channel::Roughness))
                .unwrap()
                .size,
            32
        );
        // The project it was copied from is left alone.
        assert_eq!(
            from.plane(paint, Part::Channel(Channel::Roughness))
                .unwrap()
                .size,
            8
        );
    }

    #[test]
    fn planes_swap_in_and_out() {
        let mut p = Project::new(8);
        let paint = p.layers[1].id;
        let old = p.replace_plane(
            paint,
            Part::Channel(Channel::Roughness),
            Some(Arc::new(Plane::new(8, 2))),
        );
        assert!(old.is_none());
        assert!(p.plane(paint, Part::Channel(Channel::Roughness)).is_some());
        p.set_resolution(16);
        assert_eq!(
            p.plane(paint, Part::Channel(Channel::Roughness))
                .unwrap()
                .size,
            16
        );
        // The base fill has no planes of its own.
        let base = p.layers[0].id;
        assert!(
            p.replace_plane(base, Part::Channel(Channel::Roughness), None)
                .is_none()
        );
    }
}
