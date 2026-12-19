//! glTF 2.0 (`.gltf` and `.glb`): shapes, skeletons, skin weights and
//! animations.

use super::{ImportError, Imported};
use crate::character::Character;
use crate::clip::{Clip, Interpolation, Key, Track};
use crate::library;
use crate::mesh::{DEFAULT_COLOR, Mesh, Skin};
use crate::names::humanoid_name;
use crate::skeleton::{Bone, Side, Skeleton};
use crate::transform::Transform;
use base64::Engine;
use glam::{Mat4, Quat, Vec3};
use gltf::animation::util::ReadOutputs;
use std::collections::HashMap;
use std::path::Path;

pub fn load(path: &Path, name: &str) -> Result<Imported, ImportError> {
    let bytes = std::fs::read(path)?;
    let base = path.parent().unwrap_or(Path::new("."));
    parse(&bytes, name, |uri| {
        std::fs::read(base.join(percent_decode(uri)))
    })
}

/// Read glTF or GLB bytes. `read_file` loads buffers stored in other files.
pub fn parse(
    bytes: &[u8],
    name: &str,
    read_file: impl Fn(&str) -> std::io::Result<Vec<u8>>,
) -> Result<Imported, ImportError> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| ImportError::Broken(e.to_string()))?;
    let doc = &gltf.document;
    let mut buffers = Vec::new();
    for buffer in doc.buffers() {
        let data = match buffer.source() {
            gltf::buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or_else(|| ImportError::Broken("missing binary data".into()))?,
            gltf::buffer::Source::Uri(uri) => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    let encoded = rest.split_once("base64,").map_or("", |(_, d)| d);
                    base64::engine::general_purpose::STANDARD
                        .decode(encoded)
                        .map_err(|e| ImportError::Broken(e.to_string()))?
                } else {
                    read_file(uri)?
                }
            }
        };
        buffers.push(data);
    }
    let get = |b: gltf::Buffer<'_>| buffers.get(b.index()).map(|d| &d[..]);
    // Colour pictures, read the first time a part uses one.
    let mut pictures: HashMap<usize, Option<image::RgbaImage>> = HashMap::new();
    let read_picture = |img: gltf::Image<'_>| -> Option<image::RgbaImage> {
        let bytes = match img.source() {
            gltf::image::Source::View { view, .. } => {
                let data = buffers.get(view.buffer().index())?;
                data.get(view.offset()..view.offset() + view.length())?
                    .to_vec()
            }
            gltf::image::Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
                Some(rest) => base64::engine::general_purpose::STANDARD
                    .decode(rest.split_once("base64,")?.1)
                    .ok()?,
                None => read_file(uri).ok()?,
            },
        };
        Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
    };
    let mut coloured_from_pictures = false;

    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or(ImportError::Empty)?;

    // World matrix and parent of every node in the scene.
    let node_count = doc.nodes().count();
    let mut world = vec![Mat4::IDENTITY; node_count];
    let mut parent: Vec<Option<usize>> = vec![None; node_count];
    let mut in_scene = vec![false; node_count];
    let mut stack: Vec<(gltf::Node<'_>, Mat4)> =
        scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent_world)) = stack.pop() {
        let w = parent_world * Mat4::from_cols_array_2d(&node.transform().matrix());
        world[node.index()] = w;
        in_scene[node.index()] = true;
        for child in node.children() {
            parent[child.index()] = Some(node.index());
            stack.push((child, w));
        }
    }

    // The skeleton: the first skin used by a mesh in the scene.
    let skin = doc
        .nodes()
        .filter(|n| in_scene[n.index()] && n.mesh().is_some())
        .find_map(|n| n.skin());
    let mut notes = Vec::new();
    let mut skeleton = None;
    let mut bone_of_node: HashMap<usize, usize> = HashMap::new();
    let mut joint_to_bone: Vec<usize> = Vec::new();
    let mut inverse_bind = Vec::new();
    if let Some(skin) = &skin {
        let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let is_joint = |n: usize| joints.contains(&n);
        let depth = |mut n: usize| {
            let mut d = 0;
            while let Some(p) = parent[n] {
                d += 1;
                n = p;
            }
            d
        };
        let mut order = joints.clone();
        order.sort_by_key(|&n| depth(n));
        for (b, &n) in order.iter().enumerate() {
            bone_of_node.insert(n, b);
        }
        let bone_parent = |n: usize| {
            let mut cur = parent[n];
            while let Some(p) = cur {
                if is_joint(p) {
                    return bone_of_node.get(&p).copied();
                }
                cur = parent[p];
            }
            None
        };
        let mut bones = Vec::new();
        for &n in &order {
            let node = doc.nodes().nth(n).expect("joint node exists");
            let bp = bone_parent(n);
            let local = match bp {
                Some(p) => world[order[p]].inverse() * world[n],
                None => world[n],
            };
            let raw_name = node
                .name()
                .map_or_else(|| format!("Bone {n}"), String::from);
            let unity = humanoid_name(&raw_name).map(String::from);
            let side = match unity.as_deref() {
                Some(u) if u.starts_with("Left") => Side::Left,
                Some(u) if u.starts_with("Right") => Side::Right,
                _ => Side::Middle,
            };
            bones.push(Bone {
                label: unity
                    .as_deref()
                    .map_or_else(|| raw_name.clone(), plain_label),
                name: raw_name,
                parent: bp,
                rest: Transform::from_matrix(local),
                tip: Vec3::ZERO,
                side,
                deform: true,
                unity,
            });
        }
        // Tips: toward the children, or onward in the same direction for ends.
        for b in 0..bones.len() {
            let head = world[order[b]].w_axis.truncate();
            let kids: Vec<Vec3> = (0..bones.len())
                .filter(|&c| bones[c].parent == Some(b))
                .map(|c| world[order[c]].w_axis.truncate())
                .collect();
            let end = if kids.is_empty() {
                let from = bones[b]
                    .parent
                    .map_or(head - Vec3::Y * 0.1, |p| world[order[p]].w_axis.truncate());
                head + (head - from) * 0.4
            } else {
                kids.iter().sum::<Vec3>() / kids.len() as f32
            };
            bones[b].tip = world[order[b]].inverse().transform_point3(end);
        }
        let ibm: Vec<Mat4> = skin
            .reader(get)
            .read_inverse_bind_matrices()
            .map(|it| it.map(|m| Mat4::from_cols_array_2d(&m)).collect())
            .unwrap_or_else(|| joints.iter().map(|&n| world[n].inverse()).collect());
        joint_to_bone = joints.iter().map(|n| bone_of_node[n]).collect();
        inverse_bind = vec![Mat4::IDENTITY; bones.len()];
        for (j, m) in ibm.into_iter().enumerate() {
            if let Some(&b) = joint_to_bone.get(j) {
                inverse_bind[b] = m;
            }
        }
        skeleton = Some(Skeleton { bones });
    }

    // Meshes.
    let mut mesh = Mesh::default();
    let mut joints_out: Vec<[u16; 4]> = Vec::new();
    let mut weights_out: Vec<[f32; 4]> = Vec::new();
    for node in doc.nodes().filter(|n| in_scene[n.index()]) {
        let Some(node_mesh) = node.mesh() else {
            continue;
        };
        let skinned_here = skin
            .as_ref()
            .zip(node.skin())
            .is_some_and(|(a, b)| a.index() == b.index());
        // Rigid parts (a hat on a head bone) follow their nearest bone.
        let rigid_bone = if skinned_here {
            None
        } else {
            let mut cur = Some(node.index());
            let mut found = None;
            while let Some(n) = cur {
                if let Some(&b) = bone_of_node.get(&n) {
                    found = Some(b);
                    break;
                }
                cur = parent[n];
            }
            found.or(skeleton.as_ref().map(|_| 0))
        };
        let m = if skinned_here {
            Mat4::IDENTITY
        } else {
            world[node.index()]
        };
        for prim in node_mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(get);
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let mut part = Mesh {
                positions: positions.map(Vec3::from_array).collect(),
                ..Default::default()
            };
            let n = part.positions.len();
            part.normals = reader
                .read_normals()
                .map(|it| it.map(Vec3::from_array).collect())
                .unwrap_or_default();
            let factor = prim.material().pbr_metallic_roughness().base_color_factor();
            part.colors = reader
                .read_colors(0)
                .map(|c| {
                    c.into_rgb_f32()
                        .map(|c| [c[0] * factor[0], c[1] * factor[1], c[2] * factor[2]])
                        .collect()
                })
                .unwrap_or_else(|| {
                    let c = if factor == [1.0; 4] {
                        DEFAULT_COLOR
                    } else {
                        [factor[0], factor[1], factor[2]]
                    };
                    vec![c; n]
                });
            // A colour picture: each point takes the colour under it.
            if let Some(info) = prim
                .material()
                .pbr_metallic_roughness()
                .base_color_texture()
                && let Some(uvs) = reader.read_tex_coords(info.tex_coord())
            {
                let index = info.texture().source().index();
                let picture = pictures
                    .entry(index)
                    .or_insert_with(|| read_picture(info.texture().source()));
                if let Some(pic) = picture {
                    // Plain parts take the material's tint; painted points keep their own.
                    let plain = part.colors.iter().all(|c| *c == DEFAULT_COLOR);
                    for (c, uv) in part.colors.iter_mut().zip(uvs.into_f32()) {
                        let p = sample_picture(pic, uv);
                        let under = if plain {
                            [factor[0], factor[1], factor[2]]
                        } else {
                            *c
                        };
                        *c = [0, 1, 2].map(|k| (under[k] * p[k]).clamp(0.0, 1.0));
                    }
                    coloured_from_pictures = true;
                }
            }
            part.indices = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..n as u32).collect());
            part.tidy();
            part.transform(m);
            if skeleton.is_some() {
                if skinned_here {
                    let js: Vec<[u16; 4]> = reader
                        .read_joints(0)
                        .map(|j| j.into_u16().collect())
                        .unwrap_or_else(|| vec![[0; 4]; n]);
                    let ws: Vec<[f32; 4]> = reader
                        .read_weights(0)
                        .map(|w| w.into_f32().collect())
                        .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; n]);
                    for (j, w) in js.iter().zip(&ws) {
                        let remapped =
                            j.map(|k| joint_to_bone.get(k as usize).copied().unwrap_or(0) as u16);
                        let sum: f32 = w.iter().sum();
                        let w = if sum > 0.0 {
                            w.map(|x| x / sum)
                        } else {
                            [1.0, 0.0, 0.0, 0.0]
                        };
                        joints_out.push(remapped);
                        weights_out.push(w);
                    }
                } else {
                    let b = rigid_bone.unwrap_or(0) as u16;
                    joints_out.extend(std::iter::repeat_n([b, 0, 0, 0], n));
                    weights_out.extend(std::iter::repeat_n([1.0, 0.0, 0.0, 0.0], n));
                }
            }
            mesh.append(&part);
        }
    }
    if mesh.triangle_count() == 0 {
        return Err(ImportError::Empty);
    }
    if coloured_from_pictures {
        notes.push(
            "Colours come from the model's colour picture, one colour at each point, so fine detail is softer."
                .into(),
        );
    } else if doc.textures().next().is_some() {
        notes.push("Textures are not shown yet; the model uses its base colours.".into());
    }
    if doc.skins().count() > 1 {
        notes.push("This file has more than one skeleton. Only the first one came in.".into());
    }

    // Animations, for bones only.
    let mut clips = Vec::new();
    if let Some(sk) = &skeleton {
        for (k, anim) in doc.animations().enumerate() {
            let mut tracks: HashMap<usize, Track> = HashMap::new();
            let mut length = 0.0f32;
            for channel in anim.channels() {
                let node = channel.target().node().index();
                let Some(&bone) = bone_of_node.get(&node) else {
                    continue;
                };
                let reader = channel.reader(get);
                let (Some(inputs), Some(outputs)) = (reader.read_inputs(), reader.read_outputs())
                else {
                    continue;
                };
                let times: Vec<f32> = inputs.collect();
                length = length.max(times.last().copied().unwrap_or(0.0));
                let sampler = channel.sampler();
                let cubic = sampler.interpolation() == gltf::animation::Interpolation::CubicSpline;
                let pick = |i: usize| if cubic { i * 3 + 1 } else { i };
                // A root bone's keys are relative to its node parent; move
                // them into model space like its rest transform.
                let lift = if sk.bones[bone].parent.is_none() {
                    parent[node].map_or(Mat4::IDENTITY, |p| world[p])
                } else {
                    Mat4::IDENTITY
                };
                let (lift_s, lift_r, _) = lift.to_scale_rotation_translation();
                let track = tracks.entry(bone).or_insert_with(|| Track {
                    bone: sk.bones[bone].name.clone(),
                    ..Default::default()
                });
                track.interpolation = match sampler.interpolation() {
                    gltf::animation::Interpolation::Step => Interpolation::Step,
                    gltf::animation::Interpolation::CubicSpline => Interpolation::Smooth,
                    _ => Interpolation::Linear,
                };
                match outputs {
                    ReadOutputs::Translations(it) => {
                        let v: Vec<[f32; 3]> = it.collect();
                        track.translation = keys(&times, |i| {
                            v.get(pick(i))
                                .map(|t| lift.transform_point3(Vec3::from_array(*t)))
                        });
                    }
                    ReadOutputs::Rotations(it) => {
                        let v: Vec<[f32; 4]> = it.into_f32().collect();
                        track.rotation = keys(&times, |i| {
                            v.get(pick(i))
                                .map(|q| (lift_r * Quat::from_array(*q)).normalize())
                        });
                    }
                    ReadOutputs::Scales(it) => {
                        let v: Vec<[f32; 3]> = it.collect();
                        track.scale = keys(&times, |i| {
                            v.get(pick(i)).map(|s| lift_s * Vec3::from_array(*s))
                        });
                    }
                    ReadOutputs::MorphTargetWeights(_) => {}
                }
            }
            if tracks.is_empty() {
                continue;
            }
            let mut tracks: Vec<(usize, Track)> = tracks.into_iter().collect();
            tracks.sort_by_key(|(b, _)| *b);
            clips.push(Clip {
                name: anim
                    .name()
                    .map_or_else(|| format!("Animation {}", k + 1), String::from),
                length,
                // TerraForge writes "loop" in the animation's extras; other
                // files have no say, so their clips repeat.
                looping: anim
                    .extras()
                    .as_ref()
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw.get()).ok())
                    .and_then(|v| v.get("loop")?.as_bool())
                    .unwrap_or(true),
                tracks: tracks.into_iter().map(|(_, t)| t).collect(),
                layers: Vec::new(),
            });
        }
    }

    let mut character = Character::from_mesh(name, mesh);
    if let Some(sk) = skeleton {
        let skin = Skin {
            joints: joints_out,
            weights: weights_out,
            inverse_bind,
        };
        let body = library::guess_body(&sk);
        if body == crate::rig::BodyType::TwoLegs {
            // Add the starter clips the file does not already have.
            let starters = library::starter_clips(&sk, body);
            for clip in starters {
                if !clips.iter().any(|c| c.name == clip.name) {
                    clips.push(clip);
                }
            }
        }
        character.body = Some(body);
        character.skin = Some(skin);
        character.skeleton = Some(sk);
        character.skeleton_from_file = true;
        character.clips = clips;
    } else if doc.animations().next().is_some() {
        notes.push("The file has animations but no skeleton, so they were left out.".into());
    }
    Ok(Imported { character, notes })
}

