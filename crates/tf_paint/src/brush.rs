//! Brushes and strokes: painting texels near a point on the model.
//!
//! A dab paints every texel whose surface point lies inside a ball around
//! the brush point (object space, metres), so a stroke flows across UV
//! seams without a break. A [`Stroke`] keeps a copy of each undo tile
//! before it first changes it and hands back a [`StrokeDiff`] when done.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::bake::{MeshBake, smoothstep};
use crate::channel::{Channel, ChannelSet};
use crate::composite::TextureSet;
use crate::layer::{LayerKind, Values};
use crate::plane::{Dirty, Plane, add_dirty};
use crate::project::{Part, Project};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrushMode {
    /// Lay the brush's values down.
    #[default]
    Paint,
    /// Take paint away again.
    Erase,
    /// Copy what the model shows at another spot.
    Clone,
}

impl BrushMode {
    pub const ALL: [BrushMode; 3] = [BrushMode::Paint, BrushMode::Erase, BrushMode::Clone];

    pub fn label(self) -> &'static str {
        match self {
            BrushMode::Paint => "Paint",
            BrushMode::Erase => "Erase",
            BrushMode::Clone => "Clone",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            BrushMode::Paint => "Paint the brush's colour and surface values.",
            BrushMode::Erase => "Rub paint off the layer so the layers below show.",
            BrushMode::Clone => {
                "Copy what the model shows at the source spot. Alt-click sets the source."
            }
        }
    }
}

/// Mirror the brush across the model's middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symmetry {
    /// Left and right (Unity's x).
    pub x: bool,
    /// Top and bottom.
    pub y: bool,
    /// Front and back.
    pub z: bool,
}

impl Symmetry {
    /// Every mirror image of `p` (object space), the point itself first.
    pub fn points(self, p: Vec3) -> Vec<Vec3> {
        let mut out = vec![p];
        let flips = [
            (self.x, Vec3::new(-1.0, 1.0, 1.0)),
            (self.y, Vec3::new(1.0, -1.0, 1.0)),
            (self.z, Vec3::new(1.0, 1.0, -1.0)),
        ];
        for (on, f) in flips {
            if on {
                let more: Vec<Vec3> = out.iter().map(|q| *q * f).collect();
                out.extend(more);
            }
        }
        out
    }

    /// The flip that takes the original point to `points(p)[k]`.
    pub fn flip(self, k: usize) -> Vec3 {
        let mut f = Vec3::ONE;
        let mut bit = 1;
        for (on, axis) in [(self.x, 0), (self.y, 1), (self.z, 2)] {
            if on {
                if k & bit != 0 {
                    f[axis] = -1.0;
                }
                bit <<= 1;
            }
        }
        f
    }
}

/// A grey picture the brush paints through, like a stencil held against
/// the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct StencilPicture {
    pub width: usize,
    pub height: usize,
    /// 0 (blocks paint) to 1 (lets it through), rows from the top.
    pub values: Vec<f32>,
}

impl StencilPicture {
    pub fn from_image(img: &image::DynamicImage) -> Self {
        let g = img.to_luma8();
        Self {
            width: g.width() as usize,
            height: g.height() as usize,
            values: g.as_raw().iter().map(|v| *v as f32 / 255.0).collect(),
        }
    }

