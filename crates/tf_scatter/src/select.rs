//! Placed objects as things the Select tool can pick, copy and paste
//! (see `tf_select::SceneItems` and docs/SELECTION.md).

use crate::{Instance, Placements};
use std::sync::Arc;
use tf_core::glam::{Vec2, Vec3};
use tf_select::{ItemKind, Payload, SceneItems};
use tf_terrain::Heightmap;

impl SceneItems for Placements {
    fn kind(&self) -> ItemKind {
        ItemKind::Object
    }

    fn positions(&self, ground: &Heightmap) -> Vec<(u64, Vec3)> {
        Placements::positions(self, ground)
    }

    fn copy(&self, ids: &[u64], _ground: &Heightmap) -> Vec<(Vec2, Payload)> {
        Placements::copy(self, ids)
            .into_iter()
            .map(|(at, i)| (at, Arc::new(i) as Payload))
            .collect()
    }

    fn paste(&mut self, items: &[(Vec2, Payload)], _ground: &Heightmap) -> Vec<u64> {
        let items: Vec<(Vec2, Instance)> = items
            .iter()
            .filter_map(|(at, p)| p.downcast_ref::<Instance>().map(|i| (*at, *i)))
            .collect();
        Placements::paste(self, &items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_select::{Clipboard, ItemId, PasteOptions, Selection};

    fn tree(x: f32, z: f32) -> Instance {
        Instance {
            id: 0,
            object: 2,
            x,
            z,
            sink: 0.1,
            yaw: 1.0,
            follow_slope: 0.0,
            scale: 1.5,
        }
    }

    #[test]
    fn copy_and_paste_keeps_each_object_and_gives_new_ids() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut objects = Placements::default();
        let ids = objects.extend([tree(10.0, 10.0), tree(14.0, 10.0)]);
        let mut sel = Selection::default();
        sel.items.extend(ids.iter().map(|&id| ItemId {
            kind: ItemKind::Object,
            id,
        }));
        let clip = Clipboard::copy(&sel, &ground, None, &[&objects]).unwrap();
        let mut terrain = ground.clone();
        let result = clip.paste(
            Vec2::new(40.0, 40.0),
            &mut terrain,
            None,
            &mut [&mut objects],
            PasteOptions::default(),
        );
        assert_eq!(objects.len(), 4);
        assert_eq!(result.selection.count(ItemKind::Object), 2);
        let new: Vec<&Instance> = result
            .selection
            .ids(ItemKind::Object)
            .into_iter()
            .map(|id| objects.get(id).unwrap())
            .collect();
        assert!(new.iter().all(|i| !ids.contains(&i.id)));
        assert!(
            new.iter()
                .all(|i| i.object == 2 && i.scale == 1.5 && i.yaw == 1.0)
        );
        let mid: Vec2 = new.iter().map(|i| i.position_2d()).sum::<Vec2>() / 2.0;
        assert!((mid - Vec2::new(40.0, 40.0)).length() < 1e-4);
    }
}
