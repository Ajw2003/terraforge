//! Saving a painting next to the scene: the layer stack as RON and every
//! painted plane as a PNG (coverage in the alpha).

use std::path::Path;
use std::sync::Arc;

use image::{ImageBuffer, ImageFormat, LumaA, Rgba};

use crate::channel::Channel;
use crate::layer::LayerKind;
use crate::plane::Plane;
use crate::project::{Part, Project};

const STACK: &str = "layers.ron";

fn plane_file(layer: u64, part: Part) -> String {
    match part {
        Part::Channel(c) => format!("layer-{layer}-{}.png", channel_word(c)),
        Part::Mask => format!("layer-{layer}-mask.png"),
    }
}

fn channel_word(c: Channel) -> &'static str {
    match c {
        Channel::BaseColour => "base",
        Channel::Roughness => "roughness",
        Channel::Metallic => "metallic",
        Channel::Height => "height",
        Channel::Normal => "normal",
        Channel::Emissive => "emissive",
    }
}

/// Every file of the painting, by name.
pub fn to_files(project: &Project) -> Result<Vec<(String, Vec<u8>)>, String> {
    let ron = ron::ser::to_string_pretty(project, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    let mut out = vec![(STACK.to_string(), ron.into_bytes())];
    for layer in &project.layers {
        let mut planes: Vec<(Part, &Arc<Plane>)> = Vec::new();
        if let LayerKind::Paint { planes: p } = &layer.kind {
            planes.extend(p.iter().map(|(c, p)| (Part::Channel(*c), p)));
        }
        if let Some(p) = layer.mask.as_ref().and_then(|m| m.painted.as_ref()) {
            planes.push((Part::Mask, p));
        }
        for (part, plane) in planes {
            out.push((plane_file(layer.id, part), plane_png(plane)?));
        }
    }
    Ok(out)
}

/// Read a painting back. `read` gives a file's bytes by name.
pub fn from_files(read: impl Fn(&str) -> Option<Vec<u8>>) -> Result<Project, String> {
    let stack = read(STACK).ok_or("The painting's layer list is missing.")?;
    let text = String::from_utf8(stack).map_err(|e| e.to_string())?;
    let mut project: Project = ron::from_str(&text).map_err(|e| e.to_string())?;
    let size = project.resolution;
    let ids: Vec<u64> = project.layers.iter().map(|l| l.id).collect();
    for id in ids {
        let mut parts: Vec<Part> = Channel::ALL.into_iter().map(Part::Channel).collect();
        parts.push(Part::Mask);
        for part in parts {
            let Some(bytes) = read(&plane_file(id, part)) else {
                continue;
            };
            let plane = png_plane(&bytes, part.comps(), size)?;
            project.replace_plane(id, part, Some(Arc::new(plane)));
        }
    }
    Ok(project)
}

pub fn save_dir(project: &Project, dir: &Path) -> Result<(), String> {
    let files = to_files(project)?;
    // Clear old plane files so a deleted layer doesn't come back.
    if dir.exists() {
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("layer-") && name.ends_with(".png") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn load_dir(dir: &Path) -> Result<Project, String> {
    from_files(|name| std::fs::read(dir.join(name)).ok())
}

fn plane_png(p: &Plane) -> Result<Vec<u8>, String> {
    let s = p.size as u32;
    let mut out = std::io::Cursor::new(Vec::new());
    let r = if p.comps == 2 {
        ImageBuffer::<LumaA<u8>, _>::from_raw(s, s, p.data.clone())
            .ok_or("bad plane")?
            .write_to(&mut out, ImageFormat::Png)
    } else {
        ImageBuffer::<Rgba<u8>, _>::from_raw(s, s, p.data.clone())
            .ok_or("bad plane")?
            .write_to(&mut out, ImageFormat::Png)
    };
    r.map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

fn png_plane(bytes: &[u8], comps: usize, size: usize) -> Result<Plane, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let (w, data) = if comps == 2 {
        let g = img.to_luma_alpha8();
        (g.width() as usize, g.into_raw())
    } else {
        let g = img.to_rgba8();
        (g.width() as usize, g.into_raw())
    };
    let plane = Plane {
        size: w,
        comps,
        data,
    };
    Ok(if w == size {
        plane
    } else {
        plane.resized(size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::{Mask, MaskBase};

    #[test]
    fn a_painting_survives_saving() {
        let mut p = Project::new(16);
        let paint = p.layers[1].id;
        let mut plane = Plane::new(16, 4);
        plane.texel_mut(5).copy_from_slice(&[10, 20, 30, 255]);
        p.replace_plane(
            paint,
            Part::Channel(Channel::BaseColour),
            Some(Arc::new(plane)),
        );
        p.layer_mut(paint).unwrap().mask = Some(Mask::new(MaskBase::Black));
        let mut m = Plane::new(16, 2);
        m.texel_mut(3).copy_from_slice(&[255, 128]);
        p.replace_plane(paint, Part::Mask, Some(Arc::new(m)));
        let files = to_files(&p).unwrap();
        assert_eq!(files.len(), 3);
        let back =
            from_files(|n| files.iter().find(|(f, _)| f == n).map(|(_, b)| b.clone())).unwrap();
        assert_eq!(back, p);
    }
}
