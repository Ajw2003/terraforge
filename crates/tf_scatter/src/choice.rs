use tf_core::Rng;

/// Which object each placement uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ObjectMode {
    /// The one object you picked.
    #[default]
    One,
    /// Any of the objects you picked, each equally likely.
    Random,
    /// From a saved pool, using each entry's chance.
    Pool,
}

impl ObjectMode {
    pub const ALL: [ObjectMode; 3] = [Self::One, Self::Random, Self::Pool];

    pub fn label(self) -> &'static str {
        match self {
            Self::One => "One object",
            Self::Random => "Random object",
            Self::Pool => "Object from a pool",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::One => "Places only the object you picked last in the Library.",
            Self::Random => {
                "Each placement picks one of the objects highlighted in the Library, all equally likely."
            }
            Self::Pool => {
                "Each placement picks from a saved list, using the chance you set for each object."
            }
        }
    }
}

/// One line of a pool.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PoolEntry {
    /// The library object.
    pub object: u32,
    /// How often this one is picked compared with the others in the pool.
    /// Shown to people as a percentage of the pool's total.
    pub chance: f32,
}

/// A saved, named list of objects with a chance for each, like
/// "Forest edge: 60% pine tree, 30% bush, 10% boulder".
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pool {
    pub name: String,
    pub entries: Vec<PoolEntry>,
}

impl Pool {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            entries: Vec::new(),
        }
    }

    /// Add an object, or do nothing if it is already in the pool.
    /// Returns true if it was added.
    pub fn add(&mut self, object: u32, chance: f32) -> bool {
        if self.entries.iter().any(|e| e.object == object) {
            return false;
        }
        self.entries.push(PoolEntry { object, chance });
        true
    }

    fn total(&self) -> f32 {
        self.entries.iter().map(|e| e.chance.max(0.0)).sum()
    }

    /// Share of placements entry `i` will get, from 0 to 100.
    pub fn percent(&self, i: usize) -> f32 {
        let total = self.total();
        match self.entries.get(i) {
            Some(e) if total > 0.0 => e.chance.max(0.0) / total * 100.0,
            _ => 0.0,
        }
    }

    /// The pool as (object, weight) pairs for [`weighted_pick`].
    pub fn choices(&self) -> Vec<(u32, f32)> {
        self.entries.iter().map(|e| (e.object, e.chance)).collect()
    }
}

/// Pick one object, each with a chance in proportion to its weight.
/// Weights of zero or less are never picked. None if nothing can be picked.
pub fn weighted_pick(choices: &[(u32, f32)], rng: &mut Rng) -> Option<u32> {
    let total: f32 = choices.iter().map(|(_, w)| w.max(0.0)).sum();
    if total <= 0.0 {
        return None;
    }
    let mut t = rng.next_f32() * total;
    for &(object, w) in choices {
        let w = w.max(0.0);
        if t < w {
            return Some(object);
        }
        t -= w;
    }
    // Rounding at the very top: the last object that can be picked.
    choices
        .iter()
        .rev()
        .find(|(_, w)| *w > 0.0)
        .map(|(o, _)| *o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_follow_chances() {
        let mut rng = Rng::new(5);
        let choices = [(1, 3.0), (2, 1.0), (3, 0.0)];
        let mut counts = [0; 4];
        for _ in 0..10_000 {
            counts[weighted_pick(&choices, &mut rng).unwrap() as usize] += 1;
        }
        assert_eq!(counts[3], 0, "zero chance is never picked");
        assert!((7_200..7_800).contains(&counts[1]), "{counts:?}");
    }

    #[test]
    fn nothing_to_pick() {
        let mut rng = Rng::new(1);
        assert_eq!(weighted_pick(&[], &mut rng), None);
        assert_eq!(weighted_pick(&[(1, 0.0)], &mut rng), None);
    }

    #[test]
    fn pool_percentages_add_up() {
        let mut pool = Pool::new("Forest edge");
        pool.add(1, 6.0);
        pool.add(2, 3.0);
        pool.add(3, 1.0);
        assert!(!pool.add(1, 5.0), "no duplicates");
        assert!((pool.percent(0) - 60.0).abs() < 1e-4);
        let total: f32 = (0..3).map(|i| pool.percent(i)).sum();
        assert!((total - 100.0).abs() < 1e-3);
    }
}