fn keys<T>(times: &[f32], value: impl Fn(usize) -> Option<T>) -> Vec<Key<T>> {
    times
        .iter()
        .enumerate()
        .filter_map(|(i, &time)| value(i).map(|value| Key::new(time, value)))
        .collect()
}

/// "LeftUpperArm" becomes "Left upper arm".
fn plain_label(unity: &str) -> String {
    let mut out = String::new();
    for (i, c) in unity.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn percent_decode(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&uri[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The colour of a picture at a texture position, in linear RGB, averaging a
/// few pixels around it so one point isn't a stray pixel.
fn sample_picture(pic: &image::RgbaImage, uv: [f32; 2]) -> [f32; 3] {
    let (w, h) = (pic.width().max(1), pic.height().max(1));
    let to_linear = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let cx = (uv[0].rem_euclid(1.0) * w as f32) as i64;
    let cy = (uv[1].rem_euclid(1.0) * h as f32) as i64;
    let mut sum = [0.0f32; 3];
    let mut n = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, w as i64 - 1) as u32;
            let y = (cy + dy).clamp(0, h as i64 - 1) as u32;
            let p = pic.get_pixel(x, y).0;
            for k in 0..3 {
                sum[k] += to_linear(p[k]);
            }
            n += 1.0;
        }
    }
    sum.map(|v| v / n)
}
