//! Putting a character (model, skeleton, skin and clips) into a [`Scene`].
//!
//! The layout matches the character .glb that `tf_anim::export` writes, so
//! engines treat both the same way:
//!
//! ```text
//! <name>               placed in the world (the root moves it)
//! |- <name>_Model      the skinned mesh
//! |- Hips ...          the bones, names kept, Humanoid names in extras
//! ```

use crate::scene::{
    Animation, Channel, Interpolation, MaterialId, Mesh, NodeId, Scene, Skin, Transform, Values,
};
use serde_json::json;
use tf_anim::{Character, Pose};

/// Where a character ended up in the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterNodes {
    /// The node that places the whole character.
    pub root: NodeId,
    /// The node holding the (skinned) mesh.
    pub model: NodeId,
    /// One node per bone, in skeleton order. Empty when not rigged.
    pub bones: Vec<NodeId>,
}

/// Add `ch` under `parent`, placed at `place`. `pose` sets where the bones
/// rest in the file (None: the skeleton's rest pose). `uvs`, when given,
/// are texture positions, one per point of `ch.mesh`.
pub fn add_character(
    scene: &mut Scene,
    ch: &Character,
    parent: Option<NodeId>,
    place: Transform,
    pose: Option<&Pose>,
    material: Option<MaterialId>,
    uvs: Option<&[[f32; 2]]>,
) -> CharacterNodes {
    let rigged = ch.is_rigged();
    let root = scene.add_node(crate::scene::Node::new(ch.name.clone(), parent, place));
    let mesh = &ch.mesh;
    let colors = (mesh.colors.len() == mesh.positions.len()).then(|| {
        mesh.colors
            .iter()
            .map(|c| [c[0], c[1], c[2], 1.0])
            .collect()
    });
    let mut out = Mesh {
        name: ch.name.clone(),
        positions: mesh.positions.clone(),
        normals: if mesh.normals.len() == mesh.positions.len() {
            mesh.normals.clone()
        } else {
            Vec::new()
        },
        colors,
        uvs: uvs
            .filter(|u| u.len() == mesh.positions.len())
            .map(<[_]>::to_vec),
        joints: None,
        weights: None,
        indices: mesh.indices.clone(),
        material,
    };
    let mut bones = Vec::new();
    let mut skin_id = None;
    if let (true, Some(skel), Some(skin)) = (rigged, &ch.skeleton, &ch.skin) {
        let rest = Pose::rest(skel);
        let pose = pose
            .filter(|p| p.local.len() == skel.len())
            .unwrap_or(&rest);
        // Add parents before their children, whatever order the skeleton
        // lists them in. A bone whose parent is missing hangs off the root.
        let mut slots: Vec<Option<NodeId>> = vec![None; skel.len()];
        let mut left: Vec<usize> = (0..skel.len()).collect();
        while !left.is_empty() {
            let before = left.len();
            left.retain(|&i| {
                let bone = &skel.bones[i];
                let parent = match bone.parent {
                    Some(p) if p < skel.len() && p != i => match slots[p] {
                        Some(n) => n,
                        None => return true,
                    },
                    _ => root,
                };
                let mut node =
                    crate::scene::Node::new(bone.name.clone(), Some(parent), pose.local[i]);
                if let Some(u) = &bone.unity {
                    node.extras = Some(json!({ "unityHumanBone": u }));
                }
                slots[i] = Some(scene.add_node(node));
                false
            });
            if left.len() == before {
                // A loop of parents: hang the rest off the root.
                for &i in &left {
                    let node = crate::scene::Node::new(
                        skel.bones[i].name.clone(),
                        Some(root),
                        pose.local[i],
                    );
                    slots[i] = Some(scene.add_node(node));
                }
                left.clear();
            }
        }
        bones = slots.into_iter().map(|s| s.unwrap_or(root)).collect();
        if skin.joints.len() == mesh.positions.len() && skin.weights.len() == mesh.positions.len() {
            out.joints = Some(skin.joints.clone());
            out.weights = Some(skin.weights.clone());
            let inverse_bind = if skin.inverse_bind.len() == skel.len() {
                skin.inverse_bind.clone()
            } else {
                skel.inverse_bind()
            };
            let top = (0..skel.len()).find(|&i| skel.bones[i].parent.is_none());
            skin_id = Some(scene.add_skin(Skin {
                name: format!("{}_Skin", ch.name),
                joints: bones.clone(),
                inverse_bind,
                skeleton: top.map(|i| bones[i]),
            }));
        }
    }
    let mesh_id = scene.add_mesh(out);
    let mut model = crate::scene::Node::new(
        format!("{}_Model", ch.name),
        Some(root),
        Transform::IDENTITY,
    );
    model.mesh = Some(mesh_id);
    model.skin = skin_id;
    let model = scene.add_node(model);
    CharacterNodes { root, model, bones }
}

