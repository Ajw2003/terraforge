//! A neutral description of a whole scene, ready to be written out.
//!
//! Nothing here is tied to one file format. The glTF writer
//! ([`crate::gltf::to_glb`]) reads it today; writers for other formats
//! (USD, Godot scenes, Unreal) can read the same [`Scene`], so a scene is
//! gathered once and written many ways.
//!
//! Axes are TerraForge's: metres, +Y up, right-handed. Cameras and lights
//! look along their node's -Z, as glTF has it. Colours are linear RGB.
//!
//! The ids ([`NodeId`], [`MeshId`] ...) are indexes into the scene's lists,
//! and the glTF writer keeps the same order, so `NodeId(5)` is glTF node 5.

use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

pub use tf_anim::Transform;

/// A node of the scene: an index into [`Scene::nodes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

/// A mesh: an index into [`Scene::meshes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshId(pub usize);

/// A material: an index into [`Scene::materials`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterialId(pub usize);

/// A skin (bones a mesh bends with): an index into [`Scene::skins`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SkinId(pub usize);

/// One thing in the scene tree. Its transform is relative to its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    /// None for a node at the top of the scene.
    pub parent: Option<NodeId>,
    pub transform: Transform,
    pub mesh: Option<MeshId>,
    /// Bones that bend `mesh`. glTF ignores the transform of a skinned
    /// node, so put skinned meshes under a plain node that is placed.
    pub skin: Option<SkinId>,
    pub camera: Option<Camera>,
    pub light: Option<Light>,
    /// Many copies of `mesh`, each placed relative to this node. Written
    /// with `EXT_mesh_gpu_instancing`. Empty means one copy at the node.
    pub instances: Vec<Transform>,
    /// Anything else to keep with the node, written as glTF `extras`.
    pub extras: Option<Value>,
}

impl Node {
    /// A plain node with nothing on it, at `transform`.
    pub fn new(name: impl Into<String>, parent: Option<NodeId>, transform: Transform) -> Self {
        Self {
            name: name.into(),
            parent,
            transform,
            mesh: None,
            skin: None,
            camera: None,
            light: None,
            instances: Vec::new(),
            extras: None,
        }
    }
}

/// Triangles with per-point data. Every list that is given has one entry
/// per point (`positions.len()`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub positions: Vec<Vec3>,
    /// May be empty: viewers then work normals out themselves.
    pub normals: Vec<Vec3>,
    /// Linear RGBA colour per point.
    pub colors: Option<Vec<[f32; 4]>>,
    /// Texture positions, (0, 0) at the top-left of a picture.
    pub uvs: Option<Vec<[f32; 2]>>,
    /// Up to four bones per point and how much each pulls, for a skinned
    /// mesh. Bone numbers index the skin's `joints`.
    pub joints: Option<Vec<[u16; 4]>>,
    pub weights: Option<Vec<[f32; 4]>>,
    /// Three point indexes per triangle, counter-clockwise from the front.
    pub indices: Vec<u32>,
    pub material: Option<MaterialId>,
}

/// How see-through a material is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlphaMode {
    #[default]
    Opaque,
    /// Mixed with what is behind it by the alpha of the base colour.
    Blend,
}

/// A simple PBR material. The base colour is multiplied by the mesh's
/// point colours when it has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    /// Linear RGBA.
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    /// Draw the back of faces too (leaves, grass, thin cloth).
    pub double_sided: bool,
    pub alpha: AlphaMode,
    /// Anything else, written as glTF `extras` (for example the node-graph
    /// material it stands for).
    pub extras: Option<Value>,
}

impl Material {
    /// White, not shiny, so point colours show as they are.
    pub fn vertex_colours(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            base_color: [1.0; 4],
            metallic: 0.0,
            roughness: 1.0,
            double_sided: false,
            alpha: AlphaMode::Opaque,
            extras: None,
        }
    }
}

/// Bones that bend a mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    pub name: String,
    /// The bone nodes, in the order the mesh's `joints` count them.
    pub joints: Vec<NodeId>,
    /// One per joint: from model space to the bone's rest space.
    pub inverse_bind: Vec<Mat4>,
    /// The top bone.
    pub skeleton: Option<NodeId>,
}

