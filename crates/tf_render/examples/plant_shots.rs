//! Renders painted plants under several weathers to PNG files, without a window.
//! Used to check the plant look and to make `docs/foliage.png`.
//!
//! cargo run -p tf_render --example plant_shots --release -- [out_dir]

use tf_core::FlyCamera;
use tf_core::glam::{Vec2, Vec3};
use tf_foliage::{Dab, FoliageCache, FoliageMap, MixPreset, StrokeRecord, paint};
use tf_render::{COLOR_FORMAT, FrameSettings, Precipitation, ViewportRenderer};
use tf_terrain::{Heightmap, PaintLayers, build_mesh};
use tf_weather::{WeatherPreset, WeatherSettings, WeatherState};

const W: u32 = 960;
const H: u32 = 540;

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "plant_shots".into());
    std::fs::create_dir_all(&out).expect("make output folder");

    let mut ground = Heightmap::flat(129, 129, 1.0);
    tf_terrain::add_hills(&mut ground, 1, 12.0);

    let mut map = FoliageMap::default();
    map.ensure_covers(ground.size());
    let mut record = StrokeRecord::default();
    let mut dab = |preset: MixPreset, x: f32, z: f32, r: f32| {
        let d = Dab {
            center: Vec2::new(x, z),
            radius: r,
            mix: preset.mix(),
            remove: false,
            max_slope: 40.0,
            speed: 2.0,
        };
        // Two seconds of brushing fills the mix fully.
        for _ in 0..20 {
            paint(&mut map, &ground, &d, 0.1, &mut record);
        }
    };
    dab(MixPreset::Meadow, 64.0, 60.0, 28.0);
    dab(MixPreset::LongGrass, 40.0, 40.0, 14.0);
    dab(MixPreset::Bushes, 82.0, 42.0, 10.0);
    dab(MixPreset::PineForest, 40.0, 18.0, 14.0);
    dab(MixPreset::LeafyWoodland, 92.0, 20.0, 14.0);

    let mut cache = FoliageCache::default();
    cache.rebuild(&map, &ground);
    let (plants, ranges) = cache.gather();
    println!("{} plants", plants.len());

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("no graphics adapter");
    println!("adapter: {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("no graphics device");

    let mut renderer = ViewportRenderer::new(&device);
    renderer.resize(&device, W, H);
    let mut paint = PaintLayers::for_heightmap(&ground);
    paint.auto_paint(&ground);
    renderer.set_terrain(&device, &build_mesh(&ground, &paint));
    renderer.set_plants(&device, &queue, &plants, &ranges);

    let mut camera = FlyCamera {
        position: Vec3::new(64.0, ground.sample(64.0, 92.0) + 7.0, 92.0),
        pitch: -0.2,
        ..Default::default()
    };
    camera.far = 1000.0;
    let (_, max_h) = ground.range();

    let shots = [
        ("calm", WeatherPreset::Clear, 1.0, 0.0),
        ("storm", WeatherPreset::Storm, 18.0, 1.0),
        ("light_snow", WeatherPreset::LightSnow, 4.0, 1.0),
        ("blizzard", WeatherPreset::Blizzard, 14.0, 1.0),
    ];
    for (name, preset, wind, ground_cover) in shots {
        let mut s = WeatherSettings::default();
        preset.apply(&mut s);
        s.wind_speed = wind;
        if ground_cover > 0.0 {
            // Show the ground as it looks once the weather has settled in.
            s.ground_follows_weather = false;
            s.wetness = if s.rain > 0.0 { 1.0 } else { 0.3 };
            s.snow_cover = if s.snow > 0.0 { 1.0 } else { 0.0 };
        }
        for (frame, seconds) in [(0, 3.0f32), (1, 3.6)] {
            let weather = WeatherState::compute(&s, seconds);
            let frame_settings = FrameSettings {
                view_proj: camera.view_projection(W as f32 / H as f32),
                camera_pos: camera.position,
                weather: weather.uniforms(),
                precipitation: Precipitation::Shown,
                brush: None,
                marker: None,
                plant_preview_removes: false,
                grid_spacing: 0.0,
                max_height: max_h.max(1.0),
                look: Default::default(),
                look_overlay: false,
                fov_y: camera.fov_y,
                picture_height: H,
            };
            renderer.render(&device, &queue, &frame_settings);
            let path = format!("{out}/{name}_{frame}.png");
            save(&device, &queue, &renderer, &path);
            println!("wrote {path}");
        }
    }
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
