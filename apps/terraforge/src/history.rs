use crate::characters::CharacterDoc;
use tf_terrain::{Heightmap, PaintLayers};
use tf_timeline::Sequence;

const MAX_STEPS: usize = 50;

/// The parts of the project a change touched, as they were before it.
/// Only what changed is kept, so paint strokes do not store heights.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub heights: Option<Heightmap>,
    pub paint: Option<PaintLayers>,
    /// Characters mode. The model itself is shared (`Arc`), so a pose
    /// change does not copy the mesh.
    pub characters: Option<Box<CharacterDoc>>,
    /// Animate mode: the whole sequence (keys and clips are small).
    pub timeline: Option<Box<Sequence>>,
}

/// Which parts of the project an undo or redo changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub terrain: bool,
    pub characters: bool,
    pub timeline: bool,
}

impl Snapshot {
    pub fn heights(h: Heightmap) -> Self {
        Self {
            heights: Some(h),
            ..Self::default()
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self {
            paint: Some(p),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self {
            heights: Some(h),
            paint: Some(p),
            ..Self::default()
        }
    }

    pub fn characters(doc: CharacterDoc) -> Self {
        Self {
            characters: Some(Box::new(doc)),
            ..Self::default()
        }
    }

    pub fn timeline(seq: Sequence) -> Self {
        Self {
            timeline: Some(Box::new(seq)),
            ..Self::default()
        }
    }

    /// The parts of the project that undoing this step changes.
    pub fn touched(&self) -> Touched {
        Touched {
            terrain: self.heights.is_some() || self.paint.is_some(),
            characters: self.characters.is_some(),
            timeline: self.timeline.is_some(),
        }
    }

    /// Put this snapshot into the project and return what it replaced.
    fn swap_into(self, to: &mut Parts) -> Self {
        Self {
            heights: self.heights.map(|h| std::mem::replace(to.heights, h)),
            paint: self.paint.map(|p| std::mem::replace(to.paint, p)),
            characters: self
                .characters
                .map(|c| Box::new(std::mem::replace(to.characters, *c))),
            timeline: self
                .timeline
                .map(|t| Box::new(std::mem::replace(to.timeline, *t))),
        }
    }
}

/// The parts of the project that undo and redo can swap.
pub struct Parts<'a> {
    pub heights: &'a mut Heightmap,
    pub paint: &'a mut PaintLayers,
    pub characters: &'a mut CharacterDoc,
    pub timeline: &'a mut Sequence,
}

/// Undo/redo of changes. Each entry keeps the parts of the project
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

    /// Step back. Returns the name of the undone change and what it touched.
    pub fn undo(&mut self, to: &mut Parts) -> Option<(String, Touched)> {
        let (label, before) = self.undo.pop()?;
        let touched = before.touched();
        let after = before.swap_into(to);
        self.redo.push((label.clone(), after));
        Some((label, touched))
    }

    /// Step forward again. Returns the name of the redone change and what it touched.
    pub fn redo(&mut self, to: &mut Parts) -> Option<(String, Touched)> {
        let (label, after) = self.redo.pop()?;
        let touched = after.touched();
        let before = after.swap_into(to);
        self.undo.push((label.clone(), before));
        Some((label, touched))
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

    fn undo(h: &mut History, cur: &mut Heightmap, p: &mut PaintLayers) -> Option<String> {
        let mut c = CharacterDoc::default();
        let mut t = Sequence::default();
        let mut parts = Parts {
            heights: cur,
            paint: p,
            characters: &mut c,
            timeline: &mut t,
        };
        h.undo(&mut parts).map(|(label, _)| label)
    }

    fn redo(h: &mut History, cur: &mut Heightmap, p: &mut PaintLayers) -> Option<String> {
        let mut c = CharacterDoc::default();
        let mut t = Sequence::default();
        let mut parts = Parts {
            heights: cur,
            paint: p,
            characters: &mut c,
            timeline: &mut t,
        };
        h.redo(&mut parts).map(|(label, _)| label)
    }

    #[test]
    fn character_steps_leave_the_terrain_alone() {
        use crate::characters::RigStep;
        let mut h = History::default();
        let (mut cur, mut p) = (hm(4.0), paint(1));
        let mut doc = CharacterDoc::default();
        let mut seq = Sequence::default();
        h.push("Posed", Snapshot::characters(doc.clone()));
        doc.step = RigStep::Play;
        let chars = Touched {
            characters: true,
            ..Touched::default()
        };
        let mut parts = Parts {
            heights: &mut cur,
            paint: &mut p,
            characters: &mut doc,
            timeline: &mut seq,
        };
        assert_eq!(h.undo(&mut parts), Some(("Posed".into(), chars)));
        assert_eq!(doc.step, CharacterDoc::default().step);
        assert_eq!((cur.clone(), p.clone()), (hm(4.0), paint(1)));
        let mut parts = Parts {
            heights: &mut cur,
            paint: &mut p,
            characters: &mut doc,
            timeline: &mut seq,
        };
        assert_eq!(h.redo(&mut parts), Some(("Posed".into(), chars)));
        assert_eq!(doc.step, RigStep::Play);
    }

    #[test]
    fn timeline_steps_leave_everything_else_alone() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(4.0), paint(1));
        let mut doc = CharacterDoc::default();
        let mut seq = Sequence::default();
        h.push("Made the shot longer", Snapshot::timeline(seq.clone()));
        seq.length = 20.0;
        let only = Touched {
            timeline: true,
            ..Touched::default()
        };
        let mut parts = Parts {
            heights: &mut cur,
            paint: &mut p,
            characters: &mut doc,
            timeline: &mut seq,
        };
        assert_eq!(h.undo(&mut parts).map(|x| x.1), Some(only));
        assert_eq!(seq.length, 10.0);
        let mut parts = Parts {
            heights: &mut cur,
            paint: &mut p,
            characters: &mut doc,
            timeline: &mut seq,
        };
        h.redo(&mut parts);
        assert_eq!(seq.length, 20.0);
        assert_eq!((cur, p), (hm(4.0), paint(1)));
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut cur = hm(1.0);
        let mut p = paint(0);
        h.push("Raise", Snapshot::heights(cur.clone()));
        cur = hm(2.0);
        assert_eq!(undo(&mut h, &mut cur, &mut p).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(1.0));
        assert_eq!(redo(&mut h, &mut cur, &mut p).as_deref(), Some("Raise"));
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
        undo(&mut h, &mut cur, &mut p);
        assert_eq!(p, paint(0));
        assert_eq!(cur, hm(5.0));
        redo(&mut h, &mut cur, &mut p);
        assert_eq!(p, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(1.0), paint(0));
        h.push("Imported", Snapshot::both(cur.clone(), p.clone()));
        (cur, p) = (hm(9.0), paint(3));
        undo(&mut h, &mut cur, &mut p);
        assert_eq!((cur.clone(), p.clone()), (hm(1.0), paint(0)));
        redo(&mut h, &mut cur, &mut p);
        assert_eq!((cur, p), (hm(9.0), paint(3)));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let (mut cur, mut p) = (hm(0.0), paint(0));
        h.push("A", Snapshot::heights(cur.clone()));
        undo(&mut h, &mut cur, &mut p);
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
        assert_eq!(undo(&mut h, &mut cur, &mut p), None);
        assert_eq!(cur, hm(3.0));
    }
}
