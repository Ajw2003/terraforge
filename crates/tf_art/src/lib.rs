//! 2D art from TerraForge scenes: item icons, card art, sprite sheets and
//! store images.
//!
//! This crate does the parts that need no graphics card, so they are easy
//! to test: where the camera goes ([`framing`]), turning a big render into a
//! smooth smaller picture ([`Image::downsample`]), outlines and drop shadows
//! ([`effects`]), packing frames into a sheet ([`sheet`]), PNG files
//! ([`write_png`]) and the list Unity reads to set its import settings
//! ([`manifest`]). The editor draws the frames with `tf_render` and hands
//! the pixels here.

pub mod effects;
pub mod framing;
mod image;
pub mod manifest;
pub mod sheet;

pub use effects::{Outline, Shadow};
pub use framing::{Angle, Lens, View};
pub use image::{Image, linear_to_srgb, srgb_to_linear};

use std::path::Path;

/// Write straight-alpha sRGB pixels (`width` x `height` x 4 bytes, rows
/// from the top) as a PNG marked as sRGB.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("Could not save {}: {e}", path.display());
    if rgba.len() != (width as usize) * (height as usize) * 4 {
        return Err(fail(&"the picture has the wrong number of pixels"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    }
    let file = std::fs::File::create(path).map_err(|e| fail(&e))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = enc.write_header().map_err(|e| fail(&e))?;
    writer.write_image_data(rgba).map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))
}

/// A name that is safe in a file name on every system: lower case letters,
/// digits and single underscores. "Pine tree (big)" becomes "pine_tree_big".
pub fn file_name_part(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "picture".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain() {
        assert_eq!(file_name_part("Pine tree (big)"), "pine_tree_big");
        assert_eq!(file_name_part("  Walk -- cycle "), "walk_cycle");
        assert_eq!(file_name_part("Épée"), "p_e");
        assert_eq!(file_name_part("***"), "picture");
    }

    #[test]
    fn png_round_trip() {
        let dir = std::env::temp_dir().join(format!("tf_art_png_{}", std::process::id()));
        let path = dir.join("two.png");
        let pixels = [255, 0, 0, 255, 0, 0, 255, 128];
        write_png(&path, 2, 1, &pixels).unwrap();
        let decoder =
            png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(&buf[..8], &pixels);
        assert!(write_png(&path, 3, 1, &pixels).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
