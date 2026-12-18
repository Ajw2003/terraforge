//! Writing a texture set out as PNG files for Unity's URP Lit shader, and
//! packing it for the model's .glb.

use std::path::{Path, PathBuf};

use image::{ImageBuffer, ImageFormat, Luma, Rgba};

use crate::bake::{EMPTY, MeshBake};
use crate::composite::TextureSet;

/// The PNG files of one texture set, ready to write or embed.
#[derive(Clone, Debug, PartialEq)]
pub struct PngSet {
    pub stem: String,
    /// URP `_BaseMap` (sRGB).
    pub base_color: Vec<u8>,
    /// URP `_MetallicGlossMap`: metallic in red, smoothness in alpha.
    pub metallic_smoothness: Vec<u8>,
    /// URP `_BumpMap`: tangent-space normal, green up.
    pub normal: Vec<u8>,
    /// URP `_OcclusionMap`, grey.
    pub occlusion: Vec<u8>,
    /// URP `_ParallaxMap`, 16-bit grey.
    pub height: Vec<u8>,
    /// URP `_EmissionMap` (sRGB), only when something glows.
    pub emission: Option<Vec<u8>>,
    /// glTF's packed map: occlusion red, roughness green, metallic blue.
    pub orm: Vec<u8>,
}

impl PngSet {
    /// Every file with its name, in a steady order.
    pub fn files(&self) -> Vec<(String, &[u8])> {
        let s = &self.stem;
        let mut out = vec![
            (format!("{s}_BaseColor.png"), self.base_color.as_slice()),
            (
                format!("{s}_MetallicSmoothness.png"),
                self.metallic_smoothness.as_slice(),
            ),
            (format!("{s}_Normal.png"), self.normal.as_slice()),
            (format!("{s}_Occlusion.png"), self.occlusion.as_slice()),
            (format!("{s}_Height.png"), self.height.as_slice()),
            (format!("{s}_ORM.png"), self.orm.as_slice()),
        ];
        if let Some(e) = &self.emission {
            out.push((format!("{s}_Emission.png"), e.as_slice()));
        }
        out
    }

    /// The maps the .glb carries.
    pub fn glb_textures(&self) -> tf_model::export::GlbTextures {
        tf_model::export::GlbTextures {
            base_color: self.base_color.clone(),
            orm: self.orm.clone(),
            normal: self.normal.clone(),
            emissive: self.emission.clone(),
        }
    }
}

