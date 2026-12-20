//! Counting what a game camera here would draw.
//!
//! The editor draws every copy of every model at full detail, every frame. A
//! game engine skips copies outside the view and draws far copies with fewer
//! triangles (detail levels). So the counts here are worked out the game's
//! way from plain scene data the app hands over, not read from the editor's
//! renderer; otherwise following the advice would never move a light.

use crate::Measure;
use tf_core::glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

/// The camera the counts are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub view_proj: Mat4,
    pub position: Vec3,
    /// Vertical field of view, radians.
    pub fov_y: f32,
}

/// The six planes of a camera's view (wgpu's 0..1 depth). The same test as
/// tf_render's, which can't be used here without pulling in the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self {
        let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
        let mut planes = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2];
        for p in &mut planes {
            let len = p.xyz().length();
            if len > 0.0 {
                *p /= len;
            }
        }
        Self { planes }
    }

    /// False only when the sphere is wholly outside one plane.
    pub fn sees_sphere(&self, centre: Vec3, radius: f32) -> bool {
        if !centre.is_finite() {
            return true;
        }
        self.planes
            .iter()
            .all(|p| p.xyz().dot(centre) + p.w >= -radius)
    }
}

/// How tall a sphere of `radius` at `distance` looks, in percent of the
/// screen height. Unity switches detail levels by this share.
pub fn screen_percent(radius: f32, distance: f32, fov_y: f32) -> f32 {
    if distance <= radius {
        return 100.0;
    }
    let visible_height = 2.0 * distance * (fov_y * 0.5).tan();
    if visible_height <= 0.0 {
        return 100.0;
    }
    2.0 * radius / visible_height * 100.0
}

/// Which detail level a game draws at `percent` of the screen height. `levels`
/// are (share of triangles kept in percent, used while taller than this
/// percent of the screen), most detailed first, as in tf_assets' LodSettings.
/// None: smaller than the last level, so the game doesn't draw it.
/// No levels: always the full model.
pub fn lod_level(levels: &[(f32, f32)], percent: f32) -> Option<usize> {
    if levels.is_empty() {
        return Some(usize::MAX);
    }
    levels.iter().position(|&(_, until)| percent >= until)
}

/// Bytes a picture takes in a game: 1 byte per pixel once compressed (BC7 on
/// PC and Steam Deck, ASTC 4x4 on phones), plus a third for its smaller
/// copies (mipmaps).
pub fn game_bytes(width: u32, height: u32) -> u64 {
    let pixels = width as u64 * height as u64;
    pixels + pixels / 3
}

/// One kind of placed model (a Library object).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelKind {
    pub name: String,
    /// Triangles of the full model.
    pub triangles: u64,
    /// Centre of the model's bounding sphere, in its own space at size 1.
    pub centre: Vec3,
    pub radius: f32,
    /// Materials the model is drawn with (at least 1).
    pub materials: u32,
    /// Detail levels the game uses: see [`lod_level`]. Empty: one level.
    pub levels: Vec<(f32, f32)>,
    /// The detail levels' name, as the Library shows it ("Balanced").
    pub levels_name: String,
    /// True when it already uses the levels that drop detail fastest.
    pub on_fastest_levels: bool,
}

/// One placed copy of a model or a plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copy {
    /// Index into the model or plant kinds.
    pub kind: usize,
    /// Where its own origin sits in the world.
    pub position: Vec3,
    /// Size as a multiple of the model.
    pub scale: f32,
}

/// One kind of painted plant.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantKindInfo {
    pub name: String,
    pub triangles: u64,
    pub centre: Vec3,
    pub radius: f32,
}

/// The ground the camera sees. tf_render already skips chunks out of view
/// and picks their detail, so these come from it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub triangles: u64,
    pub chunks: u64,
    /// Ground material layers drawn over each chunk.
    pub layers: u64,
}

/// Anything else that is drawn whole: water, the character, models made in
/// Model mode, the sky.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub what: String,
    pub triangles: u64,
    pub draw_calls: u64,
}

