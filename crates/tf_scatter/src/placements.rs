use crate::Ground;
use tf_core::glam::{Mat4, Quat, Vec2, Vec3};

/// One placed object.
///
/// It stores where it stands, not a fixed height: its height comes from the
/// ground each time it is drawn or exported. So objects stay on the terrain
/// when it is reshaped, and when a terrain change is undone.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Instance {
    /// Stays the same while the object exists and is never given to another
    /// object. 0 means "not placed yet" (a preview). Set by [`Placements::extend`].
    pub id: u64,
    /// Which library object.
    pub object: u32,
    /// World position across the ground, in metres.
    pub x: f32,
    pub z: f32,
    /// How far below the surface the object's base sits, in metres.
    pub sink: f32,
    /// Turn around the up axis, in radians.
    pub yaw: f32,
    /// How much it leans with the slope: 0 = straight up, 1 = square to the ground.
    pub follow_slope: f32,
    /// Size as a multiple of the object's own size.
    pub scale: f32,
}

impl Instance {
    pub fn position_2d(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }

    /// Where the object's base is in the world.
    pub fn position(&self, ground: &impl Ground) -> Vec3 {
        Vec3::new(self.x, ground.height_at(self.x, self.z) - self.sink, self.z)
    }

    /// Model matrix: size, then turn, then lean, then move into place.
    pub fn transform(&self, ground: &impl Ground) -> Mat4 {
        let (position, rotation, scale) = self.placement(ground);
        Mat4::from_scale_rotation_translation(Vec3::splat(scale), rotation, position)
    }

    /// Where the object ends up on this ground: world position of its base,
    /// rotation, and size. This is what exporters write out.
    pub fn placement(&self, ground: &impl Ground) -> (Vec3, Quat, f32) {
        let up = if self.follow_slope > 0.0 {
            Vec3::Y
                .lerp(
                    ground.normal_at(self.x, self.z),
                    self.follow_slope.clamp(0.0, 1.0),
                )
                .normalize_or(Vec3::Y)
        } else {
            Vec3::Y
        };
        let rotation = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(self.yaw);
        (self.position(ground), rotation, self.scale)
    }
}

/// Every placed object in a scene layer.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Placements {
    items: Vec<Instance>,
    /// Next id to hand out. Only goes up, even across undo, so ids are never reused.
    next_id: u64,
}

impl Placements {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn as_slice(&self) -> &[Instance] {
        &self.items
    }

    pub fn iter(&self) -> impl Iterator<Item = &Instance> {
        self.items.iter()
    }

    /// Add objects, giving each a new id. Returns the ids, in order.
    pub fn extend(&mut self, new: impl IntoIterator<Item = Instance>) -> Vec<u64> {
        let mut ids = Vec::new();
        for mut i in new {
            self.next_id = self.next_id.max(1);
            i.id = self.next_id;
            self.next_id += 1;
            ids.push(i.id);
            self.items.push(i);
        }
        ids
    }

    /// The object with this id, if it is still here.
    pub fn get(&self, id: u64) -> Option<&Instance> {
        self.items.iter().find(|i| i.id == id)
    }

    /// The object with this id, to change in place, if it is still here.
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Instance> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// The id the next added object will get.
    pub fn next_id(&self) -> u64 {
        self.next_id.max(1)
    }

    /// Each object's id and where its base stands, for box selection.
    pub fn positions(&self, ground: &impl Ground) -> Vec<(u64, Vec3)> {
        self.items
            .iter()
            .map(|i| (i.id, i.position(ground)))
            .collect()
    }

    /// Copies of the objects with these ids, each with its world x, z.
    /// Ids that are not here are skipped.
    pub fn copy(&self, ids: &[u64]) -> Vec<(Vec2, Instance)> {
        self.items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .map(|i| (i.position_2d(), *i))
            .collect()
    }

    /// Place copies at new world x, z. Size, turn, lean and sink come from the
    /// copy; height comes from the ground there. Returns the new ids.
    pub fn paste(&mut self, items: &[(Vec2, Instance)]) -> Vec<u64> {
        self.extend(items.iter().map(|(at, i)| Instance {
            x: at.x,
            z: at.y,
            ..*i
        }))
    }

    /// Make sure ids handed out from now on are at least `id`. Undo calls
    /// this when it puts back an older list, so new objects never reuse an id.
    pub fn keep_ids_from(&mut self, id: u64) {
        self.next_id = self.next_id.max(id);
    }

    /// Change or drop objects in place, keeping their ids. `f` returns
    /// false to drop one. Opening a project uses this to point objects at
    /// the Library as it is now.
    pub fn retain_mut(&mut self, f: impl FnMut(&mut Instance) -> bool) {
        self.items.retain_mut(f);
    }

    /// Positions of objects within `radius` of `center` (x, z). If `only` is
    /// given, objects not in it are ignored.
    pub fn nearby(&self, center: Vec2, radius: f32, only: Option<&[u32]>) -> Vec<Vec2> {
        let r2 = radius * radius;
        self.items
            .iter()
            .filter(|i| only.is_none_or(|o| o.contains(&i.object)))
            .map(Instance::position_2d)
            .filter(|p| p.distance_squared(center) <= r2)
            .collect()
    }

