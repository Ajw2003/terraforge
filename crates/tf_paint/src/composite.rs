//! Mixing the layers into the finished maps (a texture set).

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;

use crate::bake::{EMPTY, MeshBake, par_rows};
use crate::channel::{Channel, linear_to_srgb, srgb_lut};
use crate::fill::{FillMaps, FillSource};
use crate::layer::{BlendMode, Layer, LayerKind, MaskBase};
use crate::plane::Dirty;
use crate::project::Project;

/// Pictures behind fill layers, made by the editor from textures and
/// materials. A fill whose source is missing here uses its plain values.
pub type Fills = HashMap<FillSource, Arc<FillMaps>>;

/// The finished maps for one model, ready to show and export. Colours are
/// sRGB bytes; everything else is linear.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureSet {
    pub size: usize,
    /// RGBA, sRGB, alpha 255.
    pub base: Vec<u8>,
    /// RGBA: R occlusion, G roughness, B metallic (glTF's packing), A 255.
    pub orm: Vec<u8>,
    /// RGBA: tangent-space normal, green up (OpenGL / Unity), A 255.
    pub normal: Vec<u8>,
    /// RGBA, sRGB, alpha 255.
    pub emissive: Vec<u8>,
    /// 0 (low) to 1 (high), 0.5 is flat.
    pub height: Vec<f32>,
    /// Normals the layers gave, before height bumps are added (x, y).
    layer_normal: Vec<[f32; 2]>,
}

impl TextureSet {
    pub fn new(size: usize) -> Self {
        let n = size * size;
        Self {
            size,
            base: vec![128; n * 4],
            orm: vec![255; n * 4],
            normal: [128, 128, 255, 255].repeat(n),
            emissive: [0, 0, 0, 255].repeat(n),
            height: vec![0.5; n],
            layer_normal: vec![[0.0; 2]; n],
        }
    }

    /// Does anything glow?
    pub fn has_glow(&self) -> bool {
        self.emissive
            .chunks_exact(4)
            .any(|p| p[0] > 1 || p[1] > 1 || p[2] > 1)
    }

    /// Linear value of a channel at texel `i`.
    pub fn value(&self, c: Channel, i: usize) -> [f32; 3] {
        let lut = srgb_lut();
        let rgb = |v: &[u8]| {
            [
                lut[v[i * 4] as usize],
                lut[v[i * 4 + 1] as usize],
                lut[v[i * 4 + 2] as usize],
            ]
        };
        match c {
            Channel::BaseColour => rgb(&self.base),
            Channel::Emissive => rgb(&self.emissive),
            Channel::Roughness => [self.orm[i * 4 + 1] as f32 / 255.0; 3],
            Channel::Metallic => [self.orm[i * 4 + 2] as f32 / 255.0; 3],
            Channel::Height => [self.height[i]; 3],
            Channel::Normal => {
                let n = &self.normal[i * 4..i * 4 + 3];
                [
                    n[0] as f32 / 255.0,
                    n[1] as f32 / 255.0,
                    n[2] as f32 / 255.0,
                ]
            }
        }
    }
}

