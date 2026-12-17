use tf_terrain::Heightmap;

const MAX_STEPS: usize = 50;

/// Undo/redo of terrain changes. Each entry keeps the terrain as it was
/// before the change, plus a plain name for the change.
#[derive(Default)]
pub struct History {
    undo: Vec<(String, Heightmap)>,
    redo: Vec<(String, Heightmap)>,
}

impl History {
    /// Record a change. `before` is the terrain before it happened.
    pub fn push(&mut self, label: impl Into<String>, before: Heightmap) {
        self.undo.push((label.into(), before));
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Step back. Returns the name of the undone change.
    pub fn undo(&mut self, current: &mut Heightmap) -> Option<String> {
        let (label, before) = self.undo.pop()?;
        let after = std::mem::replace(current, before);
        self.redo.push((label.clone(), after));
        Some(label)
    }

    /// Step forward again. Returns the name of the redone change.
    pub fn redo(&mut self, current: &mut Heightmap) -> Option<String> {
        let (label, after) = self.redo.pop()?;
        let before = std::mem::replace(current, after);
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

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut cur = hm(1.0);
        h.push("Raise", cur.clone());
        cur = hm(2.0);
        assert_eq!(h.undo(&mut cur).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(1.0));
        assert_eq!(h.redo(&mut cur).as_deref(), Some("Raise"));
        assert_eq!(cur, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut cur = hm(0.0);
        h.push("A", cur.clone());
        h.undo(&mut cur);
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
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let mut cur = hm(3.0);
        assert_eq!(h.undo(&mut cur), None);
        assert_eq!(cur, hm(3.0));
    }
}
