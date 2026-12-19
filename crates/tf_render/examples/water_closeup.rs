//! Pictures of a big lake from far and from close to the surface, in a few weathers, to check
//! the water for repeating patterns, seams and sparkles. Same set-up as `unity_reference`.
//!
//! cargo run -p tf_render --example water_closeup --release -- [out_dir]
//! (Without a graphics card, Mesa's lavapipe works: `apt install mesa-vulkan-drivers`.)
//!
//! Settings, all optional: `CLOCK=<seconds>` the weather clock (try 2000000 to check the waves
//! hold together after a long time), `SPACING=<m>` the terrain's point spacing, `FLAT=<m>` a flat
//! lake bed this far under the water, `LEVEL=<m>` the water level, `GRID=<m>` the terrain grid,
//! `CHUNKS=1` draw the ground in chunks as the editor does for big terrains, `TWO_LAKES=<m>` a
//! second lake this much higher, `ALL_LOOKS=1` every look, not only Natural.

use tf_core::FlyCamera;
use tf_core::glam::{Vec2, Vec3};
use tf_look::LookPreset;
use tf_render::{COLOR_FORMAT, FrameSettings, Precipitation, ViewportRenderer};
use tf_terrain::Heightmap;
use tf_water::gpu::{BodyUniforms, Conditions};
use tf_water::{Lake, Ripples, WaterBody, WaterShape, WaterWeather, build_mesh, preset, waves};
use tf_weather::{WeatherSettings, WeatherState};