/// Mix every layer of `project` into `set`, inside `region` (or
/// everywhere). Returns the texels that changed (the region grown by one
/// for the normal map).
pub fn composite(
    project: &Project,
    bake: &MeshBake,
    fills: &Fills,
    region: Option<Dirty>,
    set: &mut TextureSet,
) -> Dirty {
    let size = bake.size;
    if set.size != size {
        *set = TextureSet::new(size);
    }
    let region = region.unwrap_or(Dirty::all(size)).grown(1, size);
    let ctx = Ctx {
        project,
        bake,
        fills,
        size,
    };
    // Pass one: every channel but the final normal, row by row.
    let (x0, x1) = (region.x0, region.x1);
    let rows = region.y0..region.y1;
    {
        let mut out: Vec<Texel> = vec![Texel::default(); (rows.end - rows.start) * size];
        par_rows(&mut out, size, |r0, chunk| {
            for (k, t) in chunk.iter_mut().enumerate() {
                let x = k % size;
                if x < x0 || x >= x1 {
                    continue;
                }
                let y = rows.start + r0 + k / size;
                *t = ctx.texel(y * size + x);
            }
        });
        for (k, t) in out.iter().enumerate() {
            let x = k % size;
            if x < x0 || x >= x1 {
                continue;
            }
            let i = rows.start * size + k;
            set.base[i * 4..i * 4 + 4].copy_from_slice(&[
                srgb_byte(t.base[0]),
                srgb_byte(t.base[1]),
                srgb_byte(t.base[2]),
                255,
            ]);
            set.orm[i * 4..i * 4 + 4].copy_from_slice(&[
                byte(bake.occlusion[i]),
                byte(t.roughness),
                byte(t.metallic),
                255,
            ]);
            set.emissive[i * 4..i * 4 + 4].copy_from_slice(&[
                srgb_byte(t.emissive[0]),
                srgb_byte(t.emissive[1]),
                srgb_byte(t.emissive[2]),
                255,
            ]);
            set.height[i] = t.height;
            set.layer_normal[i] = [t.normal.x, t.normal.y];
        }
    }
    // Pass two: height bumps on top of the layers' normals.
    // The full height range is 2 cm at bump depth 1.
    let depth = project.bump_depth.max(0.0) * 0.02;
    let step = bake.texel_metres.max(1e-6);
    let h = |x: usize, y: usize, cx: usize, cy: usize| {
        let i = y * size + x;
        if bake.coverage[i] == EMPTY {
            set.height[cy * size + cx]
        } else {
            set.height[i]
        }
    };
    let mut normals = vec![0u8; (rows.end - rows.start) * size * 4];
    for y in rows.clone() {
        for x in x0..x1 {
            let i = y * size + x;
            let l = h(x.saturating_sub(1), y, x, y);
            let r = h((x + 1).min(size - 1), y, x, y);
            let up = h(x, y.saturating_sub(1), x, y);
            let down = h(x, (y + 1).min(size - 1), x, y);
            let dx = (r - l) * 0.5 * depth / step;
            // Rows go down the picture, so "up" in UV is the row above.
            let dy = (up - down) * 0.5 * depth / step;
            let bump = Vec3::new(-dx, -dy, 1.0).normalize();
            let ln = set.layer_normal[i];
            let layer = Vec3::new(
                ln[0],
                ln[1],
                (1.0 - ln[0] * ln[0] - ln[1] * ln[1]).max(0.0).sqrt(),
            );
            // Whiteout blend of two detail normals.
            let n = Vec3::new(layer.x + bump.x, layer.y + bump.y, layer.z * bump.z)
                .normalize_or(Vec3::Z);
            let k = ((y - rows.start) * size + x) * 4;
            normals[k] = byte(n.x * 0.5 + 0.5);
            normals[k + 1] = byte(n.y * 0.5 + 0.5);
            normals[k + 2] = byte(n.z * 0.5 + 0.5);
            normals[k + 3] = 255;
        }
    }
    for y in rows.clone() {
        let a = (y * size + x0) * 4;
        let b = (y * size + x1) * 4;
        let k = (y - rows.start) * size * 4;
        set.normal[a..b].copy_from_slice(&normals[k + x0 * 4..k + x1 * 4]);
    }
    region
}

#[derive(Clone, Copy, Debug)]
struct Texel {
    base: [f32; 3],
    roughness: f32,
    metallic: f32,
    height: f32,
    emissive: [f32; 3],
    /// Tangent-space direction (z towards the viewer).
    normal: Vec3,
}

impl Default for Texel {
    fn default() -> Self {
        Self {
            base: Channel::BaseColour.default_value(),
            roughness: Channel::Roughness.default_value()[0],
            metallic: 0.0,
            height: 0.5,
            emissive: [0.0; 3],
            normal: Vec3::Z,
        }
    }
}

struct Ctx<'a> {
    project: &'a Project,
    bake: &'a MeshBake,
    fills: &'a Fills,
    size: usize,
}