/// Encode the set as PNGs. Texels outside the UV islands are filled from
/// their neighbours so mipmaps don't pull a seam colour in.
pub fn png_set(set: &TextureSet, bake: &MeshBake, stem: &str) -> PngSet {
    let size = set.size;
    let n = size * size;
    let covered: Vec<bool> = if bake.size == size {
        bake.coverage.iter().map(|c| *c != EMPTY).collect()
    } else {
        vec![true; n]
    };
    let base = dilated(&set.base, &covered, size);
    let orm = dilated(&set.orm, &covered, size);
    let normal = dilated(&set.normal, &covered, size);
    let emissive = dilated(&set.emissive, &covered, size);
    let mut height_bytes = Vec::with_capacity(n * 4);
    for h in &set.height {
        let v = (h.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        height_bytes.extend_from_slice(&[v, v, v, 255]);
    }
    let height_d = dilated(&height_bytes, &covered, size);
    // Keep 16 bits for height where the layers set it; outside the islands
    // use the dilated 8-bit value.
    let height16: Vec<u16> = (0..n)
        .map(|i| {
            if covered[i] {
                (set.height[i].clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
            } else {
                height_d[i * 4] as u16 * 257
            }
        })
        .collect();
    let mut ms = Vec::with_capacity(n * 4);
    let mut occ = Vec::with_capacity(n * 4);
    for p in orm.chunks_exact(4) {
        let metal = p[2];
        let smooth = 255 - p[1];
        ms.extend_from_slice(&[metal, metal, metal, smooth]);
        occ.extend_from_slice(&[p[0], p[0], p[0], 255]);
    }
    PngSet {
        stem: stem.to_string(),
        base_color: png_rgb(&base, size),
        metallic_smoothness: png_rgba(&ms, size),
        normal: png_rgb(&normal, size),
        occlusion: png_grey(&occ, size),
        height: png_grey16(&height16, size),
        emission: set.has_glow().then(|| png_rgb(&emissive, size)),
        orm: png_rgb(&orm, size),
    }
}

/// Write the set into `dir` (made if missing) with a short note on how to
/// set it up in Unity. Returns the files written.
pub fn write_unity(pngs: &PngSet, dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for (name, bytes) in pngs.files() {
        let path = dir.join(name);
        std::fs::write(&path, bytes)?;
        written.push(path);
    }
    let note = dir.join(format!("{}_Unity.txt", pngs.stem));
    std::fs::write(&note, unity_note(&pngs.stem, pngs.emission.is_some()))?;
    written.push(note);
    Ok(written)
}

/// How to put the maps on a URP Lit material.
pub fn unity_note(stem: &str, glow: bool) -> String {
    let mut s = format!(
        "Texture set \"{stem}\" from TerraForge, for Unity's URP Lit shader.\n\
         \n\
         Import settings:\n\
         - {stem}_BaseColor.png: Default, sRGB on.\n\
         - {stem}_MetallicSmoothness.png: Default, sRGB off.\n\
         - {stem}_Normal.png: Texture Type Normal map.\n\
         - {stem}_Occlusion.png: Default, sRGB off.\n\
         - {stem}_Height.png: Default, sRGB off.\n"
    );
    if glow {
        s += &format!("- {stem}_Emission.png: Default, sRGB on.\n");
    }
    s += &format!(
        "\n\
         Material (Universal Render Pipeline/Lit):\n\
         - Workflow Mode: Metallic. Base Map: {stem}_BaseColor, colour white.\n\
         - Metallic Map: {stem}_MetallicSmoothness. Smoothness Source: Metallic Alpha, Smoothness 1.\n\
         - Normal Map: {stem}_Normal, scale 1.\n\
         - Height Map: {stem}_Height, scale about 0.005 (optional; costs a little).\n\
         - Occlusion Map: {stem}_Occlusion.\n"
    );
    if glow {
        s += &format!("- Emission on, map {stem}_Emission, colour white.\n");
    }
    s += &format!(
        "\n\
         The model's .glb already carries the base colour, normal, occlusion,\n\
         roughness and metallic maps ({stem}_ORM.png packs them the glTF way), so\n\
         a glTF importer such as glTFast sets these up by itself.\n"
    );
    s
}

/// Fill texels outside the islands from their filled neighbours, outward
/// ring by ring, then flood what is still empty with the average colour.
pub fn dilated(rgba: &[u8], covered: &[bool], size: usize) -> Vec<u8> {
    let mut out = rgba.to_vec();
    let mut filled = covered.to_vec();
    let mut front: Vec<usize> = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let i = y * size + x;
            if !filled[i] && neighbours(x, y, size).any(|j| filled[j]) {
                front.push(i);
            }
        }
    }
    let mut rings = 0;
    while !front.is_empty() && rings < 64 {
        rings += 1;
        let mut newly = Vec::new();
        for &i in &front {
            if filled[i] {
                continue;
            }
            let (x, y) = (i % size, i / size);
            let mut sum = [0u32; 4];
            let mut count = 0;
            for j in neighbours(x, y, size) {
                if filled[j] {
                    for k in 0..4 {
                        sum[k] += out[j * 4 + k] as u32;
                    }
                    count += 1;
                }
            }
            if let Some(avg) = sum
                .map(|s| s.checked_div(count))
                .into_iter()
                .collect::<Option<Vec<u32>>>()
            {
                for (k, v) in avg.into_iter().enumerate() {
                    out[i * 4 + k] = v as u8;
                }
                newly.push(i);
            }
        }
        for &i in &newly {
            filled[i] = true;
        }
        let mut next = Vec::new();
        for &i in &newly {
            let (x, y) = (i % size, i / size);
            for j in neighbours(x, y, size) {
                if !filled[j] {
                    next.push(j);
                }
            }
        }
        next.sort_unstable();
        next.dedup();
        front = next;
    }
    if filled.iter().any(|f| !f) {
        let mut sum = [0u64; 4];
        let mut count = 0u64;
        for (i, f) in filled.iter().enumerate() {
            if *f {
                for k in 0..4 {
                    sum[k] += out[i * 4 + k] as u64;
                }
                count += 1;
            }
        }
        if count > 0 {
            let avg: [u8; 4] = std::array::from_fn(|k| (sum[k] / count) as u8);
            for (i, f) in filled.iter().enumerate() {
                if !*f {
                    out[i * 4..i * 4 + 4].copy_from_slice(&avg);
                }
            }
        }
    }
    out
}

