use crate::materials::MaterialEntry;
use tf_terrain::{Heightmap, PaintLayers};

const MAX_STEPS: usize = 50;

/// The parts of the project a change touched, as they were before it.
/// Only what changed is kept, so paint strokes do not store heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub heights: Option<Heightmap>,
    pub paint: Option<PaintLayers>,
    /// The whole material library (materials are small).
    pub materials: Option<Vec<MaterialEntry>>,
}

impl Snapshot {
    pub fn heights(h: Heightmap) -> Self {
        Self {
            heights: Some(h),
            paint: None,
            materials: None,
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self {
            heights: None,
            paint: Some(p),
            materials: None,
        }
    }

    #[cfg(test)]
    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self {
            heights: Some(h),
            paint: Some(p),
            materials: None,
        }
    }

    pub fn materials(m: Vec<MaterialEntry>) -> Self {
        Self {
            heights: None,
            paint: None,
            materials: Some(m),
        }
    }

    /// Put this snapshot into the project and return what it replaced.
    fn swap_into(self, parts: Parts<'_>) -> Self {
        Self {
            heights: self.heights.map(|h| std::mem::replace(parts.heights, h)),
            paint: self.paint.map(|p| std::mem::replace(parts.paint, p)),
            materials: self
                .materials
                .map(|m| std::mem::replace(parts.materials, m)),
        }
    }
}

/// Everything undo can change.
pub struct Parts<'a> {
    pub heights: &'a mut Heightmap,
    pub paint: &'a mut PaintLayers,
    pub materials: &'a mut Vec<MaterialEntry>,
}

/// Undo/redo of terrain and material changes. Each entry keeps the parts of the terrain
/// a change touched as they were before it, plus a plain name for the change.
#[derive(Default)]
pub struct History {
    undo: Vec<(String, Snapshot)>,
    redo: Vec<(String, Snapshot)>,
}

impl History {
    /// Record a change. `before` is the terrain before it happened.
    pub fn push(&mut self, label: impl Into<String>, before: Snapshot) {
        self.undo.push((label.into(), before));
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Step back. Returns the name of the undone change.
    pub fn undo(&mut self, parts: Parts<'_>) -> Option<String> {
        let (label, before) = self.undo.pop()?;
        let after = before.swap_into(parts);
        self.redo.push((label.clone(), after));
        Some(label)
    }

    /// Step forward again. Returns the name of the redone change.
    pub fn redo(&mut self, parts: Parts<'_>) -> Option<String> {
        let (label, after) = self.redo.pop()?;
        let before = after.swap_into(parts);
        self.undo.push((label.clone(), before));
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Names of past changes, newest first.
    pub fn recent(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().rev().map(|(l, _)| l.as_str())
    }

    /// Names of undone changes that can be redone, next one first.
    pub fn upcoming(&self) -> impl Iterator<Item = &str> {
        self.redo.iter().rev().map(|(l, _)| l.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hm(h: f32) -> Heightmap {
        let mut m = Heightmap::flat(2, 2, 1.0);
        m.set(0, 0, h);
        m
    }

    fn parts<'a>(heights: &'a mut Heightmap, paint: &'a mut PaintLayers) -> Parts<'a> {
        Parts {
            heights,
            paint,
            materials: Box::leak(Box::default()),
        }
    }

    #[test]
    fn material_undo_leaves_terrain_alone() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(1.0), paint(0));
        let mut mats = vec![crate::materials::MaterialEntry::new_in(
            std::path::Path::new("m"),
            "Bark",
        )];
        h.push("Added node", Snapshot::materials(mats.clone()));
        mats[0].material.name = "Moss".into();
        let undo = |h: &mut History, m: &mut Vec<_>, c: &mut Heightmap, p: &mut PaintLayers| {
            h.undo(Parts {
                heights: c,
                paint: p,
                materials: m,
            })
        };
        assert!(undo(&mut h, &mut mats, &mut cur, &mut p).is_some());
        assert_eq!(mats[0].material.name, "Bark");
        assert_eq!(cur, hm(1.0));
        h.redo(Parts {
            heights: &mut cur,
            paint: &mut p,
            materials: &mut mats,
        });
        assert_eq!(mats[0].material.name, "Moss");
    }

    fn paint(layer: usize) -> PaintLayers {
        let mut p = PaintLayers::for_heightmap(&hm(0.0));
        p.fill(layer);
        p
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut cur = hm(1.0);
        let mut p = paint(0);
        h.push("Raise", Snapshot::heights(cur.clone()));
        cur = hm(2.0);
        assert_eq!(h.undo(parts(&mut cur, &mut p)).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(1.0));
        assert_eq!(h.redo(parts(&mut cur, &mut p)).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn paint_undo_leaves_heights_alone() {
        let mut h = History::default();
        let mut cur = hm(5.0);
        let mut p = paint(0);
        h.push("Painted Rock", Snapshot::paint(p.clone()));
        p = paint(2);
        h.undo(parts(&mut cur, &mut p));
        assert_eq!(p, paint(0));
        assert_eq!(cur, hm(5.0));
        h.redo(parts(&mut cur, &mut p));
        assert_eq!(p, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(1.0), paint(0));
        h.push("Imported", Snapshot::both(cur.clone(), p.clone()));
        (cur, p) = (hm(9.0), paint(3));
        h.undo(parts(&mut cur, &mut p));
        assert_eq!((cur.clone(), p.clone()), (hm(1.0), paint(0)));
        h.redo(parts(&mut cur, &mut p));
        assert_eq!((cur, p), (hm(9.0), paint(3)));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(0.0), paint(0));
        h.push("A", Snapshot::heights(cur.clone()));
        h.undo(parts(&mut cur, &mut p));
        h.push("B", Snapshot::heights(cur.clone()));
        assert!(!h.can_redo());
    }

    #[test]
    fn keeps_at_most_max_steps() {
        let mut h = History::default();
        for i in 0..MAX_STEPS + 10 {
            h.push(format!("{i}"), Snapshot::heights(hm(0.0)));
        }
        assert_eq!(h.recent().count(), MAX_STEPS);
        assert_eq!(h.recent().next(), Some("59"));
    }

    #[test]
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(3.0), paint(0));
        assert_eq!(h.undo(parts(&mut cur, &mut p)), None);
        assert_eq!(cur, hm(3.0));
    }
}
