//! One selection and one clipboard for everything in the scene.
//!
//! A [`Selection`] holds things (objects today; characters and cameras
//! later) and at most one [`GroundArea`] of terrain. Copy and paste carry
//! both together, so a hill copies with the trees on it.
//!
//! Each system that owns things in the scene implements [`SceneItems`].
//! Nothing here knows about windows or the GPU.

mod clipboard;
mod ground;
mod pick;

pub use clipboard::{Clipboard, ItemCopy, PasteResult};
pub use ground::{GroundArea, GroundCopy, PasteHeights, PasteOptions, Segment};
pub use pick::{ScreenBox, visible_from};

use std::any::Any;
use std::collections::BTreeSet;
use std::sync::Arc;
use tf_core::glam::{Vec2, Vec3};
use tf_terrain::Heightmap;

/// What sort of thing an item is. Add a variant for each new kind of thing
/// that can be selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    /// A placed object, for example a tree or a rock from the scatter brush.
    Object,
}

impl ItemKind {
    pub const ALL: [ItemKind; 1] = [ItemKind::Object];

    /// Plain word for `count` of these, for the status bar and History.
    pub fn noun(self, count: usize) -> &'static str {
        match (self, count) {
            (ItemKind::Object, 1) => "object",
            (ItemKind::Object, _) => "objects",
        }
    }
}

/// One thing in the scene. `id` must stay the same for as long as the
/// thing exists, so it cannot be a position in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId {
    pub kind: ItemKind,
    pub id: u64,
}

/// A system's own data for one copied thing, for example its Instance.
pub type Payload = Arc<dyn Any + Send + Sync>;

/// Implemented by every system that has things in the scene, so the Select
/// tool can find, copy and paste them.
pub trait SceneItems {
    fn kind(&self) -> ItemKind;

    /// Every thing with the world point used for box selection (its base).
    fn positions(&self, ground: &Heightmap) -> Vec<(u64, Vec3)>;

    /// Copies of the things with these ids: world x, z and your own data.
    fn copy(&self, ids: &[u64], ground: &Heightmap) -> Vec<(Vec2, Payload)>;

    /// Add copies at these world x, z positions. Returns the new ids.
    fn paste(&mut self, items: &[(Vec2, Payload)], ground: &Heightmap) -> Vec<u64>;
}

/// How a new pick changes the current selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
    /// Plain drag: the new pick replaces the selection.
    Replace,
    /// Shift + drag: adds to the selection.
    Add,
    /// Ctrl + drag: takes away from the selection.
    Remove,
}

/// Everything that is selected right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub items: BTreeSet<ItemId>,
    pub ground: Option<GroundArea>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.ground.is_none()
    }

    /// How many things of one kind are selected.
    pub fn count(&self, kind: ItemKind) -> usize {
        self.items.iter().filter(|i| i.kind == kind).count()
    }

    /// Ids of one kind, in order.
    pub fn ids(&self, kind: ItemKind) -> Vec<u64> {
        self.items
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| i.id)
            .collect()
    }

    /// Mix a new pick into this selection.
    pub fn combine(&mut self, pick: Selection, how: Combine) {
        match how {
            Combine::Replace => *self = pick,
            Combine::Add => {
                self.items.extend(pick.items);
                self.ground = GroundArea::union(self.ground.take(), pick.ground);
            }
            Combine::Remove => {
                for i in &pick.items {
                    self.items.remove(i);
                }
                if let (Some(g), Some(p)) = (self.ground.take(), pick.ground.as_ref()) {
                    self.ground = g.minus(p);
                }
            }
        }
    }

    /// Plain description, for example "12 objects and a ground area of 34 x 20 m".
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = ItemKind::ALL
            .into_iter()
            .filter_map(|k| {
                let n = self.count(k);
                (n > 0).then(|| format!("{n} {}", k.noun(n)))
            })
            .collect();
        if let Some(g) = &self.ground {
            parts.push(g.describe());
        }
        join_and(&parts).unwrap_or_else(|| "nothing".into())
    }
}

/// "a", "a and b", "a, b and c". None when empty.
pub(crate) fn join_and(parts: &[String]) -> Option<String> {
    match parts {
        [] => None,
        [one] => Some(one.clone()),
        [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
    }
}

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;

    /// A tiny stand-in for the scatter brush's object list.
    #[derive(Default)]
    pub struct Things {
        pub next: u64,
        pub list: Vec<(u64, Vec2, &'static str)>,
    }

    impl Things {
        pub fn add(&mut self, x: f32, z: f32, name: &'static str) -> u64 {
            self.next += 1;
            self.list.push((self.next, Vec2::new(x, z), name));
            self.next
        }
    }

    impl SceneItems for Things {
        fn kind(&self) -> ItemKind {
            ItemKind::Object
        }
        fn positions(&self, ground: &Heightmap) -> Vec<(u64, Vec3)> {
            self.list
                .iter()
                .map(|(id, p, _)| (*id, Vec3::new(p.x, ground.sample(p.x, p.y), p.y)))
                .collect()
        }
        fn copy(&self, ids: &[u64], _: &Heightmap) -> Vec<(Vec2, Payload)> {
            self.list
                .iter()
                .filter(|(id, ..)| ids.contains(id))
                .map(|(_, p, name)| (*p, Arc::new(*name) as Payload))
                .collect()
        }
        fn paste(&mut self, items: &[(Vec2, Payload)], _: &Heightmap) -> Vec<u64> {
            items
                .iter()
                .map(|(p, data)| {
                    let name = *data.downcast_ref::<&'static str>().expect("our payload");
                    self.add(p.x, p.y, name)
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(id: u64) -> ItemId {
        ItemId {
            kind: ItemKind::Object,
            id,
        }
    }

    fn sel(ids: &[u64]) -> Selection {
        Selection {
            items: ids.iter().map(|&i| obj(i)).collect(),
            ground: None,
        }
    }

    #[test]
    fn combine_replace_add_remove() {
        let mut s = sel(&[1, 2]);
        s.combine(sel(&[3]), Combine::Add);
        assert_eq!(s, sel(&[1, 2, 3]));
        s.combine(sel(&[2, 9]), Combine::Remove);
        assert_eq!(s, sel(&[1, 3]));
        s.combine(sel(&[5]), Combine::Replace);
        assert_eq!(s, sel(&[5]));
    }

    #[test]
    fn describe_is_plain() {
        assert_eq!(Selection::default().describe(), "nothing");
        assert_eq!(sel(&[1]).describe(), "1 object");
        assert_eq!(sel(&[1, 2, 3]).describe(), "3 objects");
        let mut s = sel(&[1, 2]);
        s.ground = Some(GroundArea::rect(0, 0, 11, 6, 1.0));
        assert_eq!(s.describe(), "2 objects and a ground area of 10 x 5 m");
    }

    #[test]
    fn join_and_reads_naturally() {
        let p = |v: &[&str]| join_and(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&[]), None);
        assert_eq!(p(&["a"]).as_deref(), Some("a"));
        assert_eq!(p(&["a", "b", "c"]).as_deref(), Some("a, b and c"));
    }
}
