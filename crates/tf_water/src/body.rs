use crate::{Lake, River, WaterLook};
use serde::{Deserialize, Serialize};

/// Where a body of water is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WaterShape {
    Lake(Lake),
    River(River),
}

/// One lake or river.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterBody {
    /// Stays the same while the body exists and is never reused.
    pub id: u64,
    /// Name in the Scene list ("Lake 1").
    pub name: String,
    pub shape: WaterShape,
    pub look: WaterLook,
}

impl WaterBody {
    pub fn is_river(&self) -> bool {
        matches!(self.shape, WaterShape::River(_))
    }

    /// "lake" or "river", for the History list and messages.
    pub fn kind_word(&self) -> &'static str {
        if self.is_river() { "river" } else { "lake" }
    }
}

/// Every lake and river in the scene. Saved with the project; undo keeps
/// whole copies (they are small: a few numbers per body).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterDoc {
    pub bodies: Vec<WaterBody>,
    next_id: u64,
}

impl WaterDoc {
    /// Add a body and return its id. Its name is "Lake 2", "River 1"...
    pub fn add(&mut self, shape: WaterShape, look: WaterLook) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let word = match shape {
            WaterShape::Lake(_) => "Lake",
            WaterShape::River(_) => "River",
        };
        // The lowest number not in use, so names stay unique after a removal.
        let n = (1..)
            .find(|n| {
                let name = format!("{word} {n}");
                !self.bodies.iter().any(|b| b.name == name)
            })
            .unwrap_or(1);
        self.bodies.push(WaterBody {
            id,
            name: format!("{word} {n}"),
            shape,
            look,
        });
        id
    }

    /// The id the next body would get, less one.
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// After undo puts an older list back: never hand out an id that was
    /// already used, so a pick in the Scene list can't jump to another body.
    pub fn keep_ids_from(&mut self, next_id: u64) {
        self.next_id = self.next_id.max(next_id);
    }

    pub fn get(&self, id: u64) -> Option<&WaterBody> {
        self.bodies.iter().find(|b| b.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut WaterBody> {
        self.bodies.iter_mut().find(|b| b.id == id)
    }

    /// Remove a body. Returns it, or `None` when there was no such id.
    pub fn remove(&mut self, id: u64) -> Option<WaterBody> {
        let i = self.bodies.iter().position(|b| b.id == id)?;
        Some(self.bodies.remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::glam::Vec2;

    fn lake() -> WaterShape {
        WaterShape::Lake(Lake {
            level: 3.0,
            seed: Vec2::new(1.0, 2.0),
        })
    }

    #[test]
    fn ids_are_never_reused_and_names_count_per_kind() {
        let mut doc = WaterDoc::default();
        let a = doc.add(lake(), WaterLook::default());
        let b = doc.add(lake(), WaterLook::default());
        let r = doc.add(
            WaterShape::River(River {
                points: vec![],
                depth: 1.0,
            }),
            WaterLook::default(),
        );
        assert_eq!(doc.get(b).unwrap().name, "Lake 2");
        assert_eq!(doc.get(r).unwrap().name, "River 1");
        assert!(doc.get(r).unwrap().is_river());
        doc.remove(b);
        let c = doc.add(lake(), WaterLook::default());
        assert!(c > r && c != b && a < b);
        // The freed name is used again, so no two lakes share a name.
        assert_eq!(doc.get(c).unwrap().name, "Lake 2");
        let mut older = WaterDoc::default();
        older.keep_ids_from(doc.next_id());
        assert!(older.add(lake(), WaterLook::default()) > c);
        assert!(doc.remove(999).is_none());
    }

    #[test]
    fn saves_and_reads_back() {
        let mut doc = WaterDoc::default();
        doc.add(lake(), WaterLook::default());
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("\"kind\":\"lake\""));
        let back: WaterDoc = serde_json::from_str(&json).unwrap();
        assert_eq!(back, doc);
        // The next id is kept, so ids stay unique after loading.
        let mut back = back;
        assert_eq!(back.add(lake(), WaterLook::default()), 2);
    }
}
