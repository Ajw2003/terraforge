//! Wavefront OBJ: a plain text list of points and faces. Shapes only.

use super::ImportError;
use crate::mesh::{DEFAULT_COLOR, Mesh};
use glam::Vec3;
use std::collections::HashMap;

/// The `.mtl` file an OBJ points to, if any.
pub fn find_material_file(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("mtllib "))
        .map(str::trim)
}

/// Read OBJ text. `mtl` is the material file's text, for colours.
pub fn parse(text: &str, mtl: Option<&str>) -> Result<Mesh, ImportError> {
    let colors = mtl.map(material_colors).unwrap_or_default();
    let mut positions: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut mesh = Mesh::default();
    let mut color = DEFAULT_COLOR;
    // One output vertex per (position, normal, colour) combination.
    let mut seen: HashMap<(usize, Option<usize>, [u32; 3]), u32> = HashMap::new();

    for (line_no, line) in text.lines().enumerate() {
        let mut parts = line.split_whitespace();
        let Some(kind) = parts.next() else { continue };
        let bad = |what: &str| ImportError::Broken(format!("line {}: {what}", line_no + 1));
        match kind {
            "v" => positions.push(read_vec3(&mut parts).ok_or_else(|| bad("bad point"))?),
            "vn" => normals.push(read_vec3(&mut parts).ok_or_else(|| bad("bad normal"))?),
            "usemtl" => {
                color = parts
                    .next()
                    .and_then(|n| colors.get(n).copied())
                    .unwrap_or(DEFAULT_COLOR);
            }
            "f" => {
                let mut corners = Vec::new();
                for corner in parts {
                    let mut fields = corner.split('/');
                    let p =
                        resolve(fields.next(), positions.len()).ok_or_else(|| bad("bad face"))?;
                    let _uv = fields.next();
                    let n = resolve(fields.next(), normals.len());
                    let key = (p, n, color.map(f32::to_bits));
                    let index = *seen.entry(key).or_insert_with(|| {
                        mesh.positions.push(positions[p]);
                        mesh.normals.push(n.map_or(Vec3::ZERO, |n| normals[n]));
                        mesh.colors.push(color);
                        (mesh.positions.len() - 1) as u32
                    });
                    corners.push(index);
                }
                for k in 1..corners.len().saturating_sub(1) {
                    mesh.indices
                        .extend_from_slice(&[corners[0], corners[k], corners[k + 1]]);
                }
            }
            _ => {}
        }
    }
    if mesh.normals.contains(&Vec3::ZERO) {
        mesh.normals.clear();
    }
    mesh.tidy();
    Ok(mesh)
}

fn read_vec3<'a>(parts: &mut impl Iterator<Item = &'a str>) -> Option<Vec3> {
    let mut v = [0.0f32; 3];
    for x in &mut v {
        *x = parts.next()?.parse().ok()?;
    }
    Some(Vec3::from_array(v))
}

/// OBJ counts from 1; negative numbers count back from the latest.
fn resolve(field: Option<&str>, len: usize) -> Option<usize> {
    let i: i64 = field.filter(|f| !f.is_empty())?.parse().ok()?;
    let index = if i < 0 { len as i64 + i } else { i - 1 };
    (0..len as i64).contains(&index).then_some(index as usize)
}

fn material_colors(text: &str) -> HashMap<String, [f32; 3]> {
    let mut out = HashMap::new();
    let mut current = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("newmtl") => current = parts.next().map(String::from),
            Some("Kd") => {
                if let (Some(name), Some(c)) = (&current, read_vec3(&mut parts)) {
                    out.insert(name.clone(), c.to_array());
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_square_with_a_colour() {
        let obj = "mtllib a.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nusemtl red\nf 1 2 3 4\n";
        let mtl = "newmtl red\nKd 1 0 0\n";
        assert_eq!(find_material_file(obj), Some("a.mtl"));
        let m = parse(obj, Some(mtl)).unwrap();
        assert_eq!(m.triangle_count(), 2);
        assert_eq!(m.vertex_count(), 4);
        assert_eq!(m.colors[0], [1.0, 0.0, 0.0]);
        assert!(m.normals.iter().all(|n| n.z > 0.99));
    }

    #[test]
    fn handles_slashes_and_negative_indices() {
        let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nf -3//1 -2//1 -1//1\n";
        let m = parse(obj, None).unwrap();
        assert_eq!(m.triangle_count(), 1);
    }

    #[test]
    fn reports_bad_faces() {
        assert!(parse("v 0 0 0\nf 1 2 3\n", None).is_err());
    }
}
