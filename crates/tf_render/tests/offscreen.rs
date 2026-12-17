//! Offscreen renders on a real (or software) graphics card. Skipped, with a
//! note, when the machine has none.

use tf_core::glam::{Mat4, Vec3};
use tf_render::{DrawParts, FrameSettings, InstanceData, Precipitation, ViewportRenderer};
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