/// Each of the character's clips as an animation of its bones, named
/// `<prefix><clip name>`. Clips with no bone the skeleton knows are skipped.
pub fn clip_animations(ch: &Character, nodes: &CharacterNodes, prefix: &str) -> Vec<Animation> {
    let Some(skel) = &ch.skeleton else {
        return Vec::new();
    };
    if nodes.bones.len() != skel.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for clip in &ch.clips {
        // Layers merged in, and Smooth or Ease shapes written as many
        // straight-line keys, as the character's own .glb export does.
        let (clip, shapes) = tf_anim::bake::for_gltf(clip, skel);
        let mut channels = Vec::new();
        for (track, &shape) in clip.tracks.iter().zip(&shapes) {
            let Some(bone) = skel.find(&track.bone) else {
                continue;
            };
            let node = nodes.bones[bone];
            let interpolation = if shape == "STEP" {
                Interpolation::Step
            } else {
                Interpolation::Linear
            };
            let mut add = |times: Vec<f32>, values: Values| {
                if let Some((times, values)) = rising(times, values) {
                    channels.push(Channel {
                        node,
                        times,
                        values,
                        interpolation,
                    });
                }
            };
            if !track.translation.is_empty() {
                add(
                    track.translation.iter().map(|k| k.time).collect(),
                    Values::Translation(track.translation.iter().map(|k| k.value).collect()),
                );
            }
            if !track.rotation.is_empty() {
                add(
                    track.rotation.iter().map(|k| k.time).collect(),
                    Values::Rotation(crate::timeline::continuous(
                        track.rotation.iter().map(|k| k.value.normalize()).collect(),
                    )),
                );
            }
            if !track.scale.is_empty() {
                add(
                    track.scale.iter().map(|k| k.time).collect(),
                    Values::Scale(track.scale.iter().map(|k| k.value).collect()),
                );
            }
        }
        if !channels.is_empty() {
            out.push(Animation {
                name: format!("{prefix}{}", clip.name),
                channels,
                extras: Some(json!({ "loop": clip.looping, "length": clip.length })),
            });
        }
    }
    out
}

/// Keys with rising times only (a key at the same time as the one before
/// is dropped), as glTF asks. None if nothing is left.
fn rising(times: Vec<f32>, values: Values) -> Option<(Vec<f32>, Values)> {
    let keep: Vec<usize> = {
        let mut keep = Vec::new();
        let mut last = f32::NEG_INFINITY;
        for (i, &t) in times.iter().enumerate() {
            if t.is_finite() && t >= 0.0 && t > last {
                keep.push(i);
                last = t;
            }
        }
        keep
    };
    if keep.is_empty() || times.len() != values.len() {
        return None;
    }
    let pick = |i: &usize| times[*i];
    let times: Vec<f32> = keep.iter().map(pick).collect();
    let values = match values {
        Values::Translation(v) => Values::Translation(keep.iter().map(|&i| v[i]).collect()),
        Values::Rotation(v) => Values::Rotation(keep.iter().map(|&i| v[i]).collect()),
        Values::Scale(v) => Values::Scale(keep.iter().map(|&i| v[i]).collect()),
    };
    Some((times, values))
}