/// A picture the scene uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// Everything [`count`] looks at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene<'a> {
    pub ground: Ground,
    pub models: &'a [ModelKind],
    pub copies: &'a [Copy],
    pub plant_kinds: &'a [PlantKindInfo],
    pub plants: &'a [Copy],
    pub extras: &'a [Extra],
    pub pictures: &'a [Picture],
}

/// What a part of a count came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// A Library model, by its index in [`Scene::models`].
    Model(usize),
    /// A plant kind, by its index in [`Scene::plant_kinds`].
    Plant(usize),
    Ground,
    Picture {
        width: u32,
        height: u32,
    },
    Other,
}

/// One part of a count, for advice.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub what: String,
    pub amount: u64,
    /// Copies in view (models and plants), else 0.
    pub copies: u64,
    pub kind: SourceKind,
}

/// The four counts, each with its sources biggest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    pub values: [u64; 4],
    pub sources: [Vec<Source>; 4],
}

impl Counts {
    pub fn get(&self, m: Measure) -> u64 {
        self.values[m.index()]
    }

    pub fn sources(&self, m: Measure) -> &[Source] {
        &self.sources[m.index()]
    }

    fn add(&mut self, m: Measure, source: Source) {
        if source.amount == 0 {
            return;
        }
        self.values[m.index()] += source.amount;
        self.sources[m.index()].push(source);
    }
}

