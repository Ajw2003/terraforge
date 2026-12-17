//! Baked maps as PNG files, laid out for Unity's Universal Render Pipeline
//! (URP) Lit material. See docs/TEXTURES.md and export-notes.md.
//!
//! Every file is square, tiles seamlessly and has its first row at the top,
//! as PNGs do. Normal maps have green pointing up the picture (the OpenGL
//! way), which is what Unity expects, so no channel needs flipping.

use crate::eval::TextureMaps;
use crate::map::{Map, linear_to_srgb};
use crate::texture::{TextureDoc, file_stem};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Which map a file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Channel {
    BaseColor,
    Normal,
    /// Unity URP's packed map: metallic in red (and green, blue), smoothness
    /// (1 - roughness) in alpha.
    MetallicSmoothness,
    Roughness,
    Height,
    Occlusion,
    Emission,
}

impl Channel {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::BaseColor => "BaseColor",
            Self::Normal => "Normal",
            Self::MetallicSmoothness => "MetallicSmoothness",
            Self::Roughness => "Roughness",
            Self::Height => "Height",
            Self::Occlusion => "Occlusion",
            Self::Emission => "Emission",
        }
    }

    /// True for colour pictures (sRGB). The rest hold numbers (linear).
    pub fn srgb(self) -> bool {
        matches!(self, Self::BaseColor | Self::Emission)
    }
}

/// One file that was written.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WrittenMap {
    pub channel: Channel,
    /// Full path.
    #[serde(skip)]
    pub path: PathBuf,
    /// File name only.
    pub file: String,
    pub srgb: bool,
    pub normal_map: bool,
}

