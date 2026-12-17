use tf_terrain::{Heightmap, PaintLayers};

const MAX_STEPS: usize = 50;

/// The parts of the terrain a change touched, as they were before it.
/// Only what changed is kept, so paint strokes do not store heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub heights: Option<Heightmap>,
    pub paint: Option<PaintLayers>,
}

impl Snapshot {
    pub fn heights(h: Heightmap) -> Self {
        Self {
            heights: Some(h),
            paint: None,
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self {
            heights: None,
            paint: Some(p),
        }
    }

    #[cfg(test)]
    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self {
            heights: Some(h),
            paint: Some(p),
        }
    }

    /// Put this snapshot into the terrain and return what it replaced.
    fn swap_into(self, heights: &mut Heightmap, paint: &mut PaintLayers) -> Self {
        Self {
            heights: self.heights.map(|h| std::mem::replace(heights, h)),
            paint: self.paint.map(|p| std::mem::replace(paint, p)),
        }
    }
}

/// Undo/redo of terrain changes. Each entry keeps the parts of the terrain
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
    pub fn undo(&mut self, heights: &mut Heightmap, paint: &mut PaintLayers) -> Option<String> {
        let (label, before) = self.undo.pop()?;
        let after = before.swap_into(heights, paint);
        self.redo.push((label.clone(), after));
        Some(label)
    }

    /// Step forward again. Returns the name of the redone change.
    pub fn redo(&mut self, heights: &mut Heightmap, paint: &mut PaintLayers) -> Option<String> {
        let (label, after) = self.redo.pop()?;
        let before = after.swap_into(heights, paint);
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
        assert_eq!(h.undo(&mut cur, &mut p).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(1.0));
        assert_eq!(h.redo(&mut cur, &mut p).as_deref(), Some("Raise"));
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
        h.undo(&mut cur, &mut p);
        assert_eq!(p, paint(0));
        assert_eq!(cur, hm(5.0));
        h.redo(&mut cur, &mut p);
        assert_eq!(p, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(1.0), paint(0));
        h.push("Imported", Snapshot::both(cur.clone(), p.clone()));
        (cur, p) = (hm(9.0), paint(3));
        h.undo(&mut cur, &mut p);
        assert_eq!((cur.clone(), p.clone()), (hm(1.0), paint(0)));
        h.redo(&mut cur, &mut p);
        assert_eq!((cur, p), (hm(9.0), paint(3)));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(0.0), paint(0));
        h.push("A", Snapshot::heights(cur.clone()));
        h.undo(&mut cur, &mut p);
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
        assert_eq!(h.undo(&mut cur, &mut p), None);
        assert_eq!(cur, hm(3.0));
    }
}
