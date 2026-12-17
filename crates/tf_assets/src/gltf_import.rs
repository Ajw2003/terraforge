use crate::{MeshBuilder, MeshData, ObjectVertex};
use std::fmt;
use std::path::Path;
use tf_core::glam::{Mat3, Mat4, Vec2, Vec3, Vec4};

/// Why a model could not be loaded, in plain words.
#[derive(Debug)]
pub enum ImportError {
    /// The file could not be read or is not valid glTF.
    Unreadable(String),
    /// The file loaded but has no triangles to draw.
    NoTriangles,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the file could not be read as glTF ({why})"),
            Self::NoTriangles => write!(f, "the file has no triangles to draw"),
        }
    }
}

impl std::error::Error for ImportError {}

/// Load every mesh in a `.glb` or `.gltf` file as one object.
///
/// - Parts are placed where the file puts them, then the whole model is
///   moved so its lowest point sits on the ground at the origin.
/// - Colour comes from the material's base colour, vertex colours, and the
///   base colour picture sampled at each corner. Low-poly models that use a
///   palette picture keep their colours this way.
/// - Units stay as in the file (glTF uses metres).
pub fn import_gltf(path: &Path) -> Result<MeshData, ImportError> {
    let (doc, buffers, images) =
        gltf::import(path).map_err(|e| ImportError::Unreadable(e.to_string()))?;
    let mut out = MeshBuilder::new();
    let ctx = Ctx {
        buffers: &buffers,
        images: &images,
    };
    match doc.default_scene().or_else(|| doc.scenes().next()) {
        Some(scene) => {
            for node in scene.nodes() {
                ctx.visit(&node, Mat4::IDENTITY, &mut out);
            }
        }
        // No scene: take every mesh as it is.
        None => {
            for mesh in doc.meshes() {
                ctx.add_mesh(&mesh, Mat4::IDENTITY, &mut out);
            }
        }
    }
    let mut mesh = out.finish();
    if mesh.triangle_count() == 0 {
        return Err(ImportError::NoTriangles);
    }
    mesh.sit_on_ground();
    Ok(mesh)
}

struct Ctx<'a> {
    buffers: &'a [gltf::buffer::Data],
    images: &'a [gltf::image::Data],
}

impl Ctx<'_> {
    fn visit(&self, node: &gltf::Node, parent: Mat4, out: &mut MeshBuilder) {
        let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            self.add_mesh(&mesh, transform, out);
        }
        for child in node.children() {
            self.visit(&child, transform, out);
        }
    }

    fn add_mesh(&self, mesh: &gltf::Mesh, transform: Mat4, out: &mut MeshBuilder) {
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue; // lines and points are not drawn
            }
            let reader = prim.reader(|b| self.buffers.get(b.index()).map(|d| &d.0[..]));
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<Vec3> = positions.map(Vec3::from).collect();
            let normals: Option<Vec<Vec3>> =
                reader.read_normals().map(|n| n.map(Vec3::from).collect());
            let vertex_colors: Option<Vec<Vec4>> = reader
                .read_colors(0)
                .map(|c| c.into_rgba_f32().map(Vec4::from).collect());

            let pbr = prim.material().pbr_metallic_roughness();
            let factor = Vec4::from(pbr.base_color_factor());
            let texture = pbr.base_color_texture().and_then(|info| {
                let uvs: Vec<Vec2> = reader
                    .read_tex_coords(info.tex_coord())?
                    .into_f32()
                    .map(Vec2::from)
                    .collect();
                let image = self.images.get(info.texture().source().index())?;
                Some((uvs, image))
            });

            let color = |i: usize| -> Vec3 {
                let mut c = factor;
                if let Some(vc) = &vertex_colors {
                    c *= vc.get(i).copied().unwrap_or(Vec4::ONE);
                }
                if let Some((uvs, image)) = &texture {
                    c *= sample(image, uvs.get(i).copied().unwrap_or_default());
                }
                c.truncate()
            };

            let indices: Vec<u32> = match reader.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..positions.len() as u32).collect(),
            };
            let mirrored = transform.determinant() < 0.0;
            let normal_matrix = Mat3::from_mat4(transform).inverse().transpose();

            match &normals {
                Some(normals) => {
                    let mut part = MeshData::default();
                    for (i, p) in positions.iter().enumerate() {
                        part.vertices.push(ObjectVertex {
                            position: transform.transform_point3(*p).to_array(),
                            normal: (normal_matrix * normals.get(i).copied().unwrap_or(Vec3::Y))
                                .normalize_or(Vec3::Y)
                                .to_array(),
                            color: color(i).to_array(),
                        });
                    }
                    for tri in indices.chunks_exact(3) {
                        if tri.iter().any(|&i| i as usize >= positions.len()) {
                            continue;
                        }
                        if mirrored {
                            part.indices.extend_from_slice(&[tri[0], tri[2], tri[1]]);
                        } else {
                            part.indices.extend_from_slice(tri);
                        }
                    }
                    out.append(&part, Mat4::IDENTITY);
                }
                // No normals in the file: use flat shading.
                None => {
                    for tri in indices.chunks_exact(3) {
                        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
                        if a.max(b).max(c) >= positions.len() {
                            continue;
                        }
                        let p = |i: usize| transform.transform_point3(positions[i]);
                        let avg = (color(a) + color(b) + color(c)) / 3.0;
                        if mirrored {
                            out.triangle(p(a), p(c), p(b), avg);
                        } else {
                            out.triangle(p(a), p(b), p(c), avg);
                        }
                    }
                }
            }
        }
    }
}

