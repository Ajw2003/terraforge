use tf_select::{Clipboard, Selection};
use tf_terrain::{Heightmap, PaintLayers};

const MAX_STEPS: usize = 50;

/// The part of the project one undo step puts back, as it was before the change.
#[derive(Clone, Debug, PartialEq)]
pub enum Snapshot {
    /// The parts of the terrain a change touched. Only what changed is
    /// kept, so paint strokes do not store heights.
    Terrain {
        heights: Option<Heightmap>,
        paint: Option<PaintLayers>,
    },
    /// What was selected.
    Selection(Selection),
    /// What Copy had taken (None: nothing copied yet).
    Clipboard(Option<Clipboard>),
    /// One step that changed several parts at once, such as a paste.
    Many(Vec<Snapshot>),
}

impl Snapshot {
    pub fn heights(h: Heightmap) -> Self {
        Self::Terrain {
            heights: Some(h),
            paint: None,
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self::Terrain {
            heights: None,
            paint: Some(p),
        }
    }

    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self::Terrain {
            heights: Some(h),
            paint: Some(p),
        }
    }
}

/// Put the kept parts of a terrain snapshot into the terrain and return
/// what they replaced, as a snapshot of the same parts.
pub fn swap_terrain(
    kept_heights: Option<Heightmap>,
    kept_paint: Option<PaintLayers>,
    heights: &mut Heightmap,
    paint: &mut PaintLayers,
) -> Snapshot {
    Snapshot::Terrain {
        heights: kept_heights.map(|h| std::mem::replace(heights, h)),
        paint: kept_paint.map(|p| std::mem::replace(paint, p)),
    }
}

/// The one undo/redo list for every kind of change. Each entry keeps what
/// changed as it was before the change, plus a plain name for the change.
#[derive(Default)]
pub struct History {
    undo: Vec<(String, Snapshot)>,
    redo: Vec<(String, Snapshot)>,
}

impl History {
    /// Record a change. `before` is that part of the project before it happened.
    pub fn push(&mut self, label: impl Into<String>, before: Snapshot) {
        self.undo.push((label.into(), before));
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Step back. `swap` puts the snapshot into the project and returns
    /// what was there. Returns the name of the undone change.
    pub fn undo(&mut self, swap: impl FnOnce(Snapshot) -> Snapshot) -> Option<String> {
        let (label, before) = self.undo.pop()?;
        self.redo.push((label.clone(), swap(before)));
        Some(label)
    }

    /// Step forward again. Returns the name of the redone change.
    pub fn redo(&mut self, swap: impl FnOnce(Snapshot) -> Snapshot) -> Option<String> {
        let (label, after) = self.redo.pop()?;
        self.undo.push((label.clone(), swap(after)));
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

    /// A stand-in for the editor: terrain, paint and selection.
    struct Project {
        heights: Heightmap,
        paint: PaintLayers,
        selection: Selection,
    }

    impl Project {
        fn new() -> Self {
            Self {
                heights: hm(0.0),
                paint: paint(0),
                selection: Selection::default(),
            }
        }

        fn swap_in(&mut self, s: Snapshot) -> Snapshot {
            match s {
                Snapshot::Terrain { heights, paint } => {
                    swap_terrain(heights, paint, &mut self.heights, &mut self.paint)
                }
                Snapshot::Selection(s) => {
                    Snapshot::Selection(std::mem::replace(&mut self.selection, s))
                }
                Snapshot::Clipboard(c) => Snapshot::Clipboard(c),
                Snapshot::Many(parts) => {
                    Snapshot::Many(parts.into_iter().map(|p| self.swap_in(p)).collect())
                }
            }
        }

        fn undo(&mut self, h: &mut History) -> Option<String> {
            h.undo(|s| self.swap_in(s))
        }

        fn redo(&mut self, h: &mut History) -> Option<String> {
            h.redo(|s| self.swap_in(s))
        }
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut p = Project::new();
        p.heights = hm(1.0);
        h.push("Raise", Snapshot::heights(p.heights.clone()));
        p.heights = hm(2.0);
        assert_eq!(p.undo(&mut h).as_deref(), Some("Raise"));
        assert_eq!(p.heights, hm(1.0));
        assert_eq!(p.redo(&mut h).as_deref(), Some("Raise"));
        assert_eq!(p.heights, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn paint_undo_leaves_heights_alone() {
        let mut h = History::default();
        let mut p = Project::new();
        p.heights = hm(5.0);
        h.push("Painted Rock", Snapshot::paint(p.paint.clone()));
        p.paint = paint(2);
        p.undo(&mut h);
        assert_eq!(p.paint, paint(0));
        assert_eq!(p.heights, hm(5.0));
        p.redo(&mut h);
        assert_eq!(p.paint, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let mut p = Project::new();
        p.heights = hm(1.0);
        h.push(
            "Imported",
            Snapshot::both(p.heights.clone(), p.paint.clone()),
        );
        (p.heights, p.paint) = (hm(9.0), paint(3));
        p.undo(&mut h);
        assert_eq!((p.heights.clone(), p.paint.clone()), (hm(1.0), paint(0)));
        p.redo(&mut h);
        assert_eq!((p.heights.clone(), p.paint.clone()), (hm(9.0), paint(3)));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut p = Project::new();
        h.push("A", Snapshot::heights(p.heights.clone()));
        p.undo(&mut h);
        h.push("B", Snapshot::heights(p.heights.clone()));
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
    fn terrain_and_selection_share_one_list() {
        let mut h = History::default();
        let mut p = Project::new();
        h.push("Raised ground", Snapshot::heights(p.heights.clone()));
        p.heights = hm(4.0);
        let before = p.selection.clone();
        p.selection.ground = Some(tf_select::GroundArea::rect(0, 0, 2, 2, 1.0));
        h.push("Selected ground", Snapshot::Selection(before));
        assert_eq!(
            h.recent().collect::<Vec<_>>(),
            ["Selected ground", "Raised ground"]
        );
        assert_eq!(p.undo(&mut h).as_deref(), Some("Selected ground"));
        assert!(p.selection.is_empty());
        assert_eq!(p.heights, hm(4.0));
        assert_eq!(p.undo(&mut h).as_deref(), Some("Raised ground"));
        assert_eq!(p.heights, hm(0.0));
    }

    #[test]
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let mut p = Project::new();
        p.heights = hm(3.0);
        assert_eq!(p.undo(&mut h), None);
        assert_eq!(p.heights, hm(3.0));
    }
}