    /// Indexes of objects inside the circle, for previews.
    pub fn indices_within(&self, center: Vec2, radius: f32, only: Option<&[u32]>) -> Vec<usize> {
        let r2 = radius * radius;
        self.items
            .iter()
            .enumerate()
            .filter(|(_, i)| only.is_none_or(|o| o.contains(&i.object)))
            .filter(|(_, i)| i.position_2d().distance_squared(center) <= r2)
            .map(|(n, _)| n)
            .collect()
    }

    /// Remove objects inside the circle. Returns what was removed.
    pub fn remove_within(
        &mut self,
        center: Vec2,
        radius: f32,
        only: Option<&[u32]>,
    ) -> Vec<Instance> {
        let r2 = radius * radius;
        let mut removed = Vec::new();
        self.items.retain(|i| {
            let hit = only.is_none_or(|o| o.contains(&i.object))
                && i.position_2d().distance_squared(center) <= r2;
            if hit {
                removed.push(*i);
            }
            !hit
        });
        removed
    }

    /// How many of each object there are, most common first.
    pub fn counts(items: &[Instance]) -> Vec<(u32, usize)> {
        let mut counts: Vec<(u32, usize)> = Vec::new();
        for i in items {
            match counts.iter_mut().find(|(o, _)| *o == i.object) {
                Some((_, n)) => *n += 1,
                None => counts.push((i.object, 1)),
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlatGround;

    fn at(object: u32, x: f32, z: f32) -> Instance {
        Instance {
            id: 0,
            object,
            x,
            z,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        }
    }

    #[test]
    fn erase_removes_only_inside_and_only_matching() {
        let mut p = Placements::default();
        p.extend([at(1, 0.0, 0.0), at(2, 1.0, 0.0), at(1, 10.0, 0.0)]);
        let gone = p.remove_within(Vec2::ZERO, 2.0, Some(&[1]));
        assert_eq!(gone.len(), 1);
        assert_eq!((gone[0].object, gone[0].x), (1, 0.0));
        assert_eq!(p.len(), 2);
        let gone = p.remove_within(Vec2::ZERO, 2.0, None);
        assert_eq!(gone.len(), 1);
        assert_eq!(p.len(), 1);
        assert_eq!(p.as_slice()[0].x, 10.0);
    }

    #[test]
    fn copy_and_paste_keep_everything_but_place() {
        let mut p = Placements::default();
        let ids = p.extend([at(3, 1.0, 2.0), at(4, 8.0, 8.0)]);
        let copied = p.copy(&[ids[0], 999]);
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].0, Vec2::new(1.0, 2.0));
        let moved: Vec<_> = copied
            .into_iter()
            .map(|(_, i)| (Vec2::new(20.0, 30.0), i))
            .collect();
        let new = p.paste(&moved);
        assert_eq!(new, vec![3]);
        let pasted = p.get(3).unwrap();
        assert_eq!((pasted.object, pasted.x, pasted.z), (3, 20.0, 30.0));
        let flat = crate::FlatGround {
            height: 5.0,
            size: 100.0,
        };
        assert_eq!(p.positions(&flat)[2], (3, Vec3::new(20.0, 5.0, 30.0)));
    }

    #[test]
    fn get_mut_changes_one_object() {
        let mut p = Placements::default();
        let ids = p.extend([at(1, 0.0, 0.0), at(1, 5.0, 0.0)]);
        p.get_mut(ids[1]).unwrap().yaw = 1.5;
        assert_eq!(p.get(ids[1]).unwrap().yaw, 1.5);
        assert_eq!(p.get(ids[0]).unwrap().yaw, 0.0);
        assert!(p.get_mut(999).is_none());
    }

    #[test]
    fn ids_are_unique_and_never_reused() {
        let mut p = Placements::default();
        let first = p.extend([at(0, 0.0, 0.0), at(0, 5.0, 0.0)]);
        assert_eq!(first, vec![1, 2]);
        let before = p.clone();
        p.extend([at(0, 9.0, 0.0)]);
        // Undo puts the old list back but keeps counting from where it was.
        let next = p.next_id();
        p = before;
        p.keep_ids_from(next);
        assert_eq!(p.extend([at(0, 1.0, 0.0)]), vec![4]);
        assert_eq!(p.get(2).unwrap().x, 5.0);
    }

    #[test]
    fn transform_stands_on_ground_and_scales() {
        let g = FlatGround {
            height: 3.0,
            size: 10.0,
        };
        let mut i = at(0, 2.0, 4.0);
        i.scale = 2.0;
        i.sink = 0.5;
        let m = i.transform(&g);
        assert!((m.transform_point3(Vec3::ZERO) - Vec3::new(2.0, 2.5, 4.0)).length() < 1e-5);
        assert!((m.transform_point3(Vec3::Y) - Vec3::new(2.0, 4.5, 4.0)).length() < 1e-5);
    }

    #[test]
    fn counts_most_common_first() {
        let items = [at(5, 0.0, 0.0), at(7, 0.0, 0.0), at(7, 0.0, 0.0)];
        assert_eq!(Placements::counts(&items), vec![(7, 2), (5, 1)]);
    }
}
