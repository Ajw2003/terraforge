//! A material worked out on the CPU into flat pictures, for places that
//! cannot run its shader, such as a Unity terrain layer.

use crate::eval::{Geometry, evaluate_at};
use crate::image::{ImageStore, linear_to_srgb};
use crate::material::Material;
use crate::nodes::Op;

/// One repeat of a material as pictures, row by row from the top, RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct BakedTile {
    pub size: usize,
    /// Base colour, sRGB.
    pub base_colour: Vec<u8>,
    /// Normal map, tangent space, not sRGB: red is along the picture's
    /// width, green toward its top (the convention Unity uses).
    pub normal: Vec<u8>,
    /// Unity's mask map, not sRGB: red metallic, green ambient occlusion
    /// (always 1), blue height (always 0.5), alpha smoothness.
    pub mask: Vec<u8>,
    /// The material reads the place, direction or time, so the pictures show
    /// only one moment of one spot.
    pub reads_place_or_time: bool,
    /// The material glows or can be seen through, which the pictures leave out.
    pub drops_glow_or_opacity: bool,
}

fn byte(v: f32) -> u8 {
    let v = if v.is_finite() { v } else { 0.0 };
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Work out one repeat of `material` (texture positions 0 to 1) at
/// `size` x `size` pixels. `metres` is how wide one repeat is on the ground,
/// used for nodes that read the world position; the ground is flat and faces
/// up, and the camera looks straight down.
pub fn bake_tile(
    material: &Material,
    size: usize,
    metres: f32,
    images: &mut ImageStore,
) -> BakedTile {
    let geo: Vec<Geometry> = (0..size * size)
        .map(|i| {
            let u = ((i % size) as f32 + 0.5) / size as f32;
            let v = ((i / size) as f32 + 0.5) / size as f32;
            Geometry {
                uv: [u, v],
                // The 3D view's ground uses texture position = -world.xz / metres.
                world_pos: [-u * metres, 0.0, -v * metres],
                world_normal: [0.0, 1.0, 0.0],
                view_dir: [0.0, 1.0, 0.0],
                vertex_colour: [1.0; 3],
                time: 0.0,
                // Painted nodes in a baked tile see a plain white sun overhead.
                light_dir: [0.0, 1.0, 0.0],
                light_colour: [1.0; 3],
            }
        })
        .collect();
    let (_, surface) = evaluate_at(material, &geo, size, images);
    let at = |pin: usize, p: usize, fallback: [f32; 3]| {
        surface
            .get(pin)
            .and_then(|s| s.get(p))
            .copied()
            .unwrap_or(fallback)
    };
    let n = size * size;
    let (mut base_colour, mut normal, mut mask) = (
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
    );
    let mut glow_or_see_through = false;
    for p in 0..n {
        let c = at(0, p, [0.8; 3]);
        base_colour.extend(c.map(|v| byte(linear_to_srgb(v.max(0.0)))));
        base_colour.push(255);
        let m = at(1, p, [0.0; 3])[0];
        let r = at(2, p, [0.5; 3])[0];
        let nn = at(3, p, [0.0, 0.0, 1.0]);
        let len = (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt();
        let nn = if len > 1e-6 && len.is_finite() {
            nn.map(|v| v / len)
        } else {
            [0.0, 0.0, 1.0]
        };
        normal.extend(nn.map(|v| byte(v * 0.5 + 0.5)));
        normal.push(255);
        mask.extend([byte(m), 255, 128, byte(1.0 - r)]);
        let glow = at(4, p, [0.0; 3]);
        let opacity = at(5, p, [1.0; 3])[0];
        if glow.iter().any(|&g| g > 0.001) || opacity < 0.999 {
            glow_or_see_through = true;
        }
    }
    let reads_place_or_time = material.graph.nodes().iter().any(|node| {
        matches!(
            node.kind.op,
            Op::WorldPosition | Op::WorldNormal | Op::ViewDirection | Op::Fresnel | Op::Slide
        )
    });
    BakedTile {
        size,
        base_colour,
        normal,
        mask,
        reads_place_or_time,
        drops_glow_or_opacity: glow_or_see_through,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::MatNode;

    #[test]
    fn starter_material_bakes_flat_pictures() {
        let m = Material::new("Dirt");
        let tile = bake_tile(&m, 4, 2.0, &mut ImageStore::default());
        assert_eq!(tile.base_colour.len(), 4 * 4 * 4);
        let colour = byte(linear_to_srgb(0.6));
        assert_eq!(
            &tile.base_colour[..4],
            &[
                colour,
                byte(linear_to_srgb(0.45)),
                byte(linear_to_srgb(0.3)),
                255
            ]
        );
        assert_eq!(&tile.normal[..4], &[128, 128, 255, 255]);
        // Metallic 0, AO 1, height half way, smoothness 1 - roughness 0.5.
        assert_eq!(&tile.mask[..4], &[0, 255, 128, 128]);
        assert!(!tile.reads_place_or_time);
        assert!(!tile.drops_glow_or_opacity);
    }

    #[test]
    fn world_position_is_flagged() {
        let mut m = Material::new("Bands");
        m.graph.add(MatNode::new(Op::WorldPosition), [0.0, 200.0]);
        assert!(bake_tile(&m, 2, 2.0, &mut ImageStore::default()).reads_place_or_time);
    }
}
