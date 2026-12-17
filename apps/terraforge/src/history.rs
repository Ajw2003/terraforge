use tf_terrain::{Heightmap, PaintLayers};
use tf_weather::WeatherSettings;

const MAX_STEPS: usize = 50;

/// The parts of the project a change touched, as they were before it.
/// Only what changed is kept, so paint strokes do not store heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub heights: Option<Heightmap>,
    pub paint: Option<PaintLayers>,
    pub weather: Option<WeatherSettings>,
}

/// The parts of the project that undo can put back.
pub struct Project<'a> {
    pub heights: &'a mut Heightmap,
    pub paint: &'a mut PaintLayers,
    pub weather: &'a mut WeatherSettings,
}

impl Snapshot {
    pub fn heights(h: Heightmap) -> Self {
        Self {
            heights: Some(h),
            paint: None,
            weather: None,
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self {
            heights: None,
            paint: Some(p),
            weather: None,
        }
    }

    pub fn weather(w: WeatherSettings) -> Self {
        Self {
            heights: None,
            paint: None,
            weather: Some(w),
        }
    }

    #[cfg(test)]
    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self {
            heights: Some(h),
            paint: Some(p),
            weather: None,
        }
    }

    /// Put this snapshot into the project and return what it replaced.
    fn swap_into(self, project: Project) -> Self {
        Self {
            heights: self.heights.map(|h| std::mem::replace(project.heights, h)),
            paint: self.paint.map(|p| std::mem::replace(project.paint, p)),
            weather: self.weather.map(|w| std::mem::replace(project.weather, w)),
        }
    }
}

/// The one undo/redo list for terrain, paint and weather. Each entry keeps the
/// parts a change touched as they were before it, plus a plain name for it.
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

    /// Step back. Returns the name of the undone change.
    pub fn undo(&mut self, project: Project) -> Option<String> {
        let (label, before) = self.undo.pop()?;
        let after = before.swap_into(project);
        self.redo.push((label.clone(), after));
        Some(label)
    }

    /// Step forward again. Returns the name of the redone change.
    pub fn redo(&mut self, project: Project) -> Option<String> {
        let (label, after) = self.redo.pop()?;
        let before = after.swap_into(project);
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

    /// A stand-in for the open project.
    #[derive(Clone, Debug, PartialEq)]
    struct Open {
        heights: Heightmap,
        paint: PaintLayers,
        weather: WeatherSettings,
    }

    impl Open {
        fn new(h: f32, layer: usize) -> Self {
            Self {
                heights: hm(h),
                paint: paint(layer),
                weather: WeatherSettings::default(),
            }
        }

        fn project(&mut self) -> Project<'_> {
            Project {
                heights: &mut self.heights,
                paint: &mut self.paint,
                weather: &mut self.weather,
            }
        }
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut cur = Open::new(1.0, 0);
        h.push("Raise", Snapshot::heights(cur.heights.clone()));
        cur.heights = hm(2.0);
        assert_eq!(h.undo(cur.project()).as_deref(), Some("Raise"));
        assert_eq!(cur.heights, hm(1.0));
        assert_eq!(h.redo(cur.project()).as_deref(), Some("Raise"));
        assert_eq!(cur.heights, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn paint_undo_leaves_heights_alone() {
        let mut h = History::default();
        let mut cur = Open::new(5.0, 0);
        h.push("Painted Rock", Snapshot::paint(cur.paint.clone()));
        cur.paint = paint(2);
        h.undo(cur.project());
        assert_eq!(cur.paint, paint(0));
        assert_eq!(cur.heights, hm(5.0));
        h.redo(cur.project());
        assert_eq!(cur.paint, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let mut cur = Open::new(1.0, 0);
        h.push(
            "Imported",
            Snapshot::both(cur.heights.clone(), cur.paint.clone()),
        );
        (cur.heights, cur.paint) = (hm(9.0), paint(3));
        h.undo(cur.project());
        assert_eq!(cur, Open::new(1.0, 0));
        h.redo(cur.project());
        assert_eq!(cur, Open::new(9.0, 3));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut cur = Open::new(0.0, 0);
        h.push("A", Snapshot::heights(cur.heights.clone()));
        h.undo(cur.project());
        h.push("B", Snapshot::heights(cur.heights.clone()));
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
    fn terrain_and_weather_share_one_list() {
        let mut h = History::default();
        let mut cur = Open::new(0.0, 0);
        h.push("Raised ground", Snapshot::heights(cur.heights.clone()));
        h.push("Changed fog to 40 %", Snapshot::weather(cur.weather));
        cur.heights = hm(4.0);
        cur.weather.fog = 0.4;
        assert_eq!(
            h.recent().collect::<Vec<_>>(),
            ["Changed fog to 40 %", "Raised ground"]
        );
        assert_eq!(
            h.undo(cur.project()).as_deref(),
            Some("Changed fog to 40 %")
        );
        assert_eq!(cur.weather, WeatherSettings::default());
        assert_eq!(cur.heights, hm(4.0), "weather undo leaves the ground alone");
        assert_eq!(h.undo(cur.project()).as_deref(), Some("Raised ground"));
        assert_eq!(cur, Open::new(0.0, 0));
    }

    #[test]
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let mut cur = Open::new(3.0, 0);
        assert_eq!(h.undo(cur.project()), None);
        assert_eq!(cur, Open::new(3.0, 0));
    }
}
