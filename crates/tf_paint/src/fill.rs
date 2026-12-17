//! Where a fill layer gets its values: plain numbers, a texture from the
//! texture maker, or a node material from the material editor.
//!
//! The editor turns a texture or material into [`FillMaps`] once (they are
//! square, repeating pictures) and hands them to the compositor; tf_paint
//! does not read files itself.

use serde::{Deserialize, Serialize};
use tf_material::Material;
use tf_material::image::ImageStore;
use tf_texture::{Map, MapData, TextureMaps};

use crate::channel::Channel;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FillSource {
    /// The fill's own plain values.
    #[default]
    Plain,
    /// A texture made in the texture maker, by its file name (stem).
    Texture(String),
    /// A material made in the material editor, by its file name (stem).
    Material(String),
}

impl FillSource {
    pub fn label(&self) -> String {
        match self {
            FillSource::Plain => "plain values".into(),
            FillSource::Texture(s) => format!("texture {s}"),
            FillSource::Material(s) => format!("material {s}"),
        }
    }
}

/// A fill's pictures, square and repeating. Rows from the top. A missing
/// channel falls back to the fill's plain value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FillMaps {
    pub size: usize,
    /// Linear colour.
    pub base_colour: Option<Vec<[f32; 3]>>,
    pub roughness: Option<Vec<f32>>,
    pub metallic: Option<Vec<f32>>,
    /// 0.5 is flat.
    pub height: Option<Vec<f32>>,
    /// Colour-coded directions, 0.5, 0.5, 1 is flat, green up.
    pub normal: Option<Vec<[f32; 3]>>,
    /// Linear colour.
    pub emissive: Option<Vec<[f32; 3]>>,
}

fn colours(m: &Map) -> Vec<[f32; 3]> {
    match &m.data {
        MapData::Colour(v) => v.clone(),
        MapData::Grey(v) => v.iter().map(|&g| [g; 3]).collect(),
    }
}

fn greys(m: &Map) -> Vec<f32> {
    match &m.data {
        MapData::Grey(v) => v.clone(),
        MapData::Colour(v) => v.iter().map(|c| tf_texture::map::luminance(*c)).collect(),
    }
}

impl FillMaps {
    /// From a texture maker texture's finished maps.
    pub fn from_texture(maps: &TextureMaps) -> Self {
        // The texture maker's height runs 0 (low) to 1 (high); keep it.
        Self {
            size: maps.size,
            base_colour: Some(colours(&maps.base_colour)),
            roughness: Some(greys(&maps.roughness)),
            metallic: Some(greys(&maps.metallic)),
            height: Some(greys(&maps.height)),
            normal: Some(colours(&maps.normal)),
            emissive: maps.has_glow().then(|| colours(&maps.emissive)),
        }
    }

    /// From a node material, worked out on the CPU at `size`. Nodes that
    /// read the surface direction see a flat square facing you, so those
    /// parts may differ from the material on a ball.
    pub fn from_material(material: &Material, size: usize, images: &mut ImageStore) -> Self {
        let size = size.max(1);
        let previews = tf_material::eval::evaluate(material, size, 0.0, images);
        let graph = &material.graph;
        let Some(out) = graph
            .nodes()
            .iter()
            .find(|n| n.kind.op == tf_material::Op::Output)
        else {
            return Self {
                size,
                ..Default::default()
            };
        };
        let input = |pin: usize| -> Option<Vec<[f32; 3]>> {
            let src = graph.source(tf_material::tf_graph::InPin { node: out.id, pin })?;
            Some(previews.get(&src.node)?.get(src.pin)?.pixels.clone())
        };
        let constant = |pin: usize| vec![out.kind.input_value(pin); size * size];
        let grey = |v: Vec<[f32; 3]>| v.into_iter().map(|c| c[0]).collect::<Vec<f32>>();
        Self {
            size,
            base_colour: Some(input(0).unwrap_or_else(|| constant(0))),
            metallic: Some(grey(input(1).unwrap_or_else(|| constant(1)))),
            roughness: Some(grey(input(2).unwrap_or_else(|| constant(2)))),
            height: None,
            // Material normals are -1..1 directions; store them colour-coded.
            normal: input(3).map(|v| {
                v.into_iter()
                    .map(|n| [n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5])
                    .collect()
            }),
            emissive: input(4).or_else(|| {
                let c = out.kind.input_value(4);
                (c != [0.0; 3]).then(|| constant(4))
            }),
        }
    }