fn neighbours(x: usize, y: usize, size: usize) -> impl Iterator<Item = usize> {
    let (x, y, s) = (x as i64, y as i64, size as i64);
    [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .into_iter()
    .filter_map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < s && ny < s).then(|| (ny * s + nx) as usize)
    })
}

fn encode<P: image::PixelWithColorType>(img: ImageBuffer<P, Vec<P::Subpixel>>) -> Vec<u8>
where
    [P::Subpixel]: image::EncodableLayout,
{
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .expect("writing a PNG into memory works");
    out.into_inner()
}

fn png_rgba(rgba: &[u8], size: usize) -> Vec<u8> {
    let img = ImageBuffer::<Rgba<u8>, _>::from_raw(size as u32, size as u32, rgba.to_vec())
        .expect("picture is size x size");
    encode(img)
}

fn png_rgb(rgba: &[u8], size: usize) -> Vec<u8> {
    let rgb: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let img = ImageBuffer::<image::Rgb<u8>, _>::from_raw(size as u32, size as u32, rgb)
        .expect("picture is size x size");
    encode(img)
}

fn png_grey(rgba: &[u8], size: usize) -> Vec<u8> {
    let g: Vec<u8> = rgba.chunks_exact(4).map(|p| p[0]).collect();
    let img = ImageBuffer::<Luma<u8>, _>::from_raw(size as u32, size as u32, g)
        .expect("picture is size x size");
    encode(img)
}

fn png_grey16(v: &[u16], size: usize) -> Vec<u8> {
    let img = ImageBuffer::<Luma<u16>, _>::from_raw(size as u32, size as u32, v.to_vec())
        .expect("picture is size x size");
    encode(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::{BakeSettings, tests::cube};
    use crate::composite::{Fills, composite};
    use crate::project::Project;

    #[test]
    fn a_cube_exports_a_full_unity_set() {
        let bake = MeshBake::new(
            &cube(),
            32,
            BakeSettings {
                occlusion_rays: 4,
                ..Default::default()
            },
        );
        let p = Project::new(32);
        let mut set = TextureSet::new(32);
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let pngs = png_set(&set, &bake, "Crate");
        let names: Vec<String> = pngs.files().into_iter().map(|(n, _)| n).collect();
        assert!(names.contains(&"Crate_BaseColor.png".to_string()));
        assert!(names.contains(&"Crate_MetallicSmoothness.png".to_string()));
        assert!(pngs.emission.is_none());

        let ms = image::load_from_memory(&pngs.metallic_smoothness)
            .unwrap()
            .to_rgba8();
        assert_eq!(ms.width(), 32);
        // Roughness 0.6 is smoothness 0.4.
        let a = ms.get_pixel(16, 16)[3] as f32 / 255.0;
        assert!((a - 0.4).abs() < 0.02, "{a}");
        let h = image::load_from_memory(&pngs.height).unwrap();
        assert!(matches!(h, image::DynamicImage::ImageLuma16(_)));

        let dir = std::env::temp_dir().join(format!("tf_paint_export_{}", std::process::id()));
        let written = write_unity(&pngs, &dir).unwrap();
        assert_eq!(written.len(), pngs.files().len() + 1);
        assert!(
            std::fs::read_to_string(dir.join("Crate_Unity.txt"))
                .unwrap()
                .contains("Metallic Alpha")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dilation_fills_the_gaps() {
        let size = 4;
        let mut rgba = vec![0u8; 16 * 4];
        let mut covered = vec![false; 16];
        rgba[5 * 4..5 * 4 + 4].copy_from_slice(&[200, 100, 50, 255]);
        covered[5] = true;
        let out = dilated(&rgba, &covered, size);
        for i in 0..16 {
            assert_eq!(&out[i * 4..i * 4 + 4], &[200, 100, 50, 255]);
        }
    }
}