impl Ctx<'_> {
    fn texel(&self, i: usize) -> Texel {
        let mut t = Texel::default();
        for layer in &self.project.layers {
            if !layer.visible || layer.opacity <= 0.0 {
                continue;
            }
            let m = self.mask(layer, i) * layer.opacity.clamp(0.0, 1.0);
            if m <= 0.0 {
                continue;
            }
            for c in Channel::ALL {
                if !layer.channels.has(c) {
                    continue;
                }
                let Some((v, cov)) = self.source(layer, c, i) else {
                    continue;
                };
                let a = (m * cov).clamp(0.0, 1.0);
                if a <= 0.0 {
                    continue;
                }
                self.apply(&mut t, layer.blend, c, v, a);
            }
        }
        t
    }

    fn apply(&self, t: &mut Texel, blend: BlendMode, c: Channel, v: [f32; 3], a: f32) {
        let mix = |under: f32, over: f32| {
            let b = blend.mix(under, over);
            under + (b - under) * a
        };
        match c {
            Channel::BaseColour => t.base = std::array::from_fn(|k| mix(t.base[k], v[k])),
            Channel::Emissive => t.emissive = std::array::from_fn(|k| mix(t.emissive[k], v[k])),
            Channel::Roughness => t.roughness = mix(t.roughness, v[0]).clamp(0.0, 1.0),
            Channel::Metallic => t.metallic = mix(t.metallic, v[0]).clamp(0.0, 1.0),
            Channel::Height => {
                let b = blend.mix_height(t.height, v[0]);
                t.height = (t.height + (b - t.height) * a).clamp(0.0, 1.0);
            }
            Channel::Normal => {
                let n = Vec3::new(v[0] * 2.0 - 1.0, v[1] * 2.0 - 1.0, v[2] * 2.0 - 1.0)
                    .normalize_or(Vec3::Z);
                t.normal = t.normal.lerp(n, a).normalize_or(Vec3::Z);
            }
        }
    }

    /// A layer's own value for a channel at texel `i`, and how much of it
    /// is there.
    fn source(&self, layer: &Layer, c: Channel, i: usize) -> Option<([f32; 3], f32)> {
        match &layer.kind {
            LayerKind::Paint { planes } => {
                let p = planes.get(&c)?;
                let cov = p.coverage(i);
                (cov > 0.0).then(|| (c.decode(p.texel(i)), cov))
            }
            LayerKind::Fill(fill) => {
                let maps = self.fills.get(&fill.source);
                let from_maps = maps.and_then(|m| {
                    let size = self.size as f32;
                    let (x, y) = (i % self.size, i / self.size);
                    let s = m.size as f32 * fill.repeat.max(0.01);
                    m.sample(c, (x as f32 + 0.5) / size * s, (y as f32 + 0.5) / size * s)
                });
                let mut v = match (from_maps, c) {
                    (Some(v), _) => v,
                    // A plain fill (or a picture without this map) has no
                    // normal of its own: leave the normal alone.
                    (None, Channel::Normal) => return None,
                    (None, _) => fill.values.get(c),
                };
                if c == Channel::BaseColour {
                    v = std::array::from_fn(|k| v[k] * fill.tint[k]);
                }
                Some((v, 1.0))
            }
        }
    }

    fn mask(&self, layer: &Layer, i: usize) -> f32 {
        let Some(mask) = &layer.mask else {
            return 1.0;
        };
        let mut v = match &mask.base {
            MaskBase::White => 1.0,
            MaskBase::Black => 0.0,
            MaskBase::Smart(s) => self.bake.smart_value(i, s),
        };
        if let Some(p) = &mask.painted {
            let cov = p.coverage(i);
            if cov > 0.0 {
                let painted = p.texel(i)[0] as f32 / 255.0;
                v += (painted - v) * cov;
            }
        }
        if mask.invert { 1.0 - v } else { v }
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn srgb_byte(v: f32) -> u8 {
    byte(linear_to_srgb(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::{BakeSettings, tests::cube};
    use crate::brush::{Brush, Stroke};
    use crate::layer::{Fill, Mask, SmartKind, SmartMask, Values};

    fn setup() -> (Project, MeshBake) {
        let bake = MeshBake::new(
            &cube(),
            64,
            BakeSettings {
                occlusion_rays: 4,
                ..Default::default()
            },
        );
        (Project::new(64), bake)
    }

    fn surface_texel(bake: &MeshBake, near: Vec3) -> usize {
        (0..bake.size * bake.size)
            .filter(|i| bake.coverage[*i] == crate::bake::SURFACE)
            .min_by(|a, b| {
                bake.position[*a]
                    .distance(near)
                    .total_cmp(&bake.position[*b].distance(near))
            })
            .unwrap()
    }

    #[test]
    fn the_base_fill_shows_through_an_empty_paint_layer() {
        let (p, bake) = setup();
        let mut set = TextureSet::new(64);
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let i = surface_texel(&bake, Vec3::new(0.0, 0.5, 0.0));
        let base = set.value(Channel::BaseColour, i);
        assert!((base[0] - 0.55).abs() < 0.02, "{base:?}");
        assert!((set.value(Channel::Roughness, i)[0] - 0.6).abs() < 0.01);
        // Flat: the normal points straight out.
        assert!(set.normal[i * 4 + 2] > 250);
        assert!(!set.has_glow());
    }

    #[test]
    fn paint_and_masks_mix_in_order() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.3,
            hardness: 1.0,
            flow: 1.0,
            values: Values {
                base_colour: [1.0, 0.0, 0.0],
                emissive: [0.0, 1.0, 0.0],
                ..Values::default()
            },
            channels: crate::channel::ChannelSet::only(&[Channel::BaseColour, Channel::Emissive]),
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::Y,
        );
        let mut set = TextureSet::new(64);
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let top = surface_texel(&bake, Vec3::new(0.0, 0.5, 0.0));
        let side = surface_texel(&bake, Vec3::new(0.0, 0.0, 0.5));
        assert!(set.value(Channel::BaseColour, top)[0] > 0.95);
        assert!(set.value(Channel::BaseColour, top)[1] < 0.02);
        assert!(set.value(Channel::BaseColour, side)[0] < 0.6);
        assert!(set.has_glow());

        // Half opacity mixes halfway.
        let id = p.active.unwrap();
        p.layer_mut(id).unwrap().opacity = 0.5;
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let r = set.value(Channel::BaseColour, top)[0];
        assert!((r - 0.775).abs() < 0.03, "{r}");

        // A black mask hides it all again.
        let l = p.layer_mut(id).unwrap();
        l.opacity = 1.0;
        l.mask = Some(Mask::new(MaskBase::Black));
        composite(&p, &bake, &Fills::new(), None, &mut set);
        assert!(set.value(Channel::BaseColour, top)[0] < 0.6);
    }

    #[test]
    fn a_worn_edge_mask_shows_on_edges_only() {
        let (mut p, bake) = setup();
        let mut fill = Layer::fill(
            "Edges",
            Fill {
                values: Values {
                    base_colour: [1.0, 1.0, 1.0],
                    ..Values::default()
                },
                ..Fill::default()
            },
        );
        let mut m = SmartMask::new(SmartKind::WornEdges);
        m.breakup = 0.0;
        m.amount = 0.6;
        fill.mask = Some(Mask::new(MaskBase::Smart(m)));
        p.add_layer(fill);
        let mut set = TextureSet::new(64);
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let edge = surface_texel(&bake, Vec3::new(0.0, 0.5, 0.5));
        let middle = surface_texel(&bake, Vec3::new(0.0, 0.5, 0.0));
        assert!(set.value(Channel::BaseColour, edge)[0] > 0.9);
        assert!(set.value(Channel::BaseColour, middle)[0] < 0.6);
    }

    #[test]
    fn height_paint_bends_the_normal() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.1,
            hardness: 0.0,
            flow: 1.0,
            values: Values {
                height: 1.0,
                ..Values::default()
            },
            channels: crate::channel::ChannelSet::only(&[Channel::Height]),
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::Y,
        );
        let mut set = TextureSet::new(64);
        composite(&p, &bake, &Fills::new(), None, &mut set);
        let mid = surface_texel(&bake, Vec3::new(0.0, 0.5, 0.0));
        let ring = surface_texel(&bake, Vec3::new(0.05, 0.5, 0.0));
        assert!(set.height[mid] > 0.9);
        // On the slope the normal tips away from the middle.
        let n = &set.normal[ring * 4..ring * 4 + 3];
        let tilt = (n[0] as i32 - 128).abs().max((n[1] as i32 - 128).abs());
        assert!(tilt > 6, "{n:?}");
    }

    #[test]
    fn a_partial_region_matches_a_full_pass() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.2,
            ..Brush::default()
        };
        let mut full = TextureSet::new(64);
        composite(&p, &bake, &Fills::new(), None, &mut full);
        let mut part = full.clone();
        let mut s = Stroke::begin(&p).unwrap();
        let dirty = s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::Y,
        );
        composite(&p, &bake, &Fills::new(), dirty, &mut part);
        composite(&p, &bake, &Fills::new(), None, &mut full);
        assert!(part == full);
    }

    #[test]
    fn texture_fills_repeat_across_the_model() {
        let (mut p, bake) = setup();
        let maps = FillMaps {
            size: 2,
            base_colour: Some(vec![
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
            ]),
            ..Default::default()
        };
        let source = FillSource::Texture("checks".into());
        let mut fills = Fills::new();
        fills.insert(source.clone(), Arc::new(maps));
        p.add_layer(Layer::fill(
            "Checks",
            Fill {
                source,
                repeat: 2.0,
                ..Fill::default()
            },
        ));
        let mut set = TextureSet::new(64);
        composite(&p, &bake, &fills, None, &mut set);
        let mostly = |a: usize, b: usize| {
            (0..64 * 64)
                .filter(|i| {
                    let v = set.value(Channel::BaseColour, *i);
                    v[a] > v[b] + 0.4
                })
                .count()
        };
        let (reds, blues) = (mostly(0, 2), mostly(2, 0));
        assert!(reds > 300 && blues > 300, "{reds} {blues}");
    }
}
