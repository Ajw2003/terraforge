//! Offscreen renders on a real (or software) graphics card. Skipped, with a
//! note, when the machine has none.

use tf_core::glam::{Mat4, Vec3};
use tf_render::{
    DrawParts, FrameSettings, InstanceData, PaintedMaps, PaintedVertex, Precipitation,
    ViewportRenderer,
};
use tf_weather::{WeatherSettings, WeatherState};

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

fn frame(view_proj: Mat4, eye: Vec3) -> FrameSettings {
    FrameSettings {
        view_proj,
        camera_pos: eye,
        weather: WeatherState::compute(&WeatherSettings::default(), 0.0).uniforms(),
        precipitation: Precipitation::Hidden,
        brush: None,
        marker: None,
        plant_preview_removes: false,
        grid_spacing: 0.0,
        max_height: 1.0,
        look: Default::default(),
        look_overlay: false,
        fov_y: 30f32.to_radians(),
        picture_height: 0,
    }
}

fn alpha(img: &tf_render::OffscreenImage, x: u32, y: u32) -> u8 {
    img.rgba[((y * img.width + x) * 4 + 3) as usize]
}

#[test]
fn object_on_see_through_background_and_view_untouched() {
    let Some((device, queue)) = gpu() else {
        eprintln!("No graphics adapter: offscreen render test skipped.");
        return;
    };
    let mut r = ViewportRenderer::new(&device);
    r.resize(&device, 32, 32);
    let rock = tf_assets::builtin::all()
        .into_iter()
        .find(|b| b.key == "boulder")
        .or_else(|| tf_assets::builtin::all().into_iter().next())
        .expect("a built-in object");
    r.set_object_mesh(&device, 0, &rock.mesh);
    let (lo, hi) = rock.mesh.bounds();
    let center = (lo + hi) * 0.5;
    let radius = (hi - lo).length() * 0.5;
    let eye = center + Vec3::new(0.0, 0.0, radius * 4.0);
    let view = Mat4::look_at_rh(eye, center, Vec3::Y);
    let proj = Mat4::perspective_rh(30f32.to_radians(), 1.0, 0.01, radius * 10.0);
    let f = frame(proj * view, eye);
    let batches = vec![(0u32, vec![InstanceData::new(Mat4::IDENTITY, [0.0; 4])])];

    let subject = DrawParts {
        sky: false,
        ..DrawParts::NONE
    };
    let img = r
        .render_offscreen(&device, &queue, &f, (64, 48), subject, Some(&batches))
        .expect("render");
    assert_eq!(
        (img.width, img.height, img.rgba.len()),
        (64, 48, 64 * 48 * 4)
    );
    assert_eq!(alpha(&img, 0, 0), 0, "corner should be see-through");
    assert_eq!(
        alpha(&img, 32, 24),
        255,
        "the object should be in the middle"
    );

    // With the sky the whole picture is solid.
    let sky = DrawParts {
        sky: true,
        ..subject
    };
    let img = r
        .render_offscreen(&device, &queue, &f, (64, 48), sky, Some(&batches))
        .expect("render");
    assert!(img.rgba.chunks(4).all(|p| p[3] == 255));

    // Too big is refused with a plain reason.
    let max = ViewportRenderer::max_picture_side(&device);
    let err = r
        .render_offscreen(&device, &queue, &f, (max + 1, 8), sky, None)
        .unwrap_err();
    assert!(err.contains("too big"), "{err}");

    // The view's own image is still its own size.
    let view_tex = r.color_texture().expect("view image");
    assert_eq!((view_tex.width(), view_tex.height()), (32, 32));
    r.release_offscreen();
}

#[test]
fn painted_model_shows_its_base_colour() {
    let Some((device, queue)) = gpu() else {
        eprintln!("No graphics adapter: painted model render test skipped.");
        return;
    };
    let mut r = ViewportRenderer::new(&device);
    r.resize(&device, 32, 32);
    // A 2 m square facing the camera, painted plain red.
    let size = 4u32;
    let n = (size * size) as usize;
    let red: Vec<u8> = [220, 20, 20, 255].repeat(n);
    let orm: Vec<u8> = [255, 150, 0, 255].repeat(n);
    let flat: Vec<u8> = [128, 128, 255, 255].repeat(n);
    let dark: Vec<u8> = [0, 0, 0, 255].repeat(n);
    let maps = PaintedMaps {
        size,
        base: &red,
        orm: &orm,
        normal: &flat,
        glow: &dark,
    };
    r.set_painted_maps(&device, &queue, 1, &maps, None);
    let corner = |x: f32, y: f32| PaintedVertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [(x + 1.0) * 0.5, (y + 1.0) * 0.5],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let v = [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    r.set_painted_mesh(&device, 1, &v, &[0, 1, 2, 0, 2, 3]);
    assert!(r.has_painted(1));
    let eye = Vec3::new(0.0, 0.0, 4.0);
    let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let proj = Mat4::perspective_rh(40f32.to_radians(), 1.0, 0.01, 50.0);
    let parts = DrawParts {
        objects: true,
        ..DrawParts::NONE
    };
    let img = r
        .render_offscreen(
            &device,
            &queue,
            &frame(proj * view, eye),
            (32, 32),
            parts,
            None,
        )
        .expect("render");
    let at = ((16 * 32 + 16) * 4) as usize;
    let px = &img.rgba[at..at + 4];
    assert_eq!(px[3], 255, "the painted square should be in the middle");
    assert!(
        px[0] > px[1] + 40 && px[0] > px[2] + 40,
        "should look red: {px:?}"
    );
    r.retain_painted(|_| false);
    assert!(!r.has_painted(1));
}

#[test]
fn chunked_terrain_matches_single_mesh() {
    let Some((device, queue)) = gpu() else {
        eprintln!("No graphics adapter: chunked terrain render test skipped.");
        return;
    };
    let mut hm = tf_terrain::Heightmap::flat(129, 129, 1.0);
    tf_terrain::add_hills(&mut hm, 3, 20.0);
    let paint = tf_terrain::PaintLayers::for_heightmap(&hm);
    let eye = Vec3::new(64.0, 60.0, 180.0);
    let view = Mat4::look_at_rh(eye, Vec3::new(64.0, 0.0, 64.0), Vec3::Y);
    let proj = Mat4::perspective_rh(50f32.to_radians(), 1.0, 0.1, 1000.0);
    let f = frame(proj * view, eye);
    let parts = DrawParts {
        sky: true,
        terrain: true,
        ..DrawParts::NONE
    };
    let mut r = ViewportRenderer::new(&device);
    r.set_terrain(&device, &tf_terrain::build_mesh(&hm, &paint));
    let whole = r
        .render_offscreen(&device, &queue, &f, (96, 96), parts, None)
        .expect("render");

    let grid = tf_terrain::ChunkGrid::for_heightmap(&hm);
    r.reset_terrain_chunks(grid.count());
    for i in 0..grid.count() {
        let mesh = tf_terrain::build_chunk_mesh(&hm, &paint, &grid, i, 1, None);
        let bounds = tf_terrain::chunk_bounds(&hm, &grid, i);
        r.upload_terrain_chunk(&device, &queue, i, &mesh, &bounds);
    }
    let chunked = r
        .render_offscreen(&device, &queue, &f, (96, 96), parts, None)
        .expect("render");
    assert!(
        whole.rgba == chunked.rgba,
        "chunked terrain looks different from one mesh"
    );
}