/// Count what a game camera would draw, the way [`Measure`] describes.
pub fn count(camera: &Camera, scene: &Scene) -> Counts {
    let frustum = Frustum::from_view_proj(camera.view_proj);
    let mut counts = Counts::default();

    // The sky: one triangle over the whole screen.
    counts.add(
        Measure::DrawCalls,
        Source {
            what: "The sky".into(),
            amount: 1,
            copies: 0,
            kind: SourceKind::Other,
        },
    );
    let ground = scene.ground;
    counts.add(
        Measure::Triangles,
        Source {
            what: "The ground".into(),
            amount: ground.triangles,
            copies: 0,
            kind: SourceKind::Ground,
        },
    );
    counts.add(
        Measure::DrawCalls,
        Source {
            what: "The ground".into(),
            amount: ground.chunks * (1 + ground.layers),
            copies: 0,
            kind: SourceKind::Ground,
        },
    );

    // Models: copies in view, at the detail level the game would use.
    let mut model_tris = vec![0u64; scene.models.len()];
    let mut model_seen = vec![0u64; scene.models.len()];
    for c in scene.copies {
        let Some(kind) = scene.models.get(c.kind) else {
            continue;
        };
        let scale = c.scale.abs().max(1e-6);
        let centre = c.position + kind.centre * scale;
        let radius = kind.radius * scale;
        if !frustum.sees_sphere(centre, radius) {
            continue;
        }
        let distance = centre.distance(camera.position);
        let percent = screen_percent(radius, distance, camera.fov_y);
        let Some(level) = lod_level(&kind.levels, percent) else {
            continue;
        };
        let keep = kind.levels.get(level).map_or(100.0, |l| l.0);
        let tris = ((kind.triangles as f64 * keep as f64 / 100.0).round() as u64)
            .max(4)
            .min(kind.triangles);
        model_tris[c.kind] += tris;
        model_seen[c.kind] += 1;
    }
    for (i, kind) in scene.models.iter().enumerate() {
        if model_seen[i] == 0 {
            continue;
        }
        counts.add(
            Measure::Triangles,
            Source {
                what: kind.name.clone(),
                amount: model_tris[i],
                copies: model_seen[i],
                kind: SourceKind::Model(i),
            },
        );
        counts.add(
            Measure::DrawCalls,
            Source {
                what: kind.name.clone(),
                amount: kind.materials.max(1) as u64,
                copies: model_seen[i],
                kind: SourceKind::Model(i),
            },
        );
    }

    // Plants: every copy in view, full detail.
    let mut plants_seen = vec![0u64; scene.plant_kinds.len()];
    for p in scene.plants {
        let Some(kind) = scene.plant_kinds.get(p.kind) else {
            continue;
        };
        let scale = p.scale.abs().max(1e-6);
        if frustum.sees_sphere(p.position + kind.centre * scale, kind.radius * scale) {
            plants_seen[p.kind] += 1;
        }
    }
    for (i, kind) in scene.plant_kinds.iter().enumerate() {
        let seen = plants_seen[i];
        if seen == 0 {
            continue;
        }
        let source = |amount| Source {
            what: kind.name.clone(),
            amount,
            copies: seen,
            kind: SourceKind::Plant(i),
        };
        counts.add(Measure::Plants, source(seen));
        counts.add(Measure::Triangles, source(seen * kind.triangles));
        counts.add(Measure::DrawCalls, source(1));
    }

    for e in scene.extras {
        let source = |amount| Source {
            what: e.what.clone(),
            amount,
            copies: 0,
            kind: SourceKind::Other,
        };
        counts.add(Measure::Triangles, source(e.triangles));
        counts.add(Measure::DrawCalls, source(e.draw_calls));
    }

    for p in scene.pictures {
        counts.add(
            Measure::TextureMemory,
            Source {
                what: p.name.clone(),
                amount: game_bytes(p.width, p.height),
                copies: 0,
                kind: SourceKind::Picture {
                    width: p.width,
                    height: p.height,
                },
            },
        );
    }

    for s in &mut counts.sources {
        s.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.what.cmp(&b.what)));
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::FlyCamera;

    /// A camera at the origin looking down -z, 16:9.
    fn camera() -> Camera {
        let cam = FlyCamera {
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            ..Default::default()
        };
        Camera {
            view_proj: cam.view_projection(16.0 / 9.0),
            position: Vec3::ZERO,
            fov_y: cam.fov_y,
        }
    }

    fn tree(levels: Vec<(f32, f32)>) -> ModelKind {
        ModelKind {
            name: "Pine tree".into(),
            triangles: 1_800,
            centre: Vec3::new(0.0, 4.0, 0.0),
            radius: 4.0,
            materials: 1,
            levels,
            levels_name: "Balanced".into(),
            on_fastest_levels: false,
        }
    }

    fn at(kind: usize, z: f32) -> Copy {
        Copy {
            kind,
            position: Vec3::new(0.0, -4.0, z),
            scale: 1.0,
        }
    }

    #[test]
    fn copies_outside_the_view_are_not_counted() {
        let models = [tree(vec![])];
        let copies = [at(0, -20.0), at(0, 20.0), at(0, -30.0)];
        let scene = Scene {
            models: &models,
            copies: &copies,
            ..Default::default()
        };
        let c = count(&camera(), &scene);
        assert_eq!(c.get(Measure::Triangles), 2 * 1_800);
        assert_eq!(c.sources(Measure::Triangles)[0].copies, 2);
        // One for the sky, one for the tree kind.
        assert_eq!(c.get(Measure::DrawCalls), 2);
    }

    #[test]
    fn detail_level_follows_the_screen_share() {
        // Balanced: full until 50% of the screen, 45% until 20%, 20% until 3%.
        let levels = vec![(100.0, 50.0), (45.0, 20.0), (20.0, 3.0)];
        assert_eq!(lod_level(&levels, 80.0), Some(0));
        assert_eq!(lod_level(&levels, 50.0), Some(0));
        assert_eq!(lod_level(&levels, 30.0), Some(1));
        assert_eq!(lod_level(&levels, 5.0), Some(2));
        assert_eq!(lod_level(&levels, 1.0), None);
        assert_eq!(lod_level(&[], 0.001), Some(usize::MAX));
    }

    #[test]
    fn screen_share_halves_with_twice_the_distance() {
        let fov = 60f32.to_radians();
        let near = screen_percent(1.0, 10.0, fov);
        let far = screen_percent(1.0, 20.0, fov);
        assert!((near / far - 2.0).abs() < 1e-4);
        assert_eq!(screen_percent(5.0, 2.0, fov), 100.0);
    }

    #[test]
    fn faster_detail_levels_lower_the_count() {
        let copies: Vec<Copy> = (1..=40).map(|i| at(0, -10.0 * i as f32)).collect();
        let balanced = [tree(vec![(100.0, 50.0), (45.0, 20.0), (20.0, 3.0)])];
        let far = [tree(vec![
            (100.0, 60.0),
            (30.0, 25.0),
            (10.0, 8.0),
            (4.0, 1.0),
        ])];
        let one = [tree(vec![])];
        let tris = |models: &[ModelKind]| {
            count(
                &camera(),
                &Scene {
                    models,
                    copies: &copies,
                    ..Default::default()
                },
            )
            .get(Measure::Triangles)
        };
        assert!(tris(&far) < tris(&balanced));
        assert!(tris(&balanced) < tris(&one));
        assert_eq!(tris(&one), 40 * 1_800);
    }

    #[test]
    fn draw_calls_one_per_kind_and_material_in_view() {
        let mut rock = tree(vec![]);
        rock.name = "Rock".into();
        rock.materials = 2;
        let models = [tree(vec![]), rock];
        let copies = [at(0, -20.0), at(0, -25.0), at(1, -30.0), at(1, 40.0)];
        let ground = Ground {
            triangles: 10_000,
            chunks: 3,
            layers: 1,
        };
        let c = count(
            &camera(),
            &Scene {
                ground,
                models: &models,
                copies: &copies,
                ..Default::default()
            },
        );
        // Sky 1 + ground 3 x 2 + tree 1 + rock 2.
        assert_eq!(c.get(Measure::DrawCalls), 1 + 6 + 1 + 2);
        assert_eq!(c.sources(Measure::DrawCalls)[0].what, "The ground");
    }

    #[test]
    fn plants_are_counted_by_kind() {
        let kinds = [
            PlantKindInfo {
                name: "Short grass".into(),
                triangles: 12,
                centre: Vec3::new(0.0, 0.2, 0.0),
                radius: 0.3,
            },
            PlantKindInfo {
                name: "Ferns".into(),
                triangles: 40,
                centre: Vec3::new(0.0, 0.5, 0.0),
                radius: 0.6,
            },
        ];
        let plant = |kind, z: f32| Copy {
            kind,
            position: Vec3::new(0.0, 0.0, z),
            scale: 1.0,
        };
        let mut plants: Vec<Copy> = (0..100).map(|i| plant(0, -5.0 - i as f32 * 0.1)).collect();
        plants.extend((0..10).map(|i| plant(1, -5.0 - i as f32)));
        plants.extend((0..50).map(|i| plant(0, 5.0 + i as f32)));
        let c = count(
            &camera(),
            &Scene {
                plant_kinds: &kinds,
                plants: &plants,
                ..Default::default()
            },
        );
        assert_eq!(c.get(Measure::Plants), 110);
        assert_eq!(c.sources(Measure::Plants)[0].what, "Short grass");
        assert_eq!(c.get(Measure::Triangles), 100 * 12 + 10 * 40);
    }

    #[test]
    fn a_4096_picture_is_about_21_mb() {
        let mb = game_bytes(4096, 4096) as f64 / (1024.0 * 1024.0);
        assert!((mb - 21.33).abs() < 0.01, "{mb}");
        let pictures = [
            Picture {
                name: "Small".into(),
                width: 256,
                height: 256,
            },
            Picture {
                name: "Rock wall colour".into(),
                width: 4096,
                height: 4096,
            },
        ];
        let c = count(
            &camera(),
            &Scene {
                pictures: &pictures,
                ..Default::default()
            },
        );
        assert_eq!(
            c.get(Measure::TextureMemory),
            game_bytes(4096, 4096) + game_bytes(256, 256)
        );
        assert_eq!(
            c.sources(Measure::TextureMemory)[0].what,
            "Rock wall colour"
        );
    }
}
