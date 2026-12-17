use crate::Heightmap;

/// A heightmap packed as 16-bit little-endian values, the ".raw" format
/// Unity's Terrain "Import Raw..." reads (Byte Order: Windows).
#[derive(Clone, Debug, PartialEq)]
pub struct RawExport {
    pub bytes: Vec<u8>,
    pub width: usize,
    pub depth: usize,
    /// Height that maps to 0.
    pub min_height: f32,
    /// Height that maps to 65535. Use `max_height - min_height` as the
    /// terrain height in Unity so the shape matches.
    pub max_height: f32,
}

/// Where file row `row`, column `col` of an exported image or RAW lies on
/// the TerraForge grid: `(x, z)`.
///
/// TerraForge is right-handed and Unity left-handed; the one rule for every
/// export is Unity = (-x, y, z) (shared export notes, section 0.1a). The
/// Unity terrain sits at X = -width, so file row r is TerraForge z = r and,
/// within a row, columns run from TerraForge's highest x down to 0.
pub fn file_to_grid(row: usize, col: usize, width: usize) -> (usize, usize) {
    (width - 1 - col, row)
}

/// Pack the heights into 0..=65535, lowest point at 0 and highest at 65535,
/// in the file layout of [`file_to_grid`].
pub fn to_raw16(hm: &Heightmap) -> RawExport {
    let (lo, hi) = hm.range();
    let span = hi - lo;
    let mut bytes = Vec::with_capacity(hm.width() * hm.depth() * 2);
    for row in 0..hm.depth() {
        for col in 0..hm.width() {
            let (x, z) = file_to_grid(row, col, hm.width());
            let t = if span > 0.0 {
                (hm.get(x, z) - lo) / span
            } else {
                0.0
            };
            let v = (t * 65535.0).round() as u16;
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    RawExport {
        bytes,
        width: hm.width(),
        depth: hm.depth(),
        min_height: lo,
        max_height: hi,
    }
}

/// Heights packed into 0..=65535 the same way as [`to_raw16`], as a
/// 16-bit greyscale PNG, in the same layout (top row = TerraForge z = 0,
/// columns from high x to low). Unity, Unreal, Godot
/// and image editors read these.
pub fn to_png16(hm: &Heightmap) -> Result<Vec<u8>, png::EncodingError> {
    let raw = to_raw16(hm);
    // PNG stores 16-bit samples big-endian.
    let be: Vec<u8> = raw
        .bytes
        .chunks_exact(2)
        .flat_map(|b| [b[1], b[0]])
        .collect();
    encode_png(
        &be,
        hm.width(),
        hm.depth(),
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
    )
}

/// Encode 8-bit pixels (`Grayscale` or `Rgba`) as a PNG file.
pub fn encode_png8(
    pixels: &[u8],
    width: usize,
    height: usize,
    rgba: bool,
) -> Result<Vec<u8>, png::EncodingError> {
    let color = if rgba {
        png::ColorType::Rgba
    } else {
        png::ColorType::Grayscale
    };
    encode_png(pixels, width, height, color, png::BitDepth::Eight)
}

fn encode_png(
    data: &[u8],
    width: usize,
    height: usize,
    color: png::ColorType,
    depth: png::BitDepth,
) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width as u32, height as u32);
        enc.set_color(color);
        enc.set_depth(depth);
        let mut writer = enc.write_header()?;
        writer.write_image_data(data)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw16_spans_full_range() {
        let mut hm = Heightmap::flat(2, 2, 1.0);
        hm.set(1, 1, 8.0);
        hm.set(0, 0, -2.0);
        let raw = to_raw16(&hm);
        assert_eq!(raw.bytes.len(), 8);
        assert_eq!((raw.min_height, raw.max_height), (-2.0, 8.0));
        let vals: Vec<u16> = raw
            .bytes
            .chunks(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        // Row z=0 first, x from high to low: (1,0)=0.0, (0,0)=-2.0; then z=1.
        assert_eq!(vals, vec![13107, 0, 65535, 13107]);
    }

    #[test]
    fn png16_round_trips_through_import() {
        let mut hm = Heightmap::flat(4, 3, 1.0);
        hm.set(3, 2, 10.0);
        hm.set(1, 0, 5.0);
        let png = to_png16(&hm).unwrap();
        let back = crate::import_heightmap(
            &png,
            &crate::ImportSettings {
                height_range: 10.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((back.width(), back.depth()), (4, 3));
        assert!((back.get(3, 2) - 10.0).abs() < 1e-3);
        assert!((back.get(1, 0) - 5.0).abs() < 1e-3);
        assert_eq!(back.get(0, 0), 0.0);
    }

    #[test]
    fn file_layout_follows_unity_rule() {
        // Unity = (-x, y, z): row 0 is z = 0, column 0 is the highest x.
        let mut hm = Heightmap::flat(3, 2, 1.0);
        hm.set(2, 0, 10.0); // x high, z = 0
        hm.set(0, 1, 5.0); // x = 0, z = 1
        let raw = to_raw16(&hm);
        let v: Vec<u16> = raw
            .bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(v, vec![65535, 0, 0, 0, 0, 32768]);
        assert_eq!(file_to_grid(0, 0, 3), (2, 0));
        assert_eq!(file_to_grid(1, 2, 3), (0, 1));
    }

    #[test]
    fn flat_terrain_exports_zeros() {
        let raw = to_raw16(&Heightmap::flat(3, 3, 1.0));
        assert!(raw.bytes.iter().all(|&b| b == 0));
    }
}
