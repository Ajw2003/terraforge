//! A picture of the In the scene list with groups, drawn by the real
//! interface code with no window or graphics card: egui's shapes are cut
//! into triangles and filled in on the processor. The 3D view (drawn by the
//! graphics card) comes out empty. For docs and reviews:
//!
//! ```text
//! cargo test -p terraforge scene_groups::picture -- --ignored
//! ```
//!
//! writes `target/scene-groups.png` (or the path in `TF_PICTURE`). The MCP
//! connector's picture_of_editor uses [`render_rgb`].

#[cfg(test)]
use super::Member;
use crate::app::EditorApp;
#[cfg(test)]
use crate::layout::{LayoutState, Mode};
#[cfg(test)]
use crate::left_off::LeftOff;
#[cfg(test)]
use crate::settings::Settings;
#[cfg(test)]
use crate::things::Thing;
use eframe::egui::{self, Color32, epaint};
use std::collections::HashMap;
#[cfg(test)]
use tf_core::glam::Vec3;
#[cfg(test)]
use tf_model::Primitive;
#[cfg(test)]
use tf_terrain::Heightmap;

/// Textures egui has sent, kept up to date with partial updates.
#[derive(Default)]
pub(crate) struct Textures(HashMap<egui::TextureId, egui::ColorImage>);