/// A perspective camera, looking along its node's -Z with +Y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Vertical field of view, degrees (the same as Unity's Camera.fieldOfView).
    pub fov_degrees: f32,
    pub near: f32,
    /// None: no far limit.
    pub far: Option<f32>,
    /// Width over height. None lets the viewer use its window's shape.
    pub aspect: Option<f32>,
}

/// A light, shining along its node's -Z.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub name: String,
    /// Linear RGB.
    pub color: [f32; 3],
    /// For a directional light: lux.
    pub intensity: f32,
    pub kind: LightKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    /// Like the sun: the same direction everywhere.
    Directional,
}

/// How a value moves between two keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    #[default]
    Linear,
    /// Holds each key's value until the next key.
    Step,
}

/// Values of one animated property, one per key time.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}

impl Values {
    pub fn len(&self) -> usize {
        match self {
            Values::Translation(v) | Values::Scale(v) => v.len(),
            Values::Rotation(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The glTF name of the property.
    pub fn path(&self) -> &'static str {
        match self {
            Values::Translation(_) => "translation",
            Values::Rotation(_) => "rotation",
            Values::Scale(_) => "scale",
        }
    }
}

/// One property of one node over time.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub node: NodeId,
    /// Seconds, rising.
    pub times: Vec<f32>,
    pub values: Values,
    pub interpolation: Interpolation,
}

/// Channels that play together, like one shot or one walk cycle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Animation {
    pub name: String,
    pub channels: Vec<Channel>,
    /// Anything else, written as glTF `extras` (for example the camera cuts
    /// and the weather curves of a timeline).
    pub extras: Option<Value>,
}

/// A whole scene: its node tree and everything the nodes use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub name: String,
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub skins: Vec<Skin>,
    pub animations: Vec<Animation>,
    /// Anything else about the whole scene, written as the glTF scene's `extras`.
    pub extras: Option<Value>,
}