    /// Value at picture position (u right, v down), 0..1, repeating.
    pub fn sample(&self, uv: Vec2) -> f32 {
        if self.width == 0 || self.height == 0 {
            return 1.0;
        }
        let x = ((uv.x.rem_euclid(1.0)) * self.width as f32) as usize;
        let y = ((uv.y.rem_euclid(1.0)) * self.height as f32) as usize;
        self.values[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stencil {
    pub picture: Arc<StencilPicture>,
    /// Object space to stencil picture position (x right, y down, 0..1
    /// across one copy of the picture). The editor builds it from the
    /// camera and where the stencil sits on screen.
    pub to_picture: Mat4,
    pub invert: bool,
}

impl Stencil {
    pub fn value(&self, p: Vec3) -> f32 {
        let q = self.to_picture.project_point3(p);
        let v = self.picture.sample(Vec2::new(q.x, q.y));
        if self.invert { 1.0 - v } else { v }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brush {
    pub mode: BrushMode,
    /// Radius in metres.
    pub radius: f32,
    /// 0 is a soft edge, 1 a hard one.
    pub hardness: f32,
    /// How much each dab lays down, 0 to 1.
    pub flow: f32,
    /// Gap between dabs, as a share of the radius.
    pub spacing: f32,
    /// What the brush paints.
    pub values: Values,
    /// Which channels the brush paints.
    pub channels: ChannelSet,
    /// On a mask: paint white (show the layer) or black (hide it).
    pub mask_white: bool,
    /// Clone tool: where it copies from, relative to the brush, in metres.
    pub clone_offset: Vec3,
    pub symmetry: Symmetry,
    /// Paint only on faces turned towards the brush (stops paint going
    /// through thin walls).
    pub front_only: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: BrushMode::Paint,
            radius: 0.05,
            hardness: 0.5,
            flow: 0.8,
            spacing: 0.25,
            values: Values::default(),
            channels: ChannelSet::only(&[
                Channel::BaseColour,
                Channel::Roughness,
                Channel::Metallic,
            ]),
            mask_white: true,
            clone_offset: Vec3::new(0.1, 0.0, 0.0),
            symmetry: Symmetry::default(),
            front_only: true,
        }
    }
}

impl Brush {
    /// How strongly the brush paints at `d` metres from its middle.
    pub fn falloff(&self, d: f32) -> f32 {
        let t = d / self.radius.max(1e-6);
        let h = self.hardness.clamp(0.0, 0.98);
        1.0 - smoothstep(h, 1.0, t)
    }
}

/// What one plane looked like before a change: changed tiles, or the
/// whole plane (None = there was no plane yet).
#[derive(Clone, Debug, PartialEq)]
pub enum PlaneDiff {
    Tiles(Vec<(usize, Vec<u8>)>),
    Whole(Option<Arc<Plane>>),
}

/// Enough to undo a paint stroke (and, after [`StrokeDiff::swap`], to redo it).
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeDiff {
    pub layer: u64,
    pub parts: Vec<(Part, PlaneDiff)>,
}

impl StrokeDiff {
    /// Put the saved texels back and keep what was there instead, so
    /// calling it again redoes the change.
    pub fn swap(&mut self, project: &mut Project) {
        for (part, diff) in &mut self.parts {
            match diff {
                PlaneDiff::Whole(saved) => {
                    let now = project.replace_plane(self.layer, *part, saved.take());
                    *saved = now;
                }
                PlaneDiff::Tiles(tiles) => {
                    let Some(plane) = project.plane(self.layer, *part).cloned() else {
                        continue;
                    };
                    let mut plane = Arc::unwrap_or_clone(plane);
                    for (t, numbers) in tiles.iter_mut() {
                        let now = plane.copy_tile(*t);
                        plane.put_tile(*t, numbers);
                        *numbers = now;
                    }
                    project.replace_plane(self.layer, *part, Some(Arc::new(plane)));
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|(_, d)| match d {
            PlaneDiff::Tiles(t) => t.is_empty(),
            PlaneDiff::Whole(_) => false,
        })
    }
}

struct Saved {
    /// The plane was made by this stroke.
    created: bool,
    tiles: BTreeMap<usize, Vec<u8>>,
}

/// One press-drag-release of the brush on one layer.
pub struct Stroke {
    pub layer: u64,
    pub on_mask: bool,
    saved: BTreeMap<Part, Saved>,
    last: Option<Vec3>,
    /// Distance travelled since the last dab.
    travel: f32,
}

impl Stroke {
    /// Start a stroke on the project's active layer. None when there is
    /// nothing the brush can paint on (no layer, or a fill layer's own
    /// values without a mask).
    pub fn begin(project: &Project) -> Option<Stroke> {
        let layer = project.active_layer()?;
        if project.on_mask {
            layer.mask.as_ref()?;
        } else if !layer.is_paint() {
            return None;
        }
        Some(Stroke {
            layer: layer.id,
            on_mask: project.on_mask,
            saved: BTreeMap::new(),
            last: None,
            travel: 0.0,
        })
    }

    /// Move the brush to `p` (object space, on the surface) and lay dabs
    /// along the way. `clone_from` is the finished picture to copy from
    /// for the clone tool. Returns the texels that changed.
    #[allow(clippy::too_many_arguments)]
    pub fn drag_to(
        &mut self,
        project: &mut Project,
        bake: &MeshBake,
        brush: &Brush,
        stencil: Option<&Stencil>,
        clone_from: Option<&TextureSet>,
        p: Vec3,
        normal: Vec3,
    ) -> Option<Dirty> {
        let step = (brush.radius * brush.spacing.max(0.02)).max(1e-5);
        let mut dirty = None;
        let mut points = Vec::new();
        match self.last {
            None => points.push(p),
            Some(last) => {
                let d = last.distance(p);
                let mut at = step - self.travel;
                while at <= d {
                    points.push(last.lerp(p, at / d.max(1e-9)));
                    at += step;
                }
                self.travel = d - (at - step);
                if points.is_empty() {
                    self.travel = self.travel.min(step);
                }
            }
        }
        self.last = Some(p);
        for q in points {
            if let Some(d) = self.dab(project, bake, brush, stencil, clone_from, q, normal) {
                add_dirty(&mut dirty, d);
            }
        }
        dirty
    }

    /// One dab at `p`, mirrored as the brush's symmetry says.
    #[allow(clippy::too_many_arguments)]
    pub fn dab(
        &mut self,
        project: &mut Project,
        bake: &MeshBake,
        brush: &Brush,
        stencil: Option<&Stencil>,
        clone_from: Option<&TextureSet>,
        p: Vec3,
        normal: Vec3,
    ) -> Option<Dirty> {
        let size = bake.size;
        if project.resolution != size {
            return None;
        }
        // Gather the strength each texel gets (mirrors add up, capped).
        let mut hits: BTreeMap<usize, f32> = BTreeMap::new();
        for (k, q) in brush.symmetry.points(p).into_iter().enumerate() {
            let flip = brush.symmetry.flip(k);
            let n = normal * flip;
            bake.each_near(q, brush.radius, |i, d| {
                if brush.front_only && bake.normal[i].dot(n) < 0.2 {
                    return;
                }
                let mut a = brush.falloff(d) * brush.flow;
                if let Some(s) = stencil {
                    a *= s.value(bake.position[i] * flip);
                }
                if a > 0.0 {
                    let e = hits.entry(i).or_insert(0.0);
                    *e = (*e + a).min(1.0);
                }
            });
        }
        if hits.is_empty() {
            return None;
        }
        let mut dirty: Option<Dirty> = None;
        for &i in hits.keys() {
            add_dirty(&mut dirty, Dirty::texel(i % size, i / size));
        }
        let parts: Vec<Part> = if self.on_mask {
            vec![Part::Mask]
        } else {
            Channel::PAINTABLE
                .into_iter()
                .filter(|c| brush.channels.has(*c))
                .map(Part::Channel)
                .collect()
        };
        for part in parts {
            let mut plane = self.open_plane(project, part, size, &hits);
            let comps = plane.comps;
            for (&i, &a) in &hits {
                let t = plane.texel_mut(i);
                let cov = t[comps - 1] as f32 / 255.0;
                match brush.mode {
                    BrushMode::Erase => {
                        t[comps - 1] = to_byte(cov * (1.0 - a));
                    }
                    BrushMode::Paint | BrushMode::Clone => {
                        let want: [f32; 3] = match (part, brush.mode) {
                            (Part::Mask, _) => [if brush.mask_white { 1.0 } else { 0.0 }; 3],
                            (Part::Channel(c), BrushMode::Clone) => {
                                let Some(src) = clone_from.and_then(|set| {
                                    clone_source(bake, set, i, brush.clone_offset, c)
                                }) else {
                                    continue;
                                };
                                src
                            }
                            (Part::Channel(c), _) => brush.values.get(c),
                        };
                        let new_cov = a + cov * (1.0 - a);
                        let c = match part {
                            Part::Channel(c) => c,
                            Part::Mask => Channel::Roughness,
                        };
                        let old = c.decode(t);
                        let mixed: [f32; 3] = std::array::from_fn(|k| {
                            (want[k] * a + old[k] * cov * (1.0 - a)) / new_cov.max(1e-6)
                        });
                        let enc = c.encode(mixed);
                        t[..comps - 1].copy_from_slice(&enc[..comps - 1]);
                        t[comps - 1] = to_byte(new_cov);
                    }
                }
            }
            project.replace_plane(self.layer, part, Some(Arc::new(plane)));
        }
        dirty
    }

    /// Take the plane out to change it, saving the tiles about to change.
    fn open_plane(
        &mut self,
        project: &mut Project,
        part: Part,
        size: usize,
        texels: &BTreeMap<usize, f32>,
    ) -> Plane {
        let existing = project.replace_plane(self.layer, part, None);
        let saved = self.saved.entry(part).or_insert_with(|| Saved {
            created: existing.is_none(),
            tiles: BTreeMap::new(),
        });
        let plane = match existing {
            Some(p) => Arc::unwrap_or_clone(p),
            None => Plane::new(size, part.comps()),
        };
        if !saved.created {
            for &i in texels.keys() {
                let t = plane.tile_of(i % size, i / size);
                saved.tiles.entry(t).or_insert_with(|| plane.copy_tile(t));
            }
        }
        plane
    }

    /// Paint a picture onto the model as seen from `eye` (object space):
    /// the projection tool. `to_picture` maps object space to picture
    /// position (x right, y down, 0..1); texels hidden from the eye or
    /// outside the picture are left alone. `picture` is linear RGBA.
    #[allow(clippy::too_many_arguments)]
    pub fn project_picture(
        &mut self,
        project: &mut Project,
        bake: &MeshBake,
        picture: &ProjectionPicture,
        to_picture: Mat4,
        eye: Vec3,
        strength: f32,
        values: &Values,
        channels: ChannelSet,
    ) -> Option<Dirty> {
        let size = bake.size;
        if project.resolution != size || self.on_mask {
            return None;
        }
        let n = size * size;
        let mut hits: BTreeMap<usize, f32> = BTreeMap::new();
        let mut colours: BTreeMap<usize, [f32; 3]> = BTreeMap::new();
        let mut a_all = vec![0.0f32; n];
        let mut c_all = vec![[0.0f32; 3]; n];
        let reach = bake.model_size() * 0.002;
        let ref_bake = bake;
        crate::bake::par_rows(&mut a_all, size, |y0, rows| {
            for (k, a) in rows.iter_mut().enumerate() {
                let i = y0 * size + k;
                if !ref_bake.is_on_surface(i) {
                    continue;
                }
                let pos = ref_bake.position[i];
                let to_eye = eye - pos;
                let dist = to_eye.length();
                if dist < 1e-6 {
                    continue;
                }
                let dir = to_eye / dist;
                let facing = ref_bake.normal[i].dot(dir);
                if facing <= 0.05 {
                    continue;
                }
                let q = to_picture.project_point3(pos);
                if !(0.0..=1.0).contains(&q.x) || !(0.0..=1.0).contains(&q.y) {
                    continue;
                }
                let px = picture.sample(Vec2::new(q.x, q.y));
                if px[3] <= 0.0 {
                    continue;
                }
                if ref_bake
                    .bvh
                    .any(pos + ref_bake.normal[i] * reach, dir, dist - reach)
                {
                    continue;
                }
                *a = strength * px[3] * smoothstep(0.05, 0.35, facing);
            }
        });
        for i in 0..n {
            if a_all[i] > 0.0 {
                let q = to_picture.project_point3(bake.position[i]);
                let px = picture.sample(Vec2::new(q.x, q.y));
                c_all[i] = [px[0], px[1], px[2]];
                hits.insert(i, a_all[i].min(1.0));
                colours.insert(i, c_all[i]);
            }
        }
        if hits.is_empty() {
            return None;
        }
        let mut dirty = None;
        for &i in hits.keys() {
            add_dirty(&mut dirty, Dirty::texel(i % size, i / size));
        }
        for c in Channel::PAINTABLE {
            if !channels.has(c) {
                continue;
            }
            let part = Part::Channel(c);
            let mut plane = self.open_plane(project, part, size, &hits);
            let comps = plane.comps;
            for (&i, &a) in &hits {
                let want = if c == Channel::BaseColour {
                    colours[&i]
                } else {
                    values.get(c)
                };
                let t = plane.texel_mut(i);
                let cov = t[comps - 1] as f32 / 255.0;
                let new_cov = a + cov * (1.0 - a);
                let old = c.decode(t);
                let mixed: [f32; 3] = std::array::from_fn(|k| {
                    (want[k] * a + old[k] * cov * (1.0 - a)) / new_cov.max(1e-6)
                });
                let enc = c.encode(mixed);
                t[..comps - 1].copy_from_slice(&enc[..comps - 1]);
                t[comps - 1] = to_byte(new_cov);
            }
            project.replace_plane(self.layer, part, Some(Arc::new(plane)));
        }
        dirty
    }

    /// Finish: what undo needs, or None if nothing changed.
    pub fn finish(self, project: &Project) -> Option<StrokeDiff> {
        let mut parts = Vec::new();
        for (part, saved) in self.saved {
            if saved.created {
                parts.push((part, PlaneDiff::Whole(None)));
            } else if !saved.tiles.is_empty() {
                parts.push((part, PlaneDiff::Tiles(saved.tiles.into_iter().collect())));
            }
        }
        let _ = project;
        let d = StrokeDiff {
            layer: self.layer,
            parts,
        };
        (!d.parts.is_empty()).then_some(d)
    }
}

/// A picture for the projection tool: linear RGBA, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectionPicture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
}

impl ProjectionPicture {
    pub fn from_image(img: &image::DynamicImage) -> Self {
        let rgba = img.to_rgba8();
        let lut = crate::channel::srgb_lut();
        Self {
            width: rgba.width() as usize,
            height: rgba.height() as usize,
            pixels: rgba
                .pixels()
                .map(|p| {
                    [
                        lut[p[0] as usize],
                        lut[p[1] as usize],
                        lut[p[2] as usize],
                        p[3] as f32 / 255.0,
                    ]
                })
                .collect(),
        }
    }

    pub fn sample(&self, uv: Vec2) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let x = (uv.x.clamp(0.0, 1.0) * self.width as f32) as usize;
        let y = (uv.y.clamp(0.0, 1.0) * self.height as f32) as usize;
        self.pixels[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// What the finished picture shows `offset` away from texel `i`.
fn clone_source(
    bake: &MeshBake,
    set: &TextureSet,
    i: usize,
    offset: Vec3,
    c: Channel,
) -> Option<[f32; 3]> {
    let target = bake.position[i] + offset;
    let r = bake.texel_metres * 3.0;
    let mut best: Option<(usize, f32)> = None;
    let mut look = r;
    for _ in 0..3 {
        bake.each_near(target, look, |j, d| {
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((j, d));
            }
        });
        if best.is_some() {
            break;
        }
        look *= 3.0;
    }
    best.map(|(j, _)| set.value(c, j))
}

/// Which plane a stroke writes, and its layer must hold planes: used by
/// the editor to say why the brush does nothing.
pub fn why_not(project: &Project) -> Option<&'static str> {
    let Some(layer) = project.active_layer() else {
        return Some("Pick a layer to paint on.");
    };
    if project.on_mask {
        if layer.mask.is_none() {
            return Some("This layer has no mask. Add one first.");
        }
        return None;
    }
    match layer.kind {
        LayerKind::Paint { .. } => None,
        LayerKind::Fill(_) => Some(
            "Fill layers take their look from their settings. Add a mask to paint where it shows, or pick a paint layer.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::{BakeSettings, tests::cube};

    fn setup() -> (Project, MeshBake) {
        let mesh = cube();
        let bake = MeshBake::new(
            &mesh,
            64,
            BakeSettings {
                occlusion_rays: 4,
                ..Default::default()
            },
        );
        (Project::new(64), bake)
    }

    #[test]
    fn a_dab_paints_near_the_point_and_undo_takes_it_away() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.2,
            hardness: 1.0,
            flow: 1.0,
            values: Values {
                base_colour: [1.0, 0.0, 0.0],
                ..Values::default()
            },
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        let top = Vec3::new(0.0, 0.5, 0.0);
        let dirty = s
            .drag_to(&mut p, &bake, &brush, None, None, top, Vec3::Y)
            .unwrap();
        assert!(!dirty.is_empty());
        let layer = s.layer;
        let plane = p
            .plane(layer, Part::Channel(Channel::BaseColour))
            .unwrap()
            .clone();
        // Texels near the top middle are red; texels on the bottom are not.
        let mut near = 0;
        for i in 0..64 * 64 {
            if !bake.is_on_surface(i) {
                continue;
            }
            let d = bake.position[i].distance(top);
            let cov = plane.coverage(i);
            if d < 0.15 {
                assert!(cov > 0.9, "texel {i} at {d}");
                near += 1;
            }
            if bake.position[i].y < 0.0 {
                assert_eq!(cov, 0.0);
            }
        }
        assert!(near > 4);
        let mut diff = s.finish(&p).unwrap();
        diff.swap(&mut p);
        assert!(p.plane(layer, Part::Channel(Channel::BaseColour)).is_none());
        diff.swap(&mut p);
        assert_eq!(
            p.plane(layer, Part::Channel(Channel::BaseColour)).unwrap(),
            &plane
        );
    }

    #[test]
    fn second_strokes_undo_by_tiles() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.2,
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
        s.finish(&p).unwrap();
        let layer = p.active.unwrap();
        let before = p
            .plane(layer, Part::Channel(Channel::Roughness))
            .unwrap()
            .clone();
        let erase = Brush {
            mode: BrushMode::Erase,
            flow: 1.0,
            hardness: 1.0,
            radius: 0.3,
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &erase,
            None,
            None,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::Y,
        );
        let mut d = s.finish(&p).unwrap();
        assert!(matches!(d.parts[0].1, PlaneDiff::Tiles(_)));
        assert_ne!(
            p.plane(layer, Part::Channel(Channel::Roughness)).unwrap(),
            &before
        );
        d.swap(&mut p);
        assert_eq!(
            p.plane(layer, Part::Channel(Channel::Roughness)).unwrap(),
            &before
        );
    }

    #[test]
    fn symmetry_paints_the_other_side() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.15,
            hardness: 1.0,
            flow: 1.0,
            symmetry: Symmetry {
                x: true,
                ..Default::default()
            },
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(0.3, 0.5, 0.0),
            Vec3::Y,
        );
        let plane = p
            .plane(p.active.unwrap(), Part::Channel(Channel::BaseColour))
            .unwrap();
        let painted_at = |x: f32| {
            (0..64 * 64).any(|i| {
                bake.is_on_surface(i)
                    && bake.position[i].distance(Vec3::new(x, 0.5, 0.0)) < 0.08
                    && plane.coverage(i) > 0.5
            })
        };
        assert!(painted_at(0.3));
        assert!(painted_at(-0.3));
        assert_eq!(
            Symmetry {
                x: true,
                z: true,
                y: false
            }
            .points(Vec3::ONE)
            .len(),
            4
        );
    }

    #[test]
    fn dabs_are_spaced_along_a_drag() {
        let (mut p, bake) = setup();
        let brush = Brush {
            radius: 0.1,
            spacing: 0.5,
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(-0.4, 0.5, 0.0),
            Vec3::Y,
        );
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            None,
            None,
            Vec3::new(0.4, 0.5, 0.0),
            Vec3::Y,
        );
        let plane = p
            .plane(p.active.unwrap(), Part::Channel(Channel::BaseColour))
            .unwrap();
        // The whole line between the two points got paint.
        for k in 0..=8 {
            let x = -0.4 + 0.1 * k as f32;
            let ok = (0..64 * 64).any(|i| {
                bake.is_on_surface(i)
                    && bake.position[i].distance(Vec3::new(x, 0.5, 0.0)) < 0.05
                    && plane.coverage(i) > 0.3
            });
            assert!(ok, "gap at {x}");
        }
    }

    #[test]
    fn a_stencil_blocks_paint() {
        let (mut p, bake) = setup();
        // Left half black, right half white, held over the top face.
        let picture = Arc::new(StencilPicture {
            width: 2,
            height: 1,
            values: vec![0.0, 1.0],
        });
        // x -0.5..0.5 -> 0..1
        let to_picture = Mat4::from_translation(Vec3::new(0.5, 0.5, 0.0));
        let stencil = Stencil {
            picture,
            to_picture,
            invert: false,
        };
        let brush = Brush {
            radius: 0.4,
            hardness: 1.0,
            flow: 1.0,
            ..Brush::default()
        };
        let mut s = Stroke::begin(&p).unwrap();
        s.drag_to(
            &mut p,
            &bake,
            &brush,
            Some(&stencil),
            None,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::Y,
        );
        let plane = p
            .plane(p.active.unwrap(), Part::Channel(Channel::BaseColour))
            .unwrap();
        for i in 0..64 * 64 {
            if !bake.is_on_surface(i) || bake.position[i].y < 0.49 {
                continue;
            }
            let x = bake.position[i].x;
            if x < -0.1 && x > -0.3 {
                assert_eq!(plane.coverage(i), 0.0);
            }
            if x > 0.1 && x < 0.3 && bake.position[i].z.abs() < 0.2 {
                assert!(plane.coverage(i) > 0.9);
            }
        }
    }

    #[test]
    fn projection_paints_only_what_the_eye_sees() {
        let (mut p, bake) = setup();
        let picture = ProjectionPicture {
            width: 1,
            height: 1,
            pixels: vec![[0.0, 0.0, 1.0, 1.0]],
        };
        // Looking straight down from above: x,z -> picture.
        let to_picture = Mat4::from_cols(
            glam::Vec4::new(0.5, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.5, 0.0, 0.0),
            glam::Vec4::new(0.5, 0.5, 0.0, 1.0),
        );
        let mut s = Stroke::begin(&p).unwrap();
        s.project_picture(
            &mut p,
            &bake,
            &picture,
            to_picture,
            Vec3::new(0.0, 5.0, 0.0),
            1.0,
            &Values::default(),
            ChannelSet::only(&[Channel::BaseColour]),
        )
        .unwrap();
        let plane = p
            .plane(p.active.unwrap(), Part::Channel(Channel::BaseColour))
            .unwrap();
        for i in 0..64 * 64 {
            if bake.coverage[i] != 1 {
                continue;
            }
            let pos = bake.position[i];
            if pos.y > 0.49 && pos.x.abs() < 0.45 && pos.z.abs() < 0.45 {
                assert!(plane.coverage(i) > 0.9);
            }
            if pos.y < -0.49 {
                assert_eq!(plane.coverage(i), 0.0, "bottom painted");
            }
        }
    }
}