    /// The value of `channel` at picture position (x, y) in pixels of this
    /// map (any number; the picture repeats), read smoothly.
    pub fn sample(&self, channel: Channel, x: f32, y: f32) -> Option<[f32; 3]> {
        let s = self.size;
        if s == 0 {
            return None;
        }
        let colour = |v: &Vec<[f32; 3]>| bilinear(s, x, y, |i| v[i]);
        let grey = |v: &Vec<f32>| {
            let g = bilinear(s, x, y, |i| [v[i]; 3])[0];
            [g; 3]
        };
        match channel {
            Channel::BaseColour => self.base_colour.as_ref().map(colour),
            Channel::Roughness => self.roughness.as_ref().map(grey),
            Channel::Metallic => self.metallic.as_ref().map(grey),
            Channel::Height => self.height.as_ref().map(grey),
            Channel::Normal => self.normal.as_ref().map(colour),
            Channel::Emissive => self.emissive.as_ref().map(colour),
        }
    }
}

fn bilinear(s: usize, x: f32, y: f32, at: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
    let fx = x - 0.5;
    let fy = y - 0.5;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    let w = |v: f32| (v as i64).rem_euclid(s as i64) as usize;
    let (xa, xb, ya, yb) = (w(x0), w(x0 + 1.0), w(y0), w(y0 + 1.0));
    let a = at(ya * s + xa);
    let b = at(ya * s + xb);
    let c = at(yb * s + xa);
    let d = at(yb * s + xb);
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bottom = c[k] + (d[k] - c[k]) * tx;
        top + (bottom - top) * ty
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_repeat_and_blend() {
        let maps = FillMaps {
            size: 2,
            roughness: Some(vec![0.0, 1.0, 0.0, 1.0]),
            ..Default::default()
        };
        // Texel centres read their own value.
        assert!((maps.sample(Channel::Roughness, 0.5, 0.5).unwrap()[0]).abs() < 1e-6);
        assert!((maps.sample(Channel::Roughness, 1.5, 0.5).unwrap()[0] - 1.0).abs() < 1e-6);
        // Halfway between is the mix, and it repeats past the edge.
        assert!((maps.sample(Channel::Roughness, 1.0, 0.5).unwrap()[0] - 0.5).abs() < 1e-6);
        assert_eq!(
            maps.sample(Channel::Roughness, 2.5, 0.5),
            maps.sample(Channel::Roughness, 0.5, 0.5)
        );
        assert!(maps.sample(Channel::BaseColour, 0.5, 0.5).is_none());
    }

    #[test]
    fn texture_maps_become_fill_maps() {
        let g = tf_texture::presets::build(tf_texture::Preset::Stone, "Stone");
        let maps = tf_texture::bake(&g.graph, 16, &tf_texture::NoSources);
        let fill = FillMaps::from_texture(&maps);
        assert_eq!(fill.size, 16);
        assert_eq!(fill.base_colour.as_ref().unwrap().len(), 256);
        assert!(fill.normal.is_some());
    }

    #[test]
    fn a_plain_material_fills_with_its_colour() {
        let m = Material::new("Red");
        let mut images = ImageStore::default();
        let fill = FillMaps::from_material(&m, 4, &mut images);
        let c = fill.sample(Channel::BaseColour, 1.0, 1.0).unwrap();
        // A new material starts as a warm brown.
        assert!(
            (c[0] - 0.6).abs() < 1e-3 && (c[2] - 0.3).abs() < 1e-3,
            "{c:?}"
        );
        assert!(fill.normal.is_none());
    }
}