/// Why a scene cannot be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneError(pub String);

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SceneError {}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Add a node. Its parent must already be in the scene, which keeps the
    /// tree free of loops.
    ///
    /// # Panics
    /// When `node.parent` is not a node of this scene.
    pub fn add_node(&mut self, node: Node) -> NodeId {
        if let Some(p) = node.parent {
            assert!(
                p.0 < self.nodes.len(),
                "parent node {} is not in the scene",
                p.0
            );
        }
        self.nodes.push(node);
        NodeId(self.nodes.len() - 1)
    }

    /// Add a plain node (a group) and return it.
    pub fn add_group(&mut self, name: impl Into<String>, parent: Option<NodeId>) -> NodeId {
        self.add_node(Node::new(name, parent, Transform::IDENTITY))
    }

    pub fn add_mesh(&mut self, mesh: Mesh) -> MeshId {
        self.meshes.push(mesh);
        MeshId(self.meshes.len() - 1)
    }

    pub fn add_material(&mut self, material: Material) -> MaterialId {
        self.materials.push(material);
        MaterialId(self.materials.len() - 1)
    }

    pub fn add_skin(&mut self, skin: Skin) -> SkinId {
        self.skins.push(skin);
        SkinId(self.skins.len() - 1)
    }

    pub fn add_animation(&mut self, animation: Animation) {
        self.animations.push(animation);
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0]
    }

    /// Nodes at the top of the tree, in order.
    pub fn roots(&self) -> Vec<NodeId> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].parent.is_none())
            .map(NodeId)
            .collect()
    }

    /// The children of `id`, in order.
    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].parent == Some(id))
            .map(NodeId)
            .collect()
    }

    /// Every node's children at once (quicker than [`Scene::children`] for
    /// big scenes).
    pub fn all_children(&self) -> Vec<Vec<NodeId>> {
        let mut out = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent
                && p.0 < out.len()
            {
                out[p.0].push(NodeId(i));
            }
        }
        out
    }

    /// The node's transform in world space.
    pub fn world_matrix(&self, id: NodeId) -> Mat4 {
        let mut m = self.nodes[id.0].transform.matrix();
        let mut at = self.nodes[id.0].parent;
        let mut steps = 0;
        while let Some(p) = at {
            m = self.nodes[p.0].transform.matrix() * m;
            at = self.nodes[p.0].parent;
            steps += 1;
            if steps > self.nodes.len() {
                break;
            }
        }
        m
    }

    /// The first node called `name`.
    pub fn find(&self, name: &str) -> Option<NodeId> {
        self.nodes.iter().position(|n| n.name == name).map(NodeId)
    }

    /// Check that every id points at something that exists, every mesh's
    /// lists are the same length, and every animation's times rise.
    pub fn validate(&self) -> Result<(), SceneError> {
        let err = |s: String| Err(SceneError(s));
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent
                && p.0 >= i
            {
                return err(format!(
                    "node {i} ({}) has parent {}, which comes after it",
                    n.name, p.0
                ));
            }
            if let Some(m) = n.mesh
                && m.0 >= self.meshes.len()
            {
                return err(format!("node {i} ({}) uses missing mesh {}", n.name, m.0));
            }
            if let Some(s) = n.skin {
                if s.0 >= self.skins.len() {
                    return err(format!("node {i} ({}) uses missing skin {}", n.name, s.0));
                }
                if n.mesh.is_none() {
                    return err(format!("node {i} ({}) has a skin but no mesh", n.name));
                }
            }
            if !n.instances.is_empty() && n.mesh.is_none() {
                return err(format!("node {i} ({}) has copies but no mesh", n.name));
            }
            if !finite_transform(&n.transform) || n.instances.iter().any(|t| !finite_transform(t)) {
                return err(format!("node {i} ({}) has a broken transform", n.name));
            }
            if let Some(c) = &n.camera
                && (!(c.fov_degrees > 0.0 && c.fov_degrees < 180.0) || c.near <= 0.0)
            {
                return err(format!("node {i} ({}) has a broken camera", n.name));
            }
        }
        for (i, m) in self.meshes.iter().enumerate() {
            let count = m.positions.len();
            let same = |len: Option<usize>| len.is_none_or(|l| l == count);
            if !m.normals.is_empty() && m.normals.len() != count
                || !same(m.colors.as_ref().map(Vec::len))
                || !same(m.uvs.as_ref().map(Vec::len))
                || !same(m.joints.as_ref().map(Vec::len))
                || !same(m.weights.as_ref().map(Vec::len))
                || m.joints.is_some() != m.weights.is_some()
            {
                return err(format!(
                    "mesh {i} ({}) has lists of different lengths",
                    m.name
                ));
            }
            if !m.indices.len().is_multiple_of(3) {
                return err(format!("mesh {i} ({}) has a broken triangle list", m.name));
            }
            if let Some(&bad) = m.indices.iter().find(|&&x| x as usize >= count) {
                return err(format!(
                    "mesh {i} ({}) points at point {bad} of {count}",
                    m.name
                ));
            }
            if let Some(mat) = m.material
                && mat.0 >= self.materials.len()
            {
                return err(format!(
                    "mesh {i} ({}) uses missing material {}",
                    m.name, mat.0
                ));
            }
        }
        for (i, s) in self.skins.iter().enumerate() {
            if s.joints.is_empty() || s.joints.len() != s.inverse_bind.len() {
                return err(format!("skin {i} ({}) has broken bones", s.name));
            }
            if s.joints
                .iter()
                .chain(&s.skeleton)
                .any(|j| j.0 >= self.nodes.len())
            {
                return err(format!("skin {i} ({}) uses a missing node", s.name));
            }
        }
        for a in &self.animations {
            for c in &a.channels {
                if c.node.0 >= self.nodes.len() {
                    return err(format!("animation {} moves a missing node", a.name));
                }
                if c.times.is_empty() || c.times.len() != c.values.len() {
                    return err(format!(
                        "animation {} has a channel whose keys and values differ",
                        a.name
                    ));
                }
                if c.times.windows(2).any(|w| w[1] <= w[0])
                    || c.times.iter().any(|t| !t.is_finite() || *t < 0.0)
                {
                    return err(format!(
                        "animation {} has key times that do not rise",
                        a.name
                    ));
                }
            }
        }
        Ok(())
    }
}

fn finite_transform(t: &Transform) -> bool {
    t.translation.is_finite() && t.rotation.is_finite() && t.scale.is_finite()
}