const W: u32 = 1280;
const H: u32 = 720;

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "water_closeup".into());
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

    let ground = ground();
    let paint = tf_terrain::PaintLayers::for_heightmap(&ground);
    renderer.set_terrain(&device, &tf_terrain::build_mesh(&ground, &paint));
    renderer
        .water
        .set_conditions(Conditions::new(&Ripples::default(), 0.0, true));

    // Low evening sun, as in the pictures that showed the problem.
    let weathers = [
        ("calm", 2.0, 0.0),
        ("windy", 9.0, 0.0),
        ("rain", 4.0, 0.8),
        ("storm", 16.0, 0.0),
    ];
    let cameras = [
        // From high up over the lake, looking along it.
        (
            "wide",
            Vec3::new(150.0, 32.0, 40.0),
            Vec3::new(150.0, 0.0, 140.0),
        ),
        // A few metres above the water.
        (
            "close",
            Vec3::new(166.0, 11.0, 100.0),
            Vec3::new(168.0, 6.0, 115.0),
        ),
        // Just above the surface, looking down at it.
        (
            "surface",
            Vec3::new(166.0, 7.5, 100.0),
            Vec3::new(167.0, 6.0, 104.0),
        ),
    ];
    for (wname, wind, rain) in weathers {
        let settings = WeatherSettings {
            time_of_day: 17.0,
            wind_speed: wind,
            rain,
            fog: 0.02,
            ..Default::default()
        };
        let weather = WeatherState::compute(
            &settings,
            std::env::var("CLOCK")
                .ok()
                .and_then(|g| g.parse().ok())
                .unwrap_or(3.0),
        );
        let water_weather = WaterWeather {
            wind_dir: weather.wind_dir,
            wind_speed: weather.wind_speed,
            gusts: weather.gusts,
            rain: weather.rain,
            seconds: weather.seconds,
        };
        let body = WaterBody {
            id: 1,
            name: "Lake".into(),
            shape: WaterShape::Lake(Lake {
                level: std::env::var("LEVEL")
                    .ok()
                    .and_then(|g| g.parse().ok())
                    .unwrap_or(6.0),
                seed: Vec2::new(150.0, 150.0),
            }),
            look: preset("Calm lake").expect("preset").look(),
        };
        let mut bodies = vec![body.clone()];
        // TWO_LAKES=d: a second lake d metres higher in the same basin.
        if let Some(d) = std::env::var("TWO_LAKES")
            .ok()
            .and_then(|g| g.parse::<f32>().ok())
        {
            let mut b = body.clone();
            if let WaterShape::Lake(l) = &mut b.shape {
                l.level += d;
            }
            bodies.push(b);
        }
        let meshes: Vec<_> = bodies
            .iter()
            .map(|b| build_mesh(b, &ground).expect("water mesh"))
            .collect();
        let looks: Vec<_> = bodies
            .iter()
            .map(|b| BodyUniforms::new(&b.look, &waves(&b.look, &water_weather, Vec2::ZERO)))
            .collect();
        let pairs: Vec<_> = meshes.iter().zip(looks.iter().copied()).collect();
        renderer.water.set_bodies(&device, &pairs);
        renderer.water.set_looks(&queue, &looks);
        let (_, max_h) = ground.range();
        let looks: Vec<LookPreset> = if std::env::var_os("ALL_LOOKS").is_some() {
            LookPreset::ALL.to_vec()
        } else {
            vec![LookPreset::ALL[0]]
        };
        for (cname, position, target) in cameras {
            for preset in &looks {
                let d = (target - position).normalize();
                let camera = FlyCamera {
                    position,
                    yaw: (-d.x).atan2(-d.z),
                    pitch: d.y.asin(),
                    fov_y: 60f32.to_radians(),
                    near: 0.1,
                    far: 1000.0,
                    ..Default::default()
                };
                if std::env::var_os("CHUNKS").is_some() {
                    // As the editor draws big terrains: chunks, with fewer points far away.
                    let grid = tf_terrain::ChunkGrid::for_heightmap(&ground);
                    renderer.reset_terrain_chunks(grid.count());
                    let view = tf_terrain::LodView {
                        camera_pos: position,
                        fov_y: 60f32.to_radians(),
                        picture_height: H,
                    };
                    for i in 0..grid.count() {
                        let bounds = tf_terrain::chunk_bounds(&ground, &grid, i);
                        let step =
                            tf_terrain::choose_step(&grid, &bounds, ground.spacing(), &view, None);
                        let mesh =
                            tf_terrain::build_chunk_mesh(&ground, &paint, &grid, i, step, None);
                        renderer.upload_terrain_chunk(&device, &queue, i, &mesh, &bounds);
                    }
                }
                let look = preset.settings();
                let frame_settings = FrameSettings {
                    view_proj: camera.view_projection(W as f32 / H as f32),
                    camera_pos: camera.position,
                    weather: weather.uniforms(),
                    precipitation: Precipitation::Hidden,
                    brush: None,
                    marker: None,
                    plant_preview_removes: false,
                    grid_spacing: std::env::var("GRID")
                        .ok()
                        .and_then(|g| g.parse().ok())
                        .unwrap_or(0.0),
                    max_height: max_h.max(1.0),
                    look: look.uniforms(H),
                    look_overlay: look.needs_overlay(),
                    fov_y: camera.fov_y,
                    picture_height: H,
                };
                renderer.render(&device, &queue, &frame_settings);
                let path = format!("{out}/{cname}-{wname}-{preset:?}.png");
                save(&device, &queue, &renderer, &path);
                println!("wrote {path}");
            }
        }
    }
}

/// 300 m square, 1 m apart, with a long lake about 6 m deep in the middle.
fn ground() -> Heightmap {
    let sp: f32 = std::env::var("SPACING")
        .ok()
        .and_then(|g| g.parse().ok())
        .unwrap_or(1.0);
    let n = (300.0 / sp) as usize + 1;
    let mut hm = Heightmap::flat(n, n, sp);
    for z in 0..n {
        for x in 0..n {
            let (fx, fz) = (x as f32 * sp, z as f32 * sp);
            let shore = 8.0 + 3.0 * (fz * 0.05).sin() + 2.0 * (fz * 0.13 + 1.0).sin();
            let across = ((fx - 150.0 - 20.0 * (fz * 0.02).sin()).abs()
                / (60.0 + 10.0 * (fz * 0.04).cos()))
            .min(1.5);
            let h = shore - 8.0 * (1.0 - across * across).max(-1.0) + 0.05 * (fx * 0.3).sin();
            // FLAT=y: the lake bed is flat, y metres under the default water level.
            let h = match std::env::var("FLAT")
                .ok()
                .and_then(|g| g.parse::<f32>().ok())
            {
                Some(d) => h.max(6.0 - d),
                None => h,
            };
            hm.set(x, z, h);
        }
    }
    hm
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
