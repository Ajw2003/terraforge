//! Ground helpers shared by the engine exports. Unlike the Unity export,
//! which mirrors X, Godot, Unreal and USD all keep TerraForge's grid order:
//! row `r` is grid z = r and column `c` is grid x = c.

use tf_assets::{MeshData, ObjectVertex};
use tf_terrain::{Heightmap, PaintLayers, build_mesh};

/// The ground as a mesh with the paint mixed into its vertex colours
/// (linear light), the same triangles the editor draws.
pub fn ground_mesh(hm: &Heightmap, paint: &PaintLayers) -> MeshData {
    let mesh = build_mesh(hm, paint);
    MeshData {
        vertices: mesh
            .vertices
            .iter()
            .map(|v| ObjectVertex {
                position: v.position,
                normal: v.normal,
                color: [v.color[0], v.color[1], v.color[2]],
            })
            .collect(),
        indices: mesh.indices,
    }
}

/// Heights resampled onto a `nx` by `nz` grid that covers the same ground,
/// row by row from z = 0, x first.
pub(crate) fn resample_heights(hm: &Heightmap, nx: usize, nz: usize) -> Vec<f32> {
    let size = hm.size();
    let mut out = Vec::with_capacity(nx * nz);
    for row in 0..nz {
        let z = along(row, nz) * size.y;
        for col in 0..nx {
            out.push(hm.sample(along(col, nx) * size.x, z));
        }
    }
    out
}

/// Each paint layer's cover resampled onto a `nx` by `nz` grid in grid order,
/// 0..=255. At every point the layers add up to exactly 255, so an engine
/// that blends layers by weight shows the same mix as TerraForge.
pub fn layer_masks_grid(hm: &Heightmap, paint: &PaintLayers, nx: usize, nz: usize) -> Vec<Vec<u8>> {
    let layers = paint.layers().len();
    let size = hm.size();
    let spacing = hm.spacing();
    let mut out = vec![Vec::with_capacity(nx * nz); layers];
    let mut mix = vec![0.0f32; layers];
    for row in 0..nz {
        let z = along(row, nz) * size.y;
        for col in 0..nx {
            let x = along(col, nx) * size.x;
            for (l, m) in mix.iter_mut().enumerate() {
                *m = paint.sample(l, x, z, spacing);
            }
            for (l, v) in to_255(&mix).into_iter().enumerate() {
                out[l].push(v);
            }
        }
    }
    out
}

/// Where point `i` of `n` lies across the ground, 0..=1.
fn along(i: usize, n: usize) -> f32 {
    if n <= 1 {
        0.0
    } else {
        i as f32 / (n - 1) as f32
    }
}

/// Weights scaled to whole numbers that add up to exactly 255, giving the
/// leftover to the largest remainders.
fn to_255(weights: &[f32]) -> Vec<u8> {
    if weights.is_empty() {
        return Vec::new();
    }
    let total: f32 = weights.iter().map(|w| w.max(0.0)).sum();
    if total <= 0.0 {
        let mut out = vec![0; weights.len()];
        out[0] = 255;
        return out;
    }
    let scaled: Vec<f32> = weights.iter().map(|w| w.max(0.0) / total * 255.0).collect();
    let mut out: Vec<u8> = scaled.iter().map(|s| s.floor() as u8).collect();
    let mut left = 255u32.saturating_sub(out.iter().map(|&v| v as u32).sum::<u32>());
    let mut order: Vec<usize> = (0..scaled.len()).collect();
    order.sort_by(|&a, &b| {
        let ra = scaled[a] - scaled[a].floor();
        let rb = scaled[b] - scaled[b].floor();
        rb.total_cmp(&ra).then(a.cmp(&b))
    });
    for i in order {
        if left == 0 {
            break;
        }
        out[i] += 1;
        left -= 1;
    }
    out
}

/// Heights packed into 16-bit values: `lo` is 0 and `hi` is 65535 (all 0
/// when the ground is flat).
pub(crate) fn pack16(heights: &[f32], lo: f32, hi: f32) -> Vec<u16> {
    let span = hi - lo;
    heights
        .iter()
        .map(|&h| {
            if span > 0.0 {
                (((h - lo) / span).clamp(0.0, 1.0) * 65535.0).round() as u16
            } else {
                0
            }
        })
        .collect()
}

/// 16-bit little-endian values, the `.r16` / `.raw` layout.
pub(crate) fn raw16(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A 16-bit greyscale PNG.
pub(crate) fn png16(values: &[u16], width: usize, height: usize) -> std::io::Result<Vec<u8>> {
    // PNG keeps 16-bit samples big-endian.
    let be: Vec<u8> = values.iter().flat_map(|v| v.to_be_bytes()).collect();
    encode(&be, width, height, png::BitDepth::Sixteen)
}

/// An 8-bit greyscale PNG.
pub(crate) fn png8(values: &[u8], width: usize, height: usize) -> std::io::Result<Vec<u8>> {
    encode(values, width, height, png::BitDepth::Eight)
}

fn encode(
    data: &[u8],
    width: usize,
    height: usize,
    depth: png::BitDepth,
) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width as u32, height as u32);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(depth);
        let mut writer = enc.write_header().map_err(std::io::Error::other)?;
        writer
            .write_image_data(data)
            .map_err(std::io::Error::other)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_add_up_to_255() {
        assert_eq!(to_255(&[1.0, 1.0, 1.0]), vec![85, 85, 85]);
        assert_eq!(to_255(&[0.5, 0.5]), vec![128, 127]);
        assert_eq!(to_255(&[0.0, 0.0]), vec![255, 0]);
        let v = to_255(&[0.1, 0.2, 0.7]);
        assert_eq!(v.iter().map(|&x| x as u32).sum::<u32>(), 255);
    }

    #[test]
    fn resampling_keeps_corners_and_grid_order() {
        let mut hm = Heightmap::flat(5, 3, 1.0);
        hm.set(4, 0, 8.0); // high x, z = 0
        hm.set(0, 2, 4.0); // x = 0, far z
        let h = resample_heights(&hm, 9, 5);
        assert_eq!(h.len(), 45);
        assert_eq!(h[8], 8.0, "row 0, last column is high x");
        assert_eq!(h[4 * 9], 4.0, "last row, first column is far z");
        assert_eq!(h[0], 0.0);
    }

    #[test]
    fn masks_cover_every_point() {
        let hm = Heightmap::flat(4, 4, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let masks = layer_masks_grid(&hm, &paint, 6, 6);
        assert_eq!(masks.len(), paint.layers().len());
        for i in 0..36 {
            let sum: u32 = masks.iter().map(|m| m[i] as u32).sum();
            assert_eq!(sum, 255);
        }
    }

    #[test]
    fn packing_spans_the_range() {
        assert_eq!(pack16(&[-2.0, 3.0, 8.0], -2.0, 8.0), vec![0, 32768, 65535]);
        assert_eq!(pack16(&[1.0, 1.0], 1.0, 1.0), vec![0, 0]);
        assert_eq!(raw16(&[1, 256]), vec![1, 0, 0, 1]);
    }

    #[test]
    fn grey16_png_reads_back() {
        let file = png16(&[0, 65535, 256, 1], 2, 2).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(file));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(info.bit_depth, png::BitDepth::Sixteen);
        assert_eq!(&buf[..8], &[0, 0, 255, 255, 1, 0, 0, 1]);
    }

    #[test]
    fn ground_mesh_matches_the_grid() {
        let hm = Heightmap::flat(3, 2, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let mesh = ground_mesh(&hm, &paint);
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.indices.len(), 2 * 2 * 3);
    }
}
