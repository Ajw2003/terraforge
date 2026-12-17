//! A material made ready for the 3D view: its WGSL surface function and
//! its pictures as plain bytes, for `tf_render` to draw on placed objects.
//! Nothing here touches the GPU, so it can be tested without a screen.

use crate::codegen::{self, Lang, WGSL_HELPERS};
use crate::image::{ImageData, ImageStore};
use crate::material::{Material, SurfaceMode};
use crate::nodes::ImageUse;
use crate::preview::mip_chain;
use std::hash::{Hash, Hasher};

/// One picture with all its smaller copies (mipmaps), largest first.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneImage {
    pub width: u32,
    pub height: u32,
    /// Colour pictures are sRGB; data and normal maps are not.
    pub srgb: bool,
    pub mips: Vec<Vec<u8>>,
}

/// Everything the 3D view needs to draw one material.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneMaterial {
    /// Changes whenever the shader code or a picture changes, so the
    /// renderer knows when to rebuild.
    pub key: u64,
    /// `WGSL_HELPERS` followed by `fn material_surface(s: SurfaceIn) -> Surface`.
    /// The images are read as `tf_image_<i>` with the sampler `tf_sampler`.
    /// Painted and ink nodes call `tf_look::STYLISE_WGSL`, which the scene
    /// shader already holds.
    pub code: String,
    pub images: Vec<SceneImage>,
    /// See-through: blended over what is behind.
    pub blend: bool,
    pub two_sided: bool,
    /// Cut out: points with opacity below this are not drawn.
    pub cutout: Option<f32>,
    /// Painted lighting: base colour plus emissive, no sun or sky added.
    pub painted: bool,
}

/// Build the 3D view's copy of a material. A picture that cannot be read
/// is drawn as plain white (or flat, for a normal map), as in the preview.
pub fn scene_material(
    material: &Material,
    images: &mut ImageStore,
) -> Result<SceneMaterial, String> {
    let generated = codegen::generate(material, Lang::Wgsl).map_err(|e| e.message())?;
    let code = format!("{WGSL_HELPERS}\n{}", generated.function);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    code.hash(&mut hasher);
    (material.surface as u8).hash(&mut hasher);
    material.two_sided.hash(&mut hasher);
    material.cutout_level.to_bits().hash(&mut hasher);
    (material.lighting as u8).hash(&mut hasher);
    let pictures = generated
        .images
        .iter()
        .map(|slot| {
            slot.path.hash(&mut hasher);
            let img = images.get(&slot.path).unwrap_or_else(|| {
                std::sync::Arc::new(match slot.usage {
                    ImageUse::NormalMap => ImageData::solid([128, 128, 255, 255]),
                    _ => ImageData::solid([255; 4]),
                })
            });
            let srgb = slot.usage == ImageUse::Colour;
            SceneImage {
                width: img.width.max(1),
                height: img.height.max(1),
                srgb,
                mips: mip_chain(&img, srgb),
            }
        })
        .collect();
    // After loading, so a picture read just now does not change the key next time.
    images.generation.hash(&mut hasher);
    Ok(SceneMaterial {
        key: hasher.finish(),
        code,
        images: pictures,
        blend: material.surface == SurfaceMode::SeeThrough,
        two_sided: material.two_sided,
        cutout: (material.surface == SurfaceMode::CutOut).then_some(material.cutout_level),
        painted: material.lighting == crate::Lighting::Painted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::{MatNode, Op};
    use tf_graph::{InPin, OutPin};

    fn with_picture(usage: ImageUse) -> Material {
        let mut m = Material::new("pictured");
        let out = m.output();
        let img = m.graph.add(
            MatNode::new(Op::Image {
                path: "no such picture.png".into(),
                usage,
                strength: 1.0,
                unity_name: String::new(),
            }),
            [-300.0, 0.0],
        );
        let to = if usage == ImageUse::NormalMap { 3 } else { 0 };
        m.graph
            .connect(OutPin { node: img, pin: 0 }, InPin { node: out, pin: to })
            .expect("link");
        m
    }

    #[test]
    fn missing_pictures_fall_back_and_key_is_steady() {
        let mut store = ImageStore::default();
        let m = with_picture(ImageUse::NormalMap);
        let a = scene_material(&m, &mut store).unwrap();
        let b = scene_material(&m, &mut store).unwrap();
        assert_eq!(a.key, b.key, "nothing changed, so nothing to rebuild");
        assert_eq!(a.images.len(), 1);
        assert!(!a.images[0].srgb);
        assert_eq!(a.images[0].mips[0], vec![128, 128, 255, 255]);
        assert!(a.code.contains("fn material_surface"));
    }

    #[test]
    fn key_follows_settings() {
        let mut store = ImageStore::default();
        let mut m = with_picture(ImageUse::Colour);
        let a = scene_material(&m, &mut store).unwrap();
        assert!(a.images[0].srgb);
        m.two_sided = true;
        let b = scene_material(&m, &mut store).unwrap();
        assert_ne!(a.key, b.key);
        m.surface = SurfaceMode::CutOut;
        let c = scene_material(&m, &mut store).unwrap();
        assert_eq!(c.cutout, Some(m.cutout_level));
        assert!(!c.blend);
    }
}