fn to8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn save_rgb(map: &Map, srgb: bool, path: &Path) -> Result<(), String> {
    let s = map.size as u32;
    let mut bytes = Vec::with_capacity(map.size * map.size * 3);
    for y in 0..map.size as i64 {
        for x in 0..map.size as i64 {
            let c = map.colour_at(x, y);
            let c = if srgb { c.map(linear_to_srgb) } else { c };
            bytes.extend_from_slice(&[to8(c[0]), to8(c[1]), to8(c[2])]);
        }
    }
    image::save_buffer(path, &bytes, s, s, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Could not save {}: {e}", path.display()))
}

fn save_grey8(map: &Map, path: &Path) -> Result<(), String> {
    let s = map.size as u32;
    let bytes: Vec<u8> = (0..map.size as i64)
        .flat_map(|y| (0..map.size as i64).map(move |x| (x, y)))
        .map(|(x, y)| to8(map.grey_at(x, y)))
        .collect();
    image::save_buffer(path, &bytes, s, s, image::ExtendedColorType::L8)
        .map_err(|e| format!("Could not save {}: {e}", path.display()))
}

/// Height is kept at 16 bits, so gentle slopes do not show steps.
fn save_grey16(map: &Map, path: &Path) -> Result<(), String> {
    let s = map.size as u32;
    let values: Vec<u16> = (0..map.size as i64)
        .flat_map(|y| (0..map.size as i64).map(move |x| (x, y)))
        .map(|(x, y)| (map.grey_at(x, y).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16)
        .collect();
    let img: image::ImageBuffer<image::Luma<u16>, Vec<u16>> =
        image::ImageBuffer::from_raw(s, s, values).expect("sizes match");
    img.save(path)
        .map_err(|e| format!("Could not save {}: {e}", path.display()))
}

fn save_metallic_smoothness(metallic: &Map, roughness: &Map, path: &Path) -> Result<(), String> {
    let s = metallic.size as u32;
    let mut bytes = Vec::with_capacity(metallic.size * metallic.size * 4);
    for y in 0..metallic.size as i64 {
        for x in 0..metallic.size as i64 {
            let m = to8(metallic.grey_at(x, y));
            let smooth = to8(1.0 - roughness.grey_at(x, y));
            bytes.extend_from_slice(&[m, m, m, smooth]);
        }
    }
    image::save_buffer(path, &bytes, s, s, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("Could not save {}: {e}", path.display()))
}

/// Write every map as `<stem>_<Channel>.png` into `folder` (made if
/// missing). Emission is only written when something glows.
pub fn write_maps(
    maps: &TextureMaps,
    folder: &Path,
    stem: &str,
) -> Result<Vec<WrittenMap>, String> {
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("Could not make {}: {e}", folder.display()))?;
    let mut written = Vec::new();
    let mut channels = vec![
        Channel::BaseColor,
        Channel::Normal,
        Channel::MetallicSmoothness,
        Channel::Roughness,
        Channel::Height,
        Channel::Occlusion,
    ];
    if maps.has_glow() {
        channels.push(Channel::Emission);
    }
    for channel in channels {
        let file = format!("{stem}_{}.png", channel.suffix());
        let path = folder.join(&file);
        match channel {
            Channel::BaseColor => save_rgb(&maps.base_colour, true, &path)?,
            Channel::Normal => save_rgb(&maps.normal, false, &path)?,
            Channel::MetallicSmoothness => {
                save_metallic_smoothness(&maps.metallic, &maps.roughness, &path)?
            }
            Channel::Roughness => save_grey8(&maps.roughness, &path)?,
            Channel::Height => save_grey16(&maps.height, &path)?,
            Channel::Occlusion => save_grey8(&maps.occlusion, &path)?,
            Channel::Emission => save_rgb(&maps.emissive, true, &path)?,
        }
        written.push(WrittenMap {
            channel,
            path,
            file,
            srgb: channel.srgb(),
            normal_map: channel == Channel::Normal,
        });
    }
    Ok(written)
}

/// `<stem>.tftexture.json`: the maps and their import settings, for a Unity
/// tool that sets them up (none is built yet; see export-notes.md).
#[derive(Clone, Debug, Serialize)]
pub struct Manifest {
    pub format: u32,
    pub name: String,
    pub size: usize,
    /// "Universal Render Pipeline/Lit".
    pub unity_shader: String,
    pub maps: Vec<WrittenMap>,
}

pub struct ExportReport {
    pub folder: PathBuf,
    pub files: Vec<WrittenMap>,
}

/// Bake `doc`'s maps (already worked out at its resolution) for Unity into
/// `root/<stem>/`: the PNGs, `<stem>.tftexture.json` and a README.
pub fn export_unity(
    doc: &TextureDoc,
    maps: &TextureMaps,
    root: &Path,
) -> Result<ExportReport, String> {
    let stem = file_stem(&doc.name);
    let folder = root.join(&stem);
    let files = write_maps(maps, &folder, &stem)?;
    let manifest = Manifest {
        format: 1,
        name: doc.name.clone(),
        size: maps.size,
        unity_shader: "Universal Render Pipeline/Lit".into(),
        maps: files.clone(),
    };
    let json = serde_json::to_string_pretty(&manifest).expect("manifest turns into JSON");
    let write = |name: &str, text: &str| {
        std::fs::write(folder.join(name), text).map_err(|e| format!("Could not save {name}: {e}"))
    };
    write(&format!("{stem}.tftexture.json"), &json)?;
    write("README.txt", &readme(&doc.name, &stem, maps.size, &files))?;
    Ok(ExportReport { folder, files })
}

fn readme(name: &str, stem: &str, size: usize, files: &[WrittenMap]) -> String {
    let list: String = files
        .iter()
        .map(|f| {
            let how = match f.channel {
                Channel::BaseColor => "Base Map. sRGB (Color Texture) on.",
                Channel::Normal => "Normal Map. Texture Type: Normal map.",
                Channel::MetallicSmoothness => {
                    "Metallic Map. sRGB off. Smoothness Source: Metallic Alpha."
                }
                Channel::Roughness => {
                    "Not used by URP Lit (it uses smoothness). For other engines. sRGB off."
                }
                Channel::Height => "Height Map (parallax) if wanted. 16-bit. sRGB off.",
                Channel::Occlusion => "Occlusion Map. sRGB off.",
                Channel::Emission => {
                    "Emission Map, with Emission ticked and colour white. sRGB on."
                }
            };
            format!("  {:<36} {how}\n", f.file)
        })
        .collect();
    format!(
        "TerraForge texture: {name}\n\
         Size: {size} x {size} pixels. Every map tiles seamlessly.\n\n\
         Files:\n{list}\n\
         Setting it up in Unity:\n\
         \x20 1. Copy this folder into Assets.\n\
         \x20 2. Select each PNG and set the import settings listed above, then Apply.\n\
         \x20 3. Create > Material, Shader: Universal Render Pipeline/Lit, Workflow: Metallic.\n\
         \x20 4. Drag the maps into the slots listed above. Leave Metallic and Smoothness sliders at 1\n\
         \x20    (with a Metallic Map they scale the map).\n\
         \x20 5. Tiling: the maps repeat, so raise the material's Tiling to repeat them across big objects.\n\n\
         Normal maps: green points up the picture (OpenGL style), which is what Unity expects.\n\
         Colour space: Linear (Edit > Project Settings > Player > Other Settings).\n\
         {stem}.tftexture.json lists the same files and settings for tools that set this up for you.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{Preset, build};
    use crate::{NoSources, bake};

    #[test]
    fn writes_pngs_that_read_back() {
        let dir = std::env::temp_dir().join(format!("tf_texture_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let doc = build(Preset::Bricks, "Red bricks");
        let maps = bake(&doc.graph, 32, &NoSources);
        let report = export_unity(&doc, &maps, &dir).unwrap();
        assert_eq!(report.folder, dir.join("Red_bricks"));
        let names: Vec<&str> = report.files.iter().map(|f| f.file.as_str()).collect();
        assert!(names.contains(&"Red_bricks_BaseColor.png"));
        assert!(names.contains(&"Red_bricks_Normal.png"));
        assert!(
            !names.iter().any(|n| n.contains("Emission")),
            "nothing glows"
        );
        for f in &report.files {
            let img = image::open(&f.path).unwrap();
            assert_eq!((img.width(), img.height()), (32, 32));
        }
        let ms = image::open(report.folder.join("Red_bricks_MetallicSmoothness.png"))
            .unwrap()
            .to_rgba8();
        // Bricks are rough, so smoothness (alpha) is low; not metal.
        let p = ms.get_pixel(5, 5);
        assert!(p[3] < 80 && p[0] == 0, "{p:?}");
        let h = image::open(report.folder.join("Red_bricks_Height.png")).unwrap();
        assert!(matches!(h, image::DynamicImage::ImageLuma16(_)));
        let json =
            std::fs::read_to_string(report.folder.join("Red_bricks.tftexture.json")).unwrap();
        assert!(json.contains("\"normal_map\": true"));
        assert!(report.folder.join("README.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
