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

/// Pack the heights into 0..=65535, lowest point at 0 and highest at 65535.
///
/// Unity's first row is the terrain's back edge (+Z), so rows are written
/// from the highest Z down.
pub fn to_raw16(hm: &Heightmap) -> RawExport {
    let (lo, hi) = hm.range();
    let span = hi - lo;
    let mut bytes = Vec::with_capacity(hm.width() * hm.depth() * 2);
    for z in (0..hm.depth()).rev() {
        for x in 0..hm.width() {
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
        // Row z=1 first: (0,1)=0.0 -> 13107, (1,1)=8.0 -> 65535; then z=0.
        assert_eq!(vals, vec![13107, 65535, 0, 13107]);
    }

    #[test]
    fn flat_terrain_exports_zeros() {
        let raw = to_raw16(&Heightmap::flat(3, 3, 1.0));
        assert!(raw.bytes.iter().all(|&b| b == 0));
    }
}
