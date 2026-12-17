//! Copy and paste of a whole selection: things and ground together.

use crate::{GroundCopy, ItemId, ItemKind, PasteOptions, Payload, SceneItems, Selection, join_and};
use std::fmt;
use std::sync::Arc;
use tf_core::glam::Vec2;
use tf_terrain::{Heightmap, PaintLayers};

/// One copied thing.
#[derive(Clone)]
pub struct ItemCopy {
    pub kind: ItemKind,
    /// Where it was, in x, z metres from the middle of the copy.
    pub offset: Vec2,
    pub payload: Payload,
}

impl PartialEq for ItemCopy {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.offset == other.offset
            && Arc::ptr_eq(&self.payload, &other.payload)
    }
}

impl fmt::Debug for ItemCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ItemCopy")
            .field("kind", &self.kind)
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}

/// What Copy took. Pasting puts its middle where you click.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clipboard {
    pub ground: Option<GroundCopy>,
    pub items: Vec<ItemCopy>,
}

/// What a paste did.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteResult {
    /// The pasted things and ground, to select next.
    pub selection: Selection,
    /// Ground points that fell outside the terrain and were left out.
    pub ground_points_outside: usize,
}

impl Clipboard {
    /// Copy what is selected. None if nothing is. With `paint`, selected
    /// ground takes its paint along.
    pub fn copy(
        selection: &Selection,
        terrain: &Heightmap,
        paint: Option<&PaintLayers>,
        sources: &[&dyn SceneItems],
    ) -> Option<Self> {
        let mut picked: Vec<(ItemKind, Vec2, Payload)> = Vec::new();
        for src in sources {
            let kind = src.kind();
            let ids = selection.ids(kind);
            if !ids.is_empty() {
                picked.extend(
                    src.copy(&ids, terrain)
                        .into_iter()
                        .map(|(p, d)| (kind, p, d)),
                );
            }
        }
        let ground = selection
            .ground
            .as_ref()
            .map(|a| GroundCopy::copy(terrain, a))
            .map(|g| match paint {
                Some(p) => g.with_paint(p),
                None => g,
            });
        let centre = match (&selection.ground, picked.is_empty()) {
            (Some(area), _) => area.centre(),
            (None, false) => picked.iter().map(|(_, p, _)| *p).sum::<Vec2>() / picked.len() as f32,
            (None, true) => return None,
        };
        let items = picked
            .into_iter()
            .map(|(kind, p, payload)| ItemCopy {
                kind,
                offset: p - centre,
                payload,
            })
            .collect();
        Some(Self { ground, items })
    }

    pub fn is_empty(&self) -> bool {
        self.ground.is_none() && self.items.is_empty()
    }

    /// Plain description, for example "12 objects and a ground area of 34 x 20 m".
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = ItemKind::ALL
            .into_iter()
            .filter_map(|k| {
                let n = self.items.iter().filter(|i| i.kind == k).count();
                (n > 0).then(|| format!("{n} {}", k.noun(n)))
            })
            .collect();
        if let Some(g) = &self.ground {
            parts.push(g.area.describe());
        }
        join_and(&parts).unwrap_or_else(|| "nothing".into())
    }

    /// Where each thing would land with the middle of the copy at `at`.
    pub fn item_positions_at(&self, at: Vec2) -> impl Iterator<Item = (ItemKind, Vec2)> + '_ {
        self.items.iter().map(move |i| (i.kind, at + i.offset))
    }

    /// Paste with the middle of the copy at world x, z `at`. Ground goes
    /// first, so pasted things sit on the new ground. With `paint`, copied
    /// ground paint is pasted too.
    pub fn paste(
        &self,
        at: Vec2,
        terrain: &mut Heightmap,
        paint: Option<&mut PaintLayers>,
        sources: &mut [&mut dyn SceneItems],
        opts: PasteOptions,
    ) -> PasteResult {
        let (ground, ground_points_outside) = match &self.ground {
            Some(g) => {
                if let Some(p) = paint {
                    g.paste_paint(p, terrain.spacing(), at, opts);
                }
                g.paste(terrain, at, opts)
            }
            None => (None, 0),
        };
        let mut items = std::collections::BTreeSet::new();
        for src in sources.iter_mut() {
            let kind = src.kind();
            let these: Vec<(Vec2, Payload)> = self
                .items
                .iter()
                .filter(|i| i.kind == kind)
                .map(|i| (at + i.offset, i.payload.clone()))
                .collect();
            if !these.is_empty() {
                items.extend(
                    src.paste(&these, terrain)
                        .into_iter()
                        .map(|id| ItemId { kind, id }),
                );
            }
        }
        PasteResult {
            selection: Selection { items, ground },
            ground_points_outside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Things;
    use crate::{GroundArea, ItemId, PasteHeights};

    #[test]
    fn copy_nothing_gives_none() {
        let hm = Heightmap::flat(10, 10, 1.0);
        assert!(Clipboard::copy(&Selection::default(), &hm, None, &[]).is_none());
    }

    #[test]
    fn copy_and_paste_things_and_ground_together() {
        let mut hm = Heightmap::flat(60, 60, 1.0);
        hm.set(5, 5, 3.0);
        let mut things = Things::default();
        let tree = things.add(5.0, 5.0, "pine");
        things.add(40.0, 40.0, "rock"); // not selected

        let mut sel = Selection {
            ground: Some(GroundArea::rect(3, 3, 5, 5, 1.0)),
            ..Default::default()
        };
        sel.items.insert(ItemId {
            kind: ItemKind::Object,
            id: tree,
        });

        let clip = Clipboard::copy(&sel, &hm, None, &[&things]).unwrap();
        assert_eq!(clip.describe(), "1 object and a ground area of 4 x 4 m");
        assert_eq!(clip.items[0].offset, Vec2::ZERO);

        let opts = PasteOptions {
            heights: PasteHeights::KeepCopied,
            soft_edge_m: 0.0,
        };
        let result = clip.paste(
            Vec2::new(30.0, 20.0),
            &mut hm,
            None,
            &mut [&mut things],
            opts,
        );
        assert_eq!(hm.get(30, 20), 3.0, "bump pasted");
        assert_eq!(things.list.len(), 3);
        let (new_id, pos, name) = things.list[2];
        assert_eq!((pos, name), (Vec2::new(30.0, 20.0), "pine"));
        assert!(result.selection.items.contains(&ItemId {
            kind: ItemKind::Object,
            id: new_id
        }));
        assert_eq!(result.selection.ground.unwrap().point_count(), 25);
    }

    #[test]
    fn things_only_copy_centres_on_their_middle() {
        let hm = Heightmap::flat(10, 10, 1.0);
        let mut things = Things::default();
        let a = things.add(2.0, 2.0, "a");
        let b = things.add(4.0, 2.0, "b");
        let mut sel = Selection::default();
        for id in [a, b] {
            sel.items.insert(ItemId {
                kind: ItemKind::Object,
                id,
            });
        }
        let clip = Clipboard::copy(&sel, &hm, None, &[&things]).unwrap();
        let at: Vec<_> = clip
            .item_positions_at(Vec2::new(10.0, 10.0))
            .map(|(_, p)| p)
            .collect();
        assert_eq!(at, vec![Vec2::new(9.0, 10.0), Vec2::new(11.0, 10.0)]);
        assert_eq!(clip.describe(), "2 objects");
    }
}