/// Colour of a picture at a texture coordinate, repeating outside 0..1,
/// as linear RGBA.
fn sample(image: &gltf::image::Data, uv: Vec2) -> Vec4 {
    use gltf::image::Format;
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 {
        return Vec4::ONE;
    }
    let x = ((uv.x.rem_euclid(1.0) * w as f32) as usize).min(w - 1);
    let y = ((uv.y.rem_euclid(1.0) * h as f32) as usize).min(h - 1);
    let px = |channels: usize| &image.pixels[(y * w + x) * channels..];
    let srgb = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    match image.format {
        Format::R8G8B8A8 => {
            let p = px(4);
            Vec4::new(srgb(p[0]), srgb(p[1]), srgb(p[2]), p[3] as f32 / 255.0)
        }
        Format::R8G8B8 => {
            let p = px(3);
            Vec4::new(srgb(p[0]), srgb(p[1]), srgb(p[2]), 1.0)
        }
        Format::R8 => {
            let g = srgb(px(1)[0]);
            Vec4::new(g, g, g, 1.0)
        }
        // Rare formats: ignore the picture and keep the base colour.
        _ => Vec4::ONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal glTF: one red triangle, lifted 5 m up, with no normals.
    fn write_triangle_gltf(dir: &Path) -> std::path::PathBuf {
        let mut bin = Vec::new();
        for v in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]] {
            for f in v {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        let b64 = base64_encode(&bin);
        let json = format!(
            r#"{{
  "asset": {{"version": "2.0"}},
  "scene": 0,
  "scenes": [{{"nodes": [0]}}],
  "nodes": [{{"mesh": 0, "translation": [0, 5, 0]}}],
  "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0}}, "material": 0}}]}}],
  "materials": [{{"pbrMetallicRoughness": {{"baseColorFactor": [1, 0, 0, 1]}}}}],
  "buffers": [{{"byteLength": 36, "uri": "data:application/octet-stream;base64,{b64}"}}],
  "bufferViews": [{{"buffer": 0, "byteLength": 36}}],
  "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                  "min": [0, 0, 0], "max": [1, 2, 0]}}]
}}"#
        );
        let path = dir.join("triangle.gltf");
        std::fs::write(&path, json).unwrap();
        path
    }

    fn base64_encode(data: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for chunk in data.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
            for i in 0..4 {
                if i <= chunk.len() {
                    s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    #[test]
    fn imports_triangle_with_colour_and_sits_on_ground() {
        let dir = std::env::temp_dir().join(format!("tf_assets_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mesh = import_gltf(&write_triangle_gltf(&dir)).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
        let (lo, hi) = mesh.bounds();
        assert!(lo.y.abs() < 1e-5, "moved down to the ground");
        assert!((hi.y - 2.0).abs() < 1e-5);
        assert_eq!(mesh.vertices[0].color, [1.0, 0.0, 0.0]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_is_a_plain_error() {
        let err = import_gltf(Path::new("does/not/exist.glb")).unwrap_err();
        assert!(err.to_string().contains("could not be read"));
    }
}
