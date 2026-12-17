use crate::transform::Transform;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

/// Which side of the body a bone is on. Used for mirroring and to keep the
/// left arm from moving the right side of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Side {
    #[default]
    Middle,
    Left,
    Right,
}

/// One bone of a skeleton.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    /// Name used in files and by clips, for example `LeftUpperArm`.
    pub name: String,
    /// Plain name shown in the editor, for example "Left upper arm".
    pub label: String,
    pub parent: Option<usize>,
    /// Rest position relative to the parent (or to the model for a root bone).
    pub rest: Transform,
    /// Where the bone ends, relative to its own start, in the bone's rest
    /// space. Used for drawing and for skin weights.
    pub tip: Vec3,
    pub side: Side,
    /// False for helper bones that should not pull on the skin.
    pub deform: bool,
    /// Unity Humanoid avatar slot (`HumanBodyBones` name), when known.
    /// Lets the Unity exporter fill in the avatar mapping by itself.
    pub unity: Option<String>,
}

/// Bones in parent-before-child order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
}

impl Skeleton {
    pub fn len(&self) -> usize {
        self.bones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    pub fn children(&self, bone: usize) -> impl Iterator<Item = usize> + '_ {
        self.bones
            .iter()
            .enumerate()
            .filter(move |(_, b)| b.parent == Some(bone))
            .map(|(i, _)| i)
    }

    /// Every bone's rest matrix in model space.
    pub fn rest_world(&self) -> Vec<Mat4> {
        let locals: Vec<Transform> = self.bones.iter().map(|b| b.rest).collect();
        self.world_from_locals(&locals)
    }

    /// Model-space matrices from local transforms (one per bone).
    pub fn world_from_locals(&self, locals: &[Transform]) -> Vec<Mat4> {
        let mut out = Vec::with_capacity(self.bones.len());
        for (i, bone) in self.bones.iter().enumerate() {
            let local = locals[i].matrix();
            let world = match bone.parent {
                Some(p) => out[p] * local,
                None => local,
            };
            out.push(world);
        }
        out
    }

    /// The matrices a mesh is bound with: the inverse of each bone's rest.
    pub fn inverse_bind(&self) -> Vec<Mat4> {
        self.rest_world().iter().map(|m| m.inverse()).collect()
    }

    /// True when every parent comes before its children.
    pub fn is_ordered(&self) -> bool {
        self.bones
            .iter()
            .enumerate()
            .all(|(i, b)| b.parent.is_none_or(|p| p < i))
    }

    /// The bone on the other side with the mirrored name, if any.
    pub fn mirror_of(&self, bone: usize) -> Option<usize> {
        let name = &self.bones[bone].name;
        let swaps = [
            ("Left", "Right"),
            ("Right", "Left"),
            (".L", ".R"),
            (".R", ".L"),
            ("_L", "_R"),
            ("_R", "_L"),
            ("_l", "_r"),
            ("_r", "_l"),
        ];
        swaps.iter().find_map(|(a, b)| {
            name.contains(a)
                .then(|| self.find(&name.replacen(a, b, 1)))
                .flatten()
                .filter(|&m| m != bone)
        })
    }
}
