//! Renders the Unity test project's scene (`unity/TestProject`) in TerraForge, the same pictures
//! its "TerraForge > Run water and look check" saves: one per look, then Ink on paper with the
//! ink water. Same ground, water, weather, camera and picture size, so the Unity pictures can be
//! compared with these. The ground is drawn plain, in the test project's ground colour.
//!
//! cargo run -p tf_render --example unity_reference --release -- [out_dir]
//! (Without a graphics card, Mesa's lavapipe works: `apt install mesa-vulkan-drivers`.)

use tf_assets::{MeshData, ObjectVertex};
use tf_core::FlyCamera;
use tf_core::glam::{Mat4, Vec2, Vec3};
use tf_look::LookPreset;
use tf_render::{COLOR_FORMAT, FrameSettings, InstanceData, Precipitation, ViewportRenderer};
use tf_terrain::Heightmap;
use tf_water::gpu::{BodyUniforms, Conditions};
use tf_water::test_scene::{GROUND_COLOR, scene};
use tf_water::{Ripples, WaterDoc, WaterWeather, build_mesh, waves};
use tf_weather::{WeatherSettings, WeatherState};

// The size WaterLookCheck.cs renders at.
const W: u32 = 1280;
const H: u32 = 720;

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "unity_reference".into());
    std::fs::create_dir_all(&out).expect("make output folder");

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("no graphics adapter");
    println!("adapter: {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("no graphics device");

    let mut renderer = ViewportRenderer::new(&device);
    renderer.resize(&device, W, H);

    // TerraForgeWeather in the test scene: default settings, held still at clock 0.
    let weather = WeatherState::compute(&WeatherSettings::default(), 0.0);
    let water_weather = WaterWeather {
        wind_dir: weather.wind_dir,
        wind_speed: weather.wind_speed,
        gusts: weather.gusts,
        rain: weather.rain,
        seconds: weather.seconds,
    };

    let (doc, ground) = scene(false);
    let (ink_doc, _) = scene(true);
    renderer.set_object_mesh(&device, 0, &ground_mesh(&ground));
    renderer.set_objects(
        &device,
        &queue,
        &[(0, vec![InstanceData::new(Mat4::IDENTITY, [1.0; 4])])],
    );
    renderer
        .water
        .set_conditions(Conditions::new(&Ripples::default(), 0.0, true));

    let camera = unity_camera(&ground);
    let (_, max_h) = ground.range();
    let mut shots: Vec<(String, LookPreset, &WaterDoc)> = LookPreset::ALL
        .iter()
        .enumerate()
        .map(|(i, p)| (format!("{}-{p:?}", i + 1), *p, &doc))
        .collect();
    shots.push((
        format!("{}-InkOnPaper-ink-water", shots.len() + 1),
        LookPreset::InkOnPaper,
        &ink_doc,
    ));

    for (name, preset, water) in shots {
        set_water(
            &mut renderer,
            &device,
            &queue,
            water,
            &ground,
            &water_weather,
        );
        let look = preset.settings();
        let frame_settings = FrameSettings {
            view_proj: camera.view_projection(W as f32 / H as f32),
            camera_pos: camera.position,
            weather: weather.uniforms(),
            precipitation: Precipitation::Hidden,
            brush: None,
            marker: None,
            plant_preview_removes: false,
            grid_spacing: 0.0,
            max_height: max_h.max(1.0),
            look: look.uniforms(H),
            look_overlay: look.needs_overlay(),
            fov_y: camera.fov_y,
            picture_height: H,
        };
        renderer.render(&device, &queue, &frame_settings);
        let path = format!("{out}/{name}.png");
        save(&device, &queue, &renderer, &path);
        println!("wrote {path}");
    }
}

/// The camera WaterLookCheck.cs places, in TerraForge space (Unity's x is mirrored):
/// above the river bank, looking over the river to the lake, 50 degrees high.
fn unity_camera(ground: &Heightmap) -> FlyCamera {
    let size = (ground.width() - 1) as f32 * ground.spacing();
    let (min_h, _) = ground.range();
    let centre = Vec3::new(size * 0.5, min_h, size * 0.5);
    let position = centre + Vec3::new(-size * 0.05, size * 0.38, -size * 0.62);
    let target = centre + Vec3::new(0.0, 0.0, size * 0.08);
    let d = (target - position).normalize();
    FlyCamera {
        position,
        yaw: (-d.x).atan2(-d.z),
        pitch: d.y.asin(),
        fov_y: 50f32.to_radians(),
        near: 0.1,
        far: 500.0,
        ..Default::default()
    }
}

/// The ground as one plain object, like the test project's ground mesh.
fn ground_mesh(hm: &Heightmap) -> MeshData {
    let (w, d) = (hm.width(), hm.depth());
    let s = hm.spacing();
    let h = |x: usize, z: usize| hm.get(x.min(w - 1), z.min(d - 1));
    let mut vertices = Vec::with_capacity(w * d);
    for z in 0..d {
        for x in 0..w {
            let dx = h(x + 1, z) - h(x.saturating_sub(1), z);
            let dz = h(x, z + 1) - h(x, z.saturating_sub(1));
            let normal = Vec3::new(-dx, 2.0 * s, -dz).normalize();
            vertices.push(ObjectVertex {
                position: [x as f32 * s, h(x, z), z as f32 * s],
                normal: normal.to_array(),
                color: GROUND_COLOR,
            });
        }
    }
    let mut indices = Vec::new();
    for z in 0..d - 1 {
        for x in 0..w - 1 {
            let a = (z * w + x) as u32;
            let (b, c) = (a + 1, a + w as u32);
            // Counter-clockwise from above.
            indices.extend_from_slice(&[a, c, b, b, c, c + 1]);
        }
    }
    MeshData { vertices, indices }
}

fn set_water(
    renderer: &mut ViewportRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    doc: &WaterDoc,
    ground: &Heightmap,
    weather: &WaterWeather,
) {
    let mut meshes = Vec::new();
    let mut looks = Vec::new();
    for body in &doc.bodies {
        let mesh = build_mesh(body, ground).expect("water mesh");
        let flow = if body.is_river() { Vec2::X } else { Vec2::ZERO };
        looks.push(BodyUniforms::new(
            &body.look,
            &waves(&body.look, weather, flow),
        ));
        meshes.push(mesh);
    }
    let pairs: Vec<_> = meshes.iter().zip(looks.iter().copied()).collect();
    renderer.water.set_bodies(device, &pairs);
    renderer.water.set_looks(queue, &looks);
}

fn save(device: &wgpu::Device, queue: &wgpu::Queue, r: &ViewportRenderer, path: &str) {
    assert_eq!(COLOR_FORMAT, wgpu::TextureFormat::Rgba8UnormSrgb);
    let texture = r.color_texture().expect("render target");
    let row = (W * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * H) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(H),
            },
        },
        wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("read back image"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("wait for GPU");
    let data = slice.get_mapped_range().expect("map image");
    let mut pixels = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        let start = (y * row) as usize;
        pixels.extend_from_slice(&data[start..start + (W * 4) as usize]);
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(file, W, H);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&pixels))
        .expect("write png");
}
