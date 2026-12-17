use tf_select::{Clipboard, Selection};
use tf_terrain::Heightmap;

const MAX_STEPS: usize = 50;

/// The part of the project one undo step puts back.
#[derive(Clone, Debug, PartialEq)]
pub enum Snapshot {
    Terrain(Heightmap),
    /// What was selected.
    Selection(Selection),
    /// What Copy had taken (None: nothing copied yet).
    Clipboard(Option<Clipboard>),
    /// One step that changed several parts at once, such as a paste.
    Many(Vec<Snapshot>),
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

    fn hm(h: f32) -> Snapshot {
        let mut m = Heightmap::flat(2, 2, 1.0);
        m.set(0, 0, h);
        Snapshot::Terrain(m)
    }

    fn swap_into(cur: &mut Snapshot) -> impl FnOnce(Snapshot) -> Snapshot + '_ {
        move |s| std::mem::replace(cur, s)
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut cur = hm(1.0);
        h.push("Raise", cur.clone());
        cur = hm(2.0);
        assert_eq!(h.undo(swap_into(&mut cur)).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(1.0));
        assert_eq!(h.redo(swap_into(&mut cur)).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut cur = hm(0.0);
        h.push("A", cur.clone());
        h.undo(swap_into(&mut cur));
        h.push("B", cur.clone());
        assert!(!h.can_redo());
    }

    #[test]
    fn keeps_at_most_max_steps() {
        let mut h = History::default();
        for i in 0..MAX_STEPS + 10 {
            h.push(format!("{i}"), hm(0.0));
        }
        assert_eq!(h.recent().count(), MAX_STEPS);
        assert_eq!(h.recent().next(), Some("59"));
    }

    #[test]
    fn terrain_and_selection_share_one_list() {
        let mut h = History::default();
        let mut cur = hm(0.0);
        h.push("Raised ground", cur.clone());
        h.push(
            "Selected 3 objects",
            Snapshot::Selection(Selection::default()),
        );
        assert_eq!(
            h.recent().collect::<Vec<_>>(),
            ["Selected 3 objects", "Raised ground"]
        );
        assert_eq!(
            h.undo(swap_into(&mut cur)).as_deref(),
            Some("Selected 3 objects")
        );
        assert!(matches!(cur, Snapshot::Selection(_)));
    }

    #[test]
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let mut cur = hm(3.0);
        assert_eq!(h.undo(swap_into(&mut cur)), None);
        assert_eq!(cur, hm(3.0));
    }
}
