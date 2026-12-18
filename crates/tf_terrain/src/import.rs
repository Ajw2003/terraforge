//! Reading heightmaps made in other tools: 16-bit RAW (Unity, World
//! Machine, Gaea) and greyscale PNG (8 or 16 bit).

use crate::Heightmap;
use std::fmt;

/// Byte order of a 16-bit RAW file. Unity calls these "Windows" and "Mac".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ByteOrder {
    /// Little-endian. Unity's "Windows" setting, and what TerraForge writes.
    #[default]
    Windows,
    /// Big-endian. Unity's "Mac" setting.
    Mac,
}

/// How to turn an image's grey values into ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImportSettings {
    /// Height of the brightest possible value, in metres. Black is 0.
    /// In Unity this is the "Terrain Height" setting.
    pub height_range: f32,
    /// Distance between grid points, in metres.
    pub spacing: f32,
    /// Only used for RAW files.
    pub byte_order: ByteOrder,
}

impl Default for ImportSettings {
    fn default() -> Self {
        Self {
            height_range: 100.0,
            spacing: 1.0,
            byte_order: ByteOrder::Windows,
        }
    }
}

/// Why a heightmap file could not be read, in plain words.
#[derive(Debug, PartialEq)]
pub enum ImportError {
    /// A RAW file has no size inside it, so its byte count must be a
    /// square grid of 16-bit values.
    RawNotSquare {
        bytes: usize,
    },
    TooSmall,
    UnreadablePng(String),
    NotAHeightmap,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RawNotSquare { bytes } => write!(
                f,
                "This RAW file has {bytes} bytes, which is not a square 16-bit heightmap. \
                 TerraForge reads square 16-bit RAW files, like Unity's \"Export Raw\"."
            ),
            Self::TooSmall => write!(f, "The heightmap is smaller than 2 x 2 points."),
            Self::UnreadablePng(e) => write!(f, "The PNG file could not be read: {e}."),
            Self::NotAHeightmap => write!(
                f,
                "This does not look like a RAW or PNG heightmap. Use a .raw or .png file."
            ),
        }
    }
}

impl std::error::Error for ImportError {}

/// Read a RAW or PNG heightmap from file bytes. PNG files are detected by
/// their signature; anything else is read as 16-bit RAW.
///
/// Files are read in the layout [`crate::file_to_grid`] describes, the same
/// one [`crate::to_raw16`] and [`crate::to_png16`] write and Unity's terrain
/// uses under the Unity = (-x, y, z) rule, so an export imports unchanged.
pub fn import_heightmap(bytes: &[u8], settings: &ImportSettings) -> Result<Heightmap, ImportError> {
    const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.starts_with(&PNG_SIGNATURE) {
        from_png(bytes, settings)
    } else {
        from_raw16(bytes, settings)
    }
}

/// Read a square 16-bit RAW heightmap.
pub fn from_raw16(bytes: &[u8], settings: &ImportSettings) -> Result<Heightmap, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::NotAHeightmap);
    }
    let values = bytes.len() / 2;
    let side = (values as f64).sqrt().round() as usize;
    if !bytes.len().is_multiple_of(2) || side * side != values {
        return Err(ImportError::RawNotSquare { bytes: bytes.len() });
    }
    let samples: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|b| match settings.byte_order {
            ByteOrder::Windows => u16::from_le_bytes([b[0], b[1]]),
            ByteOrder::Mac => u16::from_be_bytes([b[0], b[1]]),
        })
        .collect();
    build(side, side, &samples, 65535.0, settings)
}

fn from_png(bytes: &[u8], settings: &ImportSettings) -> Result<Heightmap, ImportError> {
    let bad = |e: png::DecodingError| ImportError::UnreadablePng(e.to_string());
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Turn palettes and 1/2/4-bit images into plain 8-bit; keep 16-bit as is.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ImportError::UnreadablePng("the image is too large".into()))?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(bad)?;
    let (w, h) = (info.width as usize, info.height as usize);
    let channels = info.color_type.samples();
    let sixteen = info.bit_depth == png::BitDepth::Sixteen;
    let bytes_per_sample = if sixteen { 2 } else { 1 };
    let stride = channels * bytes_per_sample;
    // Use the first channel: grey, or red in a colour image.
    let samples: Vec<u16> = buf[..w * h * stride]
        .chunks_exact(stride)
        .map(|px| {
            if sixteen {
                u16::from_be_bytes([px[0], px[1]])
            } else {
                px[0] as u16
            }
        })
        .collect();
    let max = if sixteen { 65535.0 } else { 255.0 };
    build(w, h, &samples, max, settings)
}

fn build(
    width: usize,
    depth: usize,
    samples: &[u16],
    max: f32,
    s: &ImportSettings,
) -> Result<Heightmap, ImportError> {
    if width < 2 || depth < 2 {
        return Err(ImportError::TooSmall);
    }
    let mut heights = vec![0.0; width * depth];
    for row in 0..depth {
        for col in 0..width {
            let (x, z) = crate::file_to_grid(row, col, width);
            heights[z * width + x] = samples[row * width + col] as f32 / max * s.height_range;
        }
    }
    Heightmap::from_heights(width, depth, s.spacing.max(0.01), heights).ok_or(ImportError::TooSmall)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_raw16;

    #[test]
    fn raw_round_trip() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        hm.set(4, 4, 50.0);
        hm.set(2, 1, 25.0);
        let raw = to_raw16(&hm);
        let back = from_raw16(
            &raw.bytes,
            &ImportSettings {
                height_range: 50.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert!((back.get(4, 4) - 50.0).abs() < 1e-3);
        assert!((back.get(2, 1) - 25.0).abs() < 1e-2);
        assert_eq!(back.get(0, 0), 0.0);
    }

    #[test]
    fn big_square_raw_files_import() {
        for side in [2049, 4097] {
            let hm = from_raw16(&vec![0; side * side * 2], &ImportSettings::default()).unwrap();
            assert_eq!((hm.width(), hm.depth()), (side, side));
        }
    }

    #[test]
    fn mac_byte_order() {
        // 2 x 2, big-endian: 0xFFFF in the first value (z 0, highest x).
        let bytes = [0xFF, 0xFF, 0, 0, 0, 0, 0, 0];
        let s = ImportSettings {
            height_range: 10.0,
            byte_order: ByteOrder::Mac,
            ..Default::default()
        };
        let hm = from_raw16(&bytes, &s).unwrap();
        assert_eq!(hm.get(1, 0), 10.0);
        assert_eq!(hm.get(0, 0), 0.0);
    }

    #[test]
    fn odd_raw_sizes_are_explained() {
        let err = from_raw16(&[0; 10], &ImportSettings::default()).unwrap_err();
        assert_eq!(err, ImportError::RawNotSquare { bytes: 10 });
        assert!(err.to_string().contains("square"));
        assert!(import_heightmap(&[], &ImportSettings::default()).is_err());
    }

    #[test]
    fn eight_bit_png_reads() {
        let png = crate::encode_png8(&[255, 0, 0, 128], 2, 2, false).unwrap();
        let hm = import_heightmap(
            &png,
            &ImportSettings {
                height_range: 255.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(hm.get(1, 0), 255.0);
        assert_eq!(hm.get(0, 1), 128.0);
    }

    #[test]
    fn broken_png_is_explained() {
        let mut png = crate::encode_png8(&[1, 2, 3, 4], 2, 2, false).unwrap();
        png.truncate(20);
        assert!(matches!(
            import_heightmap(&png, &ImportSettings::default()),
            Err(ImportError::UnreadablePng(_))
        ));
    }
}