impl Textures {
    pub(crate) fn apply(&mut self, delta: &egui::TexturesDelta) {
        for (id, deltas) in &delta.set {
            for d in deltas {
                let egui::ImageData::Color(img) = &d.image;
                match d.pos {
                    None => {
                        self.0.insert(*id, (**img).clone());
                    }
                    Some([x0, y0]) => {
                        let Some(t) = self.0.get_mut(id) else {
                            continue;
                        };
                        let [w, h] = img.resolution();
                        let tw = t.resolution()[0];
                        let th = t.resolution()[1];
                        for y in 0..h {
                            for x in 0..w {
                                let (tx, ty) = (x0 + x, y0 + y);
                                if tx < tw && ty < th {
                                    t.pixels_mut()[ty * tw + tx] = img.pixels()[y * w + x];
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn sample(&self, id: egui::TextureId, uv: egui::Pos2) -> [f32; 4] {
        let Some(t) = self.0.get(&id) else {
            return [1.0; 4];
        };
        let [w, h] = t.resolution();
        let x = ((uv.x * w as f32) as usize).min(w - 1);
        let y = ((uv.y * h as f32) as usize).min(h - 1);
        let c = t.pixels()[y * w + x];
        [c.r(), c.g(), c.b(), c.a()].map(|v| v as f32 / 255.0)
    }
}

/// Fill egui's triangles into an RGB picture (premultiplied blending).
fn rasterize(
    prims: &[epaint::ClippedPrimitive],
    tex: &Textures,
    size: [usize; 2],
    ppp: f32,
    background: Color32,
) -> Vec<[f32; 3]> {
    let bg = [background.r(), background.g(), background.b()].map(|v| v as f32 / 255.0);
    let mut px = vec![bg; size[0] * size[1]];
    for p in prims {
        let epaint::Primitive::Mesh(mesh) = &p.primitive else {
            continue; // The 3D view's own drawing needs the graphics card.
        };
        let clip = p.clip_rect;
        let (cx0, cy0) = ((clip.min.x * ppp).max(0.0), (clip.min.y * ppp).max(0.0));
        let (cx1, cy1) = (
            (clip.max.x * ppp).min(size[0] as f32),
            (clip.max.y * ppp).min(size[1] as f32),
        );
        for tri in mesh.indices.chunks_exact(3) {
            let v = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
            let p = v.map(|v| (v.pos.x * ppp, v.pos.y * ppp));
            let area =
                (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
            if area.abs() < 1e-6 {
                continue;
            }
            let x0 = p
                .iter()
                .map(|q| q.0)
                .fold(f32::MAX, f32::min)
                .max(cx0)
                .floor() as i32;
            let x1 = p
                .iter()
                .map(|q| q.0)
                .fold(f32::MIN, f32::max)
                .min(cx1)
                .ceil() as i32;
            let y0 = p
                .iter()
                .map(|q| q.1)
                .fold(f32::MAX, f32::min)
                .max(cy0)
                .floor() as i32;
            let y1 = p
                .iter()
                .map(|q| q.1)
                .fold(f32::MIN, f32::max)
                .min(cy1)
                .ceil() as i32;
            for y in y0.max(0)..y1.min(size[1] as i32) {
                for x in x0.max(0)..x1.min(size[0] as i32) {
                    let (sx, sy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w = |a: (f32, f32), b: (f32, f32)| {
                        ((b.0 - a.0) * (sy - a.1) - (sx - a.0) * (b.1 - a.1)) / area
                    };
                    let (w0, w1, w2) = (w(p[1], p[2]), w(p[2], p[0]), w(p[0], p[1]));
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let mix = |f: &dyn Fn(&epaint::Vertex) -> f32| {
                        f(&v[0]) * w0 + f(&v[1]) * w1 + f(&v[2]) * w2
                    };
                    let uv = egui::pos2(mix(&|v| v.uv.x), mix(&|v| v.uv.y));
                    let t = tex.sample(mesh.texture_id, uv);
                    let c = [
                        mix(&|v| v.color.r() as f32),
                        mix(&|v| v.color.g() as f32),
                        mix(&|v| v.color.b() as f32),
                        mix(&|v| v.color.a() as f32),
                    ]
                    .map(|c| c / 255.0);
                    let src = [c[0] * t[0], c[1] * t[1], c[2] * t[2], c[3] * t[3]];
                    let d = &mut px[y as usize * size[0] + x as usize];
                    for k in 0..3 {
                        d[k] = src[k] + d[k] * (1.0 - src[3]);
                    }
                }
            }
        }
    }
    px
}

#[cfg(test)]
/// A scene like the owner's: 14 balls, ten in "Balls" (four of them in
/// "Back row"), a hidden group of trees and a sound, and a loose tower.
fn scene(dir: &std::path::Path) -> EditorApp {
    let mut a = EditorApp::start(
        dir.to_path_buf(),
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    );
    a.set_mode(Mode::Model);
    a.terrain = Heightmap::flat(129, 129, 1.0);
    let ball = Primitive::presets()
        .into_iter()
        .find(|(n, _)| *n == "Ball (even triangles)")
        .unwrap();
    let mut ids = Vec::new();
    for i in 0..14 {
        a.add_shape(ball.0, ball.1);
        let id = a.models.doc.active.unwrap();
        a.models.doc.list.get_mut(id).unwrap().transform.translation = Vec3::new(
            60.0 + (i % 4) as f32 * 2.0,
            1.0,
            60.0 + (i / 4) as f32 * 2.0,
        );
        ids.push(id);
    }
    a.add_shape("Tower", Primitive::presets()[0].1);
    let pick = |a: &mut EditorApp, ids: &[u64]| {
        a.pick_thing(Some(Thing::Model(ids[0])), false, false);
        for id in &ids[1..] {
            a.pick_thing(Some(Thing::Model(*id)), true, false);
        }
    };
    pick(&mut a, &ids[8..12]);
    a.group_picked();
    let back = a.models.doc.picked_group.unwrap();
    a.rename_group(back, "Back row");
    pick(&mut a, &ids[..8]);
    a.group_picked();
    let balls = a.models.doc.picked_group.unwrap();
    a.rename_group(balls, "Balls");
    a.move_group_rows(&[Member::Group(back)], super::Target::Into(balls));
    let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
    let trees: Vec<u64> = (0..4)
        .map(|i| {
            a.scatter.placements.extend([tf_scatter::Instance {
                id: 0,
                object: pine,
                x: 40.0 + i as f32 * 3.0,
                z: 40.0,
                sink: 0.0,
                yaw: 0.0,
                follow_slope: 0.0,
                scale: 1.0,
            }])[0]
        })
        .collect();
    a.pick_thing(Some(Thing::Object(trees[0])), false, false);
    for t in &trees[1..] {
        a.pick_thing(Some(Thing::Object(*t)), true, false);
    }
    a.group_picked();
    let rocks = a.models.doc.picked_group.unwrap();
    a.rename_group(rocks, "Trees by the lake");
    a.set_group_shown(rocks, false);
    a.models.groups_view.shut.insert(rocks);
    a.pick_group(balls, false);
    a.tool = crate::app::Tool::Move;
    a
}

#[test]
#[ignore = "writes a picture; run by hand"]
fn picture() {
    let dir = std::env::temp_dir().join(format!("tf_groups_picture_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = scene(&dir);
    let path = std::env::var_os("TF_PICTURE").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scene-groups.png"),
        std::path::PathBuf::from,
    );
    draw(&mut app, &path);
}

/// The same scene with eyes shut and several rows picked by Ctrl+click:
/// `target/scene-list-eyes.png` (or the path in `TF_PICTURE`).
#[test]
#[ignore = "writes a picture; run by hand"]
fn picture_eyes() {
    use super::{Click, Member};
    let dir = std::env::temp_dir().join(format!("tf_eyes_picture_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = scene(&dir);
    // Open the trees and show them, then hide one tree and one ball on their own.
    let groups = app.models.doc.groups.clone();
    let trees = *groups.top.last().unwrap();
    app.models.groups_view.shut.remove(&trees);
    app.set_group_shown(trees, true);
    let tree = groups.get(trees).unwrap().members[1];
    app.set_thing_shown(super::app::thing_of(tree).unwrap(), false);
    let balls: Vec<u64> = app.models.doc.list.models.iter().map(|m| m.id).collect();
    app.set_thing_shown(Thing::Model(balls[2]), false);
    // Pick three balls with Ctrl+click.
    app.pick_row(Member::Model(balls[0]), Click::Only);
    app.pick_row(Member::Model(balls[3]), Click::Toggle);
    app.pick_row(Member::Model(balls[5]), Click::Toggle);
    let path = std::env::var_os("TF_PICTURE").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/scene-list-eyes.png")
        },
        std::path::PathBuf::from,
    );
    draw(&mut app, &path);
}

/// The player picked, its Inspector showing how it moves:
/// `target/player-inspector.png` (or the path in `TF_PICTURE`).
#[test]
#[ignore = "writes a picture; run by hand"]
fn picture_player() {
    let dir = std::env::temp_dir().join(format!("tf_player_picture_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = scene(&dir);
    tf_logic::player_code::add_to(&mut app.logic.behaviours);
    app.pick_thing(Some(Thing::Character), false, false);
    let path = std::env::var_os("TF_PICTURE").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/player-inspector.png")
        },
        std::path::PathBuf::from,
    );
    draw_sized(&mut app, &path, egui::vec2(1600.0, 1150.0));
}

#[cfg(test)]
pub(crate) fn draw(app: &mut EditorApp, path: &std::path::Path) {
    draw_sized(app, path, egui::vec2(1600.0, 900.0));
}

#[cfg(test)]
pub(crate) fn draw_sized(app: &mut EditorApp, path: &std::path::Path, screen: egui::Vec2) {
    render_rgb(app, screen).save(path).unwrap();
    println!("wrote {}", path.display());
}

/// The whole editor window as a picture, drawn on the processor. The 3D
/// view comes out empty.
pub(crate) fn render_rgb(app: &mut EditorApp, screen: egui::Vec2) -> image::RgbImage {
    let ctx = egui::Context::default();
    let mut frame = eframe::Frame::_new_kittest();
    let mut tex = Textures::default();
    let mut last = None;
    for i in 0..4 {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
            time: Some(i as f64 / 60.0),
            predicted_dt: 1.0 / 60.0,
            focused: true,
            ..Default::default()
        };
        eframe::App::raw_input_hook(app, &ctx, &mut input);
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        tex.apply(&out.textures_delta);
        out.textures_delta.clear();
        last = Some(out);
    }
    let out = last.unwrap();
    let img = to_image(&ctx, out.shapes, out.pixels_per_point, &tex, screen);
    img.save(path).unwrap();
    println!("wrote {}", path.display());
}

/// One frame's drawing as an RGB picture of the whole `screen`, made on the
/// CPU. The 3D view's own drawing needs the graphics card, so it is black.
pub(crate) fn to_image(
    ctx: &egui::Context,
    shapes: Vec<epaint::ClippedShape>,
    ppp: f32,
    tex: &Textures,
    screen: egui::Vec2,
) -> image::RgbImage {
    let prims = ctx.tessellate(shapes, ppp);
    let size = [(screen.x * ppp) as usize, (screen.y * ppp) as usize];
    let bg = Color32::from_rgb(0x1E, 0x21, 0x26);
    let px = rasterize(&prims, tex, size, ppp, bg);
    let mut img = image::RgbImage::new(size[0] as u32, size[1] as u32);
    for (i, p) in px.iter().enumerate() {
        let c = p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        img.put_pixel((i % size[0]) as u32, (i / size[0]) as u32, image::Rgb(c));
    }
    img
}
