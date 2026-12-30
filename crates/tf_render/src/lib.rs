//! Draws the 3D viewport into an offscreen texture. The editor shows that
//! texture as an image, so the same code can later render frames for
//! cinematics export without a window.

use bytemuck::{Pod, Zeroable};
use tf_assets::{MeshData, ObjectVertex};
use tf_core::glam::{Mat4, Vec3, Vec4};
use tf_foliage::{FoliageInstance, FoliageVertex, KindRanges, PlantKind};
use tf_look::LookUniforms;
use tf_terrain::{ChunkBounds, TerrainMesh, TerrainVertex};
use tf_weather::WeatherUniforms;
use wgpu::util::DeviceExt;

mod materials;
pub use materials::{MaterialMeshVertex, object_material_shader};
pub use tf_material::SceneMaterial;
pub use wgpu;

mod painted;
pub use painted::{PaintedMaps, PaintedVertex, painted_shader};

mod frustum;
mod offscreen;
mod stats;
mod water;
pub use frustum::Frustum;
pub use offscreen::{DrawParts, OffscreenImage};
pub use stats::Drawn;
pub use water::{WaterFrameUniforms, WaterRenderer};

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// How the editor shows the colour texture: same bytes, no sRGB decoding,
/// so the viewport matches rendered movies and saved images.
const SHOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SCENE_SHADER: &str = concat!(
    include_str!("shaders/scene.wgsl"),
    include_str!("shaders/objects.wgsl")
);
const FOLIAGE_SHADER: &str = include_str!("shaders/foliage.wgsl");

/// Most rain drops and snowflakes drawn at full rain or snow.
pub const MAX_RAIN_DROPS: u32 = 12_000;
pub const MAX_SNOWFLAKES: u32 = 8_000;

/// The scene, object and plant shaders with the shared weather, look and
/// sway code in front.
fn shader_source() -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        tf_weather::WGSL,
        tf_look::STYLISE_WGSL,
        tf_look::LOOK_STRUCT_WGSL,
        "@group(0) @binding(2) var<uniform> look: Look;",
        tf_look::SCENE_WGSL,
        SCENE_SHADER,
        tf_foliage::SWAY_WGSL,
        FOLIAGE_SHADER
    )
}

/// Everything the shader needs for one frame. Matches `Scene` in scene.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    pub brush: [f32; 4],
    pub misc: [f32; 4],
    pub marker: [f32; 4],
}

/// Plain settings the editor fills in; turned into [`SceneUniforms`].
#[derive(Clone, Copy, Debug)]
pub struct FrameSettings {
    pub view_proj: Mat4,
    pub camera_pos: Vec3,
    /// Sky, light, fog, wind, rain and snow, from `WeatherState::uniforms`.
    pub weather: WeatherUniforms,
    /// How rain and snow are drawn in the view.
    pub precipitation: Precipitation,
    /// (x, z, radius) of the brush outline, or None to hide it.
    pub brush: Option<(f32, f32, f32)>,
    /// (x, z, radius) of a second, fixed ring, such as where a ramp
    /// starts. None hides it.
    pub marker: Option<(f32, f32, f32)>,
    /// The plant preview shows plants that will be removed (amber), not added (blue).
    pub plant_preview_removes: bool,
    /// World units between grid lines; 0 hides the grid.
    pub grid_spacing: f32,
    pub max_height: f32,
    /// The scene look (light bands, colours, lines, paper), from
    /// `LookSettings::uniforms`. All zero draws the scene as it is.
    pub look: LookUniforms,
    /// Draw the look's lines, hatching and paper over the picture
    /// (`LookSettings::needs_overlay`).
    pub look_overlay: bool,
    /// Vertical field of view of the drawing camera, radians. Used by the
    /// editor to choose terrain detail; the renderer does not read it.
    pub fov_y: f32,
    /// Height in pixels of the picture this frame is drawn into. 0 = not
    /// known (terrain detail then stays full). The renderer does not read it.
    pub picture_height: u32,
}

impl From<&FrameSettings> for SceneUniforms {
    fn from(f: &FrameSettings) -> Self {
        let ring = |r: Option<(f32, f32, f32)>| match r {
            Some((x, z, r)) => [x, z, r, 1.0],
            None => [0.0; 4],
        };
        Self {
            view_proj: f.view_proj.to_cols_array_2d(),
            inv_view_proj: f.view_proj.inverse().to_cols_array_2d(),
            camera_pos: f.camera_pos.extend(1.0).to_array(),
            brush: ring(f.brush),
            marker: ring(f.marker),
            misc: Vec4::new(
                f.grid_spacing,
                f.max_height,
                if f.plant_preview_removes { 1.0 } else { 0.0 },
                0.0,
            )
            .to_array(),
        }
    }
}

/// Whether falling rain and snow are drawn in the view. The weather itself
/// (wet ground, fog, dark sky) shows either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Precipitation {
    #[default]
    Shown,
    Hidden,
}

impl FrameSettings {
    /// Number of rain drops and snowflakes to draw.
    pub fn precipitation_counts(&self) -> (u32, u32) {
        if self.precipitation == Precipitation::Hidden {
            return (0, 0);
        }
        let [rain, snow, ..] = self.weather.precip;
        (
            (rain.clamp(0.0, 1.0) * MAX_RAIN_DROPS as f32) as u32,
            (snow.clamp(0.0, 1.0) * MAX_SNOWFLAKES as f32) as u32,
        )
    }
}

/// One placed object as the GPU sees it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct InstanceData {
    /// Model matrix, column by column.
    pub model: [[f32; 4]; 4],
    /// Preview colour (rgb, linear) and opacity (a). On solid objects, an a
    /// above 0 multiplies their colours by rgb, as Set colour does in play.
    pub tint: [f32; 4],
}

impl InstanceData {
    pub fn new(model: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            tint,
        }
    }
}

/// Instances grouped by which object mesh they use, in one GPU buffer.
#[derive(Default)]
struct InstanceSet {
    buffer: Option<wgpu::Buffer>,
    capacity: usize,
    /// (object mesh, first instance, count)
    ranges: Vec<(u32, u32, u32)>,
}

impl InstanceSet {
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batches: &[(u32, Vec<InstanceData>)],
    ) {
        let total: usize = batches.iter().map(|(_, v)| v.len()).sum();
        self.ranges.clear();
        if total == 0 {
            return;
        }
        if self.buffer.is_none() || self.capacity < total {
            // Grow with room to spare so painting does not reallocate every frame.
            let capacity = total.next_power_of_two().max(256);
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("object instances"),
                size: (capacity * std::mem::size_of::<InstanceData>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.capacity = capacity;
        }
        let mut all = Vec::with_capacity(total);
        for (mesh, instances) in batches {
            if instances.is_empty() {
                continue;
            }
            self.ranges
                .push((*mesh, all.len() as u32, instances.len() as u32));
            all.extend_from_slice(instances);
        }
        queue.write_buffer(
            self.buffer.as_ref().expect("made above"),
            0,
            bytemuck::cast_slice(&all),
        );
    }

    /// Draw the ranges whose mesh passes `keep`, with the pipeline already set.
    fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        meshes: &'a [Option<GpuMesh>],
        keep: impl Fn(u32) -> bool,
        drawn: &mut Drawn,
    ) {
        let Some(buffer) = &self.buffer else { return };
        pass.set_vertex_buffer(1, buffer.slice(..));
        for &(mesh, start, count) in &self.ranges {
            if !keep(mesh) {
                continue;
            }
            let Some(Some(mesh)) = meshes.get(mesh as usize) else {
                continue;
            };
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, start..start + count);
            drawn.add(mesh.index_count, count);
        }
    }
}

struct Target {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    /// The same pixels read without sRGB decoding, for egui, which expects
    /// textures that hold sRGB-encoded bytes as plain values.
    show_view: wgpu::TextureView,
    depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    /// What was drawn before the water, for the water to look through.
    color_copy: wgpu::Texture,
    depth_copy: wgpu::Texture,
    size: (u32, u32),
}

impl Target {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let make = |label, format, usage, view_formats| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        let color = make(
            "viewport color",
            COLOR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            &[SHOW_FORMAT],
        );
        let depth = make(
            "viewport depth",
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            &[],
        );
        let copy_usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
        let color_copy = make("viewport color for water", COLOR_FORMAT, copy_usage, &[]);
        let depth_copy = make("viewport depth for water", DEPTH_FORMAT, copy_usage, &[]);
        Self {
            color_view: color.create_view(&Default::default()),
            show_view: color.create_view(&wgpu::TextureViewDescriptor {
                format: Some(SHOW_FORMAT),
                ..Default::default()
            }),
            depth_view: depth.create_view(&Default::default()),
            color,
            depth,
            color_copy,
            depth_copy,
            size,
        }
    }
}

/// One corner of a character or object model. Positions are in world space.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB.
    pub color: [f32; 3],
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    vertex_count: usize,
}

/// One terrain chunk on the GPU and the box used to cull it.
struct TerrainChunk {
    mesh: GpuMesh,
    bounds: ChunkBounds,
}

/// GPU buffers for a terrain mesh.
fn new_terrain_mesh(device: &wgpu::Device, mesh: &TerrainMesh) -> GpuMesh {
    let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("terrain vertices"),
        contents: vertex_bytes(&mesh.vertices),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
    });
    let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("terrain indices"),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
    });
    GpuMesh {
        vertices,
        indices,
        index_count: mesh.indices.len() as u32,
        vertex_count: mesh.vertices.len(),
    }
}

/// The box around a mesh's vertices.
fn mesh_bounds(vertices: &[TerrainVertex]) -> ChunkBounds {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for v in vertices {
        let p = Vec3::from(v.position);
        min = min.min(p);
        max = max.max(p);
    }
    ChunkBounds { min, max }
}

/// Plants on the GPU: one instance buffer, grouped by kind.
#[derive(Default)]
struct PlantSet {
    buffer: Option<wgpu::Buffer>,
    capacity: usize,
    ranges: KindRanges,
}

impl PlantSet {
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plants: &[FoliageInstance],
        ranges: &KindRanges,
    ) {
        self.ranges = ranges.clone();
        if plants.is_empty() {
            return;
        }
        if self.buffer.is_none() || plants.len() > self.capacity {
            // Grow in steps so painting does not make a new buffer every frame.
            self.capacity = plants.len().next_power_of_two().max(1024);
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("plants"),
                size: (self.capacity * std::mem::size_of::<FoliageInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(plants));
        }
    }

    fn clear(&mut self) {
        self.ranges = Default::default();
    }

    fn is_empty(&self) -> bool {
        self.ranges.iter().all(|r| r.is_empty())
    }

    fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        meshes: &'a PlantMeshes,
        drawn: &mut Drawn,
    ) {
        let Some(buffer) = &self.buffer else { return };
        if self.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, meshes.vertices.slice(..));
        pass.set_vertex_buffer(1, buffer.slice(..));
        for (mesh, plants) in meshes.ranges.iter().zip(&self.ranges) {
            if !plants.is_empty() {
                pass.draw(mesh.clone(), plants.clone());
                drawn.add(mesh.len() as u32, plants.len() as u32);
            }
        }
    }
}

/// Every plant kind's mesh in one vertex buffer.
struct PlantMeshes {
    vertices: wgpu::Buffer,
    ranges: Vec<std::ops::Range<u32>>,
}

/// Total plants drawn by the last upload.
pub fn plant_count(ranges: &KindRanges) -> usize {
    ranges.iter().map(|r| r.len()).sum()
}

pub struct ViewportRenderer {
    sky_pipeline: wgpu::RenderPipeline,
    terrain_pipeline: wgpu::RenderPipeline,
    precip_pipeline: wgpu::RenderPipeline,
    model_pipeline: wgpu::RenderPipeline,
    plant_pipeline: wgpu::RenderPipeline,
    plant_ghost_pipeline: wgpu::RenderPipeline,
    plant_meshes: PlantMeshes,
    plants: PlantSet,
    plant_preview: PlantSet,
    uniforms: wgpu::Buffer,
    weather_uniforms: wgpu::Buffer,
    look_uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Draws hatching, paper and ink outlines over the picture.
    post_pipeline: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
    target: Option<Target>,
    /// A second image for render out, so rendering a movie never resizes
    /// the image the editor shows.
    export_target: Option<Target>,
    /// Terrain chunks, by chunk index. Empty slots draw nothing.
    terrain: Vec<Option<TerrainChunk>>,
    object_pipeline: wgpu::RenderPipeline,
    ghost_pipeline: wgpu::RenderPipeline,
    /// Uploaded object meshes, by library index.
    object_meshes: Vec<Option<GpuMesh>>,
    objects: InstanceSet,
    ghosts: InstanceSet,
    model: Option<GpuMesh>,
    /// Models made in Model mode, all in one buffer, world space.
    built_models: Option<GpuMesh>,
    /// Node-graph materials on object meshes.
    materials: materials::ObjectMaterials,
    /// Models with painted texture sets, by model id.
    painted: painted::PaintedModels,
    /// Lakes and rivers, drawn last.
    pub water: WaterRenderer,
    /// Objects drawn instead of the placed ones in an offscreen render.
    isolated: InstanceSet,
    /// What the last frame of the 3D view drew.
    last_drawn: std::cell::Cell<Drawn>,
    /// Times the 3D view on the graphics card, when it can time itself.
    /// Made on the first frame, which has the queue.
    timer: std::cell::OnceCell<Option<stats::GpuTimer>>,
}

impl ViewportRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene uniforms"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let weather_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weather uniforms"),
            size: std::mem::size_of::<WeatherUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let look_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("look uniforms"),
            size: std::mem::size_of::<LookUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene layout"),
            entries: &[uniform_entry(0), uniform_entry(1), uniform_entry(2)],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: weather_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: look_uniforms.as_entire_binding(),
                },
            ],
        });
        let (post_pipeline, post_layout) = post_pipeline(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let color_target = [Some(wgpu::ColorTargetState {
            format: COLOR_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &color_target,
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TerrainVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2],
        };
        let terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_terrain"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_terrain"),
                compilation_options: Default::default(),
                targets: &color_target,
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let object_layouts = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ObjectVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<InstanceData>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4
                ],
            }),
        ];
        let object_pipeline_for = |label, fragment, blend, depth_write, depth_compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_object"),
                    compilation_options: Default::default(),
                    buffers: &object_layouts,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                // Both sides are drawn: imported leaves are often single planes.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(depth_compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let object_pipeline = object_pipeline_for(
            "objects",
            "fs_object",
            None,
            true,
            wgpu::CompareFunction::Less,
        );
        // Ghosts sit on top of solid objects in the same place (erase preview),
        // so they pass the depth test when equal and do not write depth.
        let ghost_pipeline = object_pipeline_for(
            "object ghosts",
            "fs_ghost",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            wgpu::CompareFunction::LessEqual,
        );
        let model_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ModelVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
        };
        let model_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("model"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_model"),
                compilation_options: Default::default(),
                buffers: &[Some(model_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_model"),
                compilation_options: Default::default(),
                targets: &color_target,
            }),
            primitive: wgpu::PrimitiveState {
                // Imported models are not always closed, so draw both sides.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        // Rain and snow: see-through quads made in the vertex shader, no buffers.
        // Tested against the terrain depth but never write it.
        let precip_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rain and snow"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_precip"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_precip"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let materials = materials::ObjectMaterials::new(device, &layout);
        let painted = painted::PaintedModels::new(device, &layout);
        // Plants: mesh vertices (slot 0) and one instance per plant (slot 1).
        // Not culled: grass blades are seen from both sides.
        let plant_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<FoliageVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32
                ],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<FoliageInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    4 => Float32x3, 5 => Float32, 6 => Float32, 7 => Float32,
                    8 => Float32, 9 => Float32, 10 => Float32
                ],
            }),
        ];
        let plant_pipeline_with = |label, entry, blend, write_depth| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_plant"),
                    compilation_options: Default::default(),
                    buffers: &plant_buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(write_depth),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let plant_pipeline = plant_pipeline_with("plants", "fs_plant", None, true);
        let plant_ghost_pipeline = plant_pipeline_with(
            "plant preview",
            "fs_plant_ghost",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );

        let mut mesh_vertices: Vec<FoliageVertex> = Vec::new();
        let mut mesh_ranges = Vec::new();
        for kind in PlantKind::ALL {
            let start = mesh_vertices.len() as u32;
            mesh_vertices.extend(kind.mesh());
            mesh_ranges.push(start..mesh_vertices.len() as u32);
        }
        let plant_meshes = PlantMeshes {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("plant meshes"),
                contents: bytemuck::cast_slice(&mesh_vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            ranges: mesh_ranges,
        };

        Self {
            materials,
            painted,
            sky_pipeline,
            terrain_pipeline,
            precip_pipeline,
            model_pipeline,
            plant_pipeline,
            plant_ghost_pipeline,
            plant_meshes,
            plants: PlantSet::default(),
            plant_preview: PlantSet::default(),
            uniforms,
            weather_uniforms,
            look_uniforms,
            bind_group,
            post_pipeline,
            post_layout,
            target: None,
            export_target: None,
            terrain: Vec::new(),
            object_pipeline,
            ghost_pipeline,
            object_meshes: Vec::new(),
            objects: InstanceSet::default(),
            ghosts: InstanceSet::default(),
            model: None,
            built_models: None,
            water: WaterRenderer::new(device),
            isolated: InstanceSet::default(),
            last_drawn: Default::default(),
            timer: Default::default(),
        }
    }

    /// Make sure the offscreen image is `width` x `height`.
    /// Returns true when a new texture was made (the editor must re-register it).
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        let size = (width.max(1), height.max(1));
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let target = Target::new(device, size);
        self.bind_water_to(device, &target);
        self.target = Some(target);
        true
    }

    /// The finished image, for showing in the UI.
    pub fn color_view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|t| &t.show_view)
    }

    pub fn color_texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|t| &t.color)
    }

    /// Upload a whole terrain mesh as one chunk. It does not split the
    /// mesh, which must stay under the GPU's 256 MiB buffer limit, so it is
    /// for examples and small meshes; the editor sends chunks with
    /// [`ViewportRenderer::upload_terrain_chunk`]. An empty mesh draws no terrain.
    pub fn set_terrain(&mut self, device: &wgpu::Device, mesh: &TerrainMesh) {
        if mesh.indices.is_empty() {
            self.reset_terrain_chunks(0);
            return;
        }
        self.reset_terrain_chunks(1);
        self.terrain[0] = Some(TerrainChunk {
            mesh: new_terrain_mesh(device, mesh),
            bounds: mesh_bounds(&mesh.vertices),
        });
    }

    /// Re-send the vertices of a mesh given to [`ViewportRenderer::set_terrain`]
    /// after sculpting. Does nothing if the vertex count differs.
    pub fn update_terrain_vertices(&mut self, queue: &wgpu::Queue, vertices: &[TerrainVertex]) {
        if let Some(Some(chunk)) = self.terrain.first_mut() {
            debug_assert_eq!(chunk.mesh.vertex_count, vertices.len());
            if chunk.mesh.vertex_count == vertices.len() {
                queue.write_buffer(&chunk.mesh.vertices, 0, vertex_bytes(vertices));
                chunk.bounds = mesh_bounds(vertices);
            }
        }
    }

    /// Drop every terrain chunk and make room for `count` empty ones.
    pub fn reset_terrain_chunks(&mut self, count: usize) {
        self.terrain.clear();
        self.terrain.resize_with(count, || None);
    }

    /// Send terrain chunk `index` and the box it is culled by. Reuses its
    /// buffers when the sizes match. An empty mesh empties the slot.
    pub fn upload_terrain_chunk(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: usize,
        mesh: &TerrainMesh,
        bounds: &ChunkBounds,
    ) {
        if self.terrain.len() <= index {
            self.terrain.resize_with(index + 1, || None);
        }
        if mesh.indices.is_empty() {
            self.terrain[index] = None;
            return;
        }
        match &mut self.terrain[index] {
            Some(chunk)
                if chunk.mesh.vertex_count == mesh.vertices.len()
                    && chunk.mesh.index_count as usize == mesh.indices.len() =>
            {
                queue.write_buffer(&chunk.mesh.vertices, 0, vertex_bytes(&mesh.vertices));
                queue.write_buffer(&chunk.mesh.indices, 0, bytemuck::cast_slice(&mesh.indices));
                chunk.bounds = *bounds;
            }
            slot => {
                *slot = Some(TerrainChunk {
                    mesh: new_terrain_mesh(device, mesh),
                    bounds: *bounds,
                });
            }
        }
    }

    /// Drop terrain chunk `index` from the GPU.
    pub fn forget_terrain_chunk(&mut self, index: usize) {
        if let Some(slot) = self.terrain.get_mut(index) {
            *slot = None;
        }
    }

    /// Upload (or replace) the mesh for library object `index`.
    pub fn set_object_mesh(&mut self, device: &wgpu::Device, index: u32, mesh: &MeshData) {
        let i = index as usize;
        if self.object_meshes.len() <= i {
            self.object_meshes.resize_with(i + 1, || None);
        }
        if mesh.indices.is_empty() {
            self.object_meshes[i] = None;
            return;
        }
        self.object_meshes[i] = Some(GpuMesh {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object vertices"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: mesh.indices.len() as u32,
            vertex_count: mesh.vertices.len(),
        });
    }

    /// Draw every placed copy of object mesh `index` with a node-graph
    /// material (from `tf_material::scene_material`), or with its own
    /// colours again when `material` is `None`. A material that does not
    /// compile is refused with the reason, and the object looks as before.
    pub fn set_object_material(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: u32,
        material: Option<&SceneMaterial>,
    ) -> Result<(), String> {
        self.materials.set(device, queue, index, material)
    }

    pub fn has_object_material(&self, index: u32) -> bool {
        self.materials.has(index)
    }

    /// Draw a whole mesh with a node-graph material: a character, a
    /// modelled mesh, anything shown once. `id` is yours; a second call
    /// with the same id replaces the mesh. Vertices are in world space, as
    /// shown. A material whose shader does not compile is refused with the
    /// reason, and nothing changes.
    pub fn set_material_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        vertices: &[MaterialMeshVertex],
        indices: &[u32],
        material: &SceneMaterial,
    ) -> Result<(), String> {
        self.materials
            .set_mesh(device, queue, id, vertices, indices, material)
    }

    /// Move mesh `id`'s points (posing, animation). Returns false if there
    /// is no such mesh or the count differs; then call `set_material_mesh`.
    pub fn update_material_mesh_vertices(
        &self,
        queue: &wgpu::Queue,
        id: u64,
        vertices: &[MaterialMeshVertex],
    ) -> bool {
        self.materials.update_mesh_vertices(queue, id, vertices)
    }

    pub fn remove_material_mesh(&mut self, id: u64) {
        self.materials.remove_mesh(id);
    }

    pub fn has_material_mesh(&self, id: u64) -> bool {
        self.materials.has_mesh(id)
    }

    /// Ground layers drawn with a material, in order, each with its cover:
    /// one byte per ground grid point (`width` x `depth`, rows from z = 0),
    /// from `tf_terrain::PaintLayers::material_cover`. Replaces the earlier
    /// list; pass none to show the plain ground. Returns the reasons for any
    /// layer that could not be drawn.
    pub fn set_ground_materials(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        depth: u32,
        layers: &[(&SceneMaterial, &[u8])],
    ) -> Vec<String> {
        self.materials
            .set_ground(device, queue, width, depth, layers)
    }

    pub fn has_object_mesh(&self, index: u32) -> bool {
        matches!(self.object_meshes.get(index as usize), Some(Some(_)))
    }

    /// Replace every placed object. Batches are (object mesh index, instances).
    pub fn set_objects(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batches: &[(u32, Vec<InstanceData>)],
    ) {
        self.objects.upload(device, queue, batches);
    }

    /// Replace the see-through preview objects. Pass nothing to hide them.
    pub fn set_ghosts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batches: &[(u32, Vec<InstanceData>)],
    ) {
        self.ghosts.upload(device, queue, batches);
    }

    /// Upload a whole new model (a character). Replaces any earlier one.
    pub fn set_model(&mut self, device: &wgpu::Device, vertices: &[ModelVertex], indices: &[u32]) {
        if vertices.is_empty() || indices.is_empty() {
            self.model = None;
            return;
        }
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("model vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("model indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.model = Some(GpuMesh {
            vertices: vertex_buffer,
            indices: index_buffer,
            index_count: indices.len() as u32,
            vertex_count: vertices.len(),
        });
    }

    /// Re-send a model's vertices after it moved (posing, animation).
    /// Returns false if the count differs from `set_model`; then call `set_model`.
    pub fn update_model_vertices(&self, queue: &wgpu::Queue, vertices: &[ModelVertex]) -> bool {
        match &self.model {
            Some(mesh) if mesh.vertex_count == vertices.len() => {
                queue.write_buffer(&mesh.vertices, 0, bytemuck::cast_slice(vertices));
                true
            }
            _ => false,
        }
    }

    pub fn clear_model(&mut self) {
        self.model = None;
    }

    /// Replace the models made in Model mode (all of them in one buffer,
    /// positions in world space). Pass nothing to hide them.
    pub fn set_built_models(
        &mut self,
        device: &wgpu::Device,
        vertices: &[ModelVertex],
        indices: &[u32],
    ) {
        if vertices.is_empty() || indices.is_empty() {
            self.built_models = None;
            return;
        }
        self.built_models = Some(GpuMesh {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("built model vertices"),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("built model indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: indices.len() as u32,
            vertex_count: vertices.len(),
        });
    }

    /// Send a painted model's maps. Pass `rect` ([x0, y0, x1, y1] texels,
    /// end not included) to send only the part that changed; a new model or
    /// a new map size always sends everything.
    pub fn set_painted_maps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        maps: &PaintedMaps,
        rect: Option<[u32; 4]>,
    ) {
        self.painted.set_maps(device, queue, id, maps, rect);
    }

    /// Replace a painted model's shape (world space). Send its maps first.
    pub fn set_painted_mesh(
        &mut self,
        device: &wgpu::Device,
        id: u64,
        vertices: &[PaintedVertex],
        indices: &[u32],
    ) {
        self.painted.set_mesh(device, id, vertices, indices);
    }

    /// Forget painted models that `keep` says no to.
    pub fn retain_painted(&mut self, keep: impl Fn(u64) -> bool) {
        self.painted.retain(keep);
    }

    pub fn has_painted(&self, id: u64) -> bool {
        self.painted.has(id)
    }

    /// Replace every plant. `plants` is grouped by kind as `ranges` says.
    pub fn set_plants(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plants: &[FoliageInstance],
        ranges: &KindRanges,
    ) {
        self.plants.upload(device, queue, plants, ranges);
    }

    /// See-through plants that show what the brush would do, or None to hide them.
    pub fn set_plant_preview(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        preview: Option<(&[FoliageInstance], &KindRanges)>,
    ) {
        match preview {
            Some((plants, ranges)) => self.plant_preview.upload(device, queue, plants, ranges),
            None => self.plant_preview.clear(),
        }
    }

    /// Draw one frame into the view's image.
    pub fn render(&self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &FrameSettings) {
        if let Some(target) = &self.target {
            let timer = self
                .timer
                .get_or_init(|| stats::GpuTimer::new(device, queue))
                .as_ref()
                .filter(|t| t.begin());
            let drawn = self.draw_into(target, device, queue, frame, DrawParts::VIEW, None, timer);
            self.last_drawn.set(drawn);
        }
    }

    /// The ground a camera with `view_proj` sees: (triangles, chunks), at
    /// the detail each chunk has now.
    pub fn ground_in_view(&self, view_proj: Mat4) -> (u64, u64) {
        let frustum = Frustum::from_view_proj(view_proj);
        self.terrain
            .iter()
            .flatten()
            .filter(|c| frustum.sees_box(c.bounds.min, c.bounds.max))
            .fold((0, 0), |(t, n), c| {
                (t + c.mesh.index_count as u64 / 3, n + 1)
            })
    }

    /// Ground material layers drawn over each chunk.
    pub fn ground_layer_count(&self) -> usize {
        self.materials.ground_sizes().len()
    }

    /// Meshes drawn whole, for the budgets: (what, triangles, draw calls).
    pub fn whole_meshes(&self) -> Vec<(&'static str, u64, u64)> {
        let mut out = Vec::new();
        let mut add = |what, tris: u64, calls: u64| {
            if calls > 0 {
                out.push((what, tris, calls));
            }
        };
        let water = self.water.body_triangles();
        add("Lakes and rivers", water.iter().sum(), water.len() as u64);
        let tris = |m: &Option<GpuMesh>| m.as_ref().map_or(0, |m| m.index_count as u64 / 3);
        let material_meshes = self.materials.mesh_triangles();
        add(
            "The character",
            tris(&self.model) + material_meshes.iter().sum::<u64>(),
            self.model.is_some() as u64 + material_meshes.len() as u64,
        );
        add(
            "Models made in Model mode",
            tris(&self.built_models),
            self.built_models.is_some() as u64,
        );
        let painted = self.painted.sizes();
        add(
            "Painted models",
            painted.iter().map(|p| p.0).sum(),
            painted.len() as u64,
        );
        out
    }

    /// Pictures the renderer made itself, for the budgets: (what, width,
    /// height). Material pictures are listed by the app, which knows their names.
    pub fn own_pictures(&self) -> Vec<(String, u32, u32)> {
        let mut out = Vec::new();
        for (i, (w, h)) in self.materials.ground_sizes().into_iter().enumerate() {
            out.push((format!("Ground material layer {} paint", i + 1), w, h));
        }
        for (i, (_, size)) in self.painted.sizes().into_iter().enumerate() {
            for map in ["colour", "roughness and metal", "bumps", "glow"] {
                out.push((format!("Painted model {} {map}", i + 1), size, size));
            }
        }
        out
    }

    /// What the last frame of the 3D view drew: draw calls and triangles.
    pub fn last_drawn(&self) -> Drawn {
        self.last_drawn.get()
    }

    /// The graphics card's time for the 3D view in milliseconds, from a frame
    /// a few frames back. None when the card can't time itself (the device
    /// needs `TIMESTAMP_QUERY`) or no time has arrived yet.
    pub fn gpu_time_ms(&self, device: &wgpu::Device) -> Option<f32> {
        self.timer.get()?.as_ref()?.read(device)
    }

    /// True once the first frame has shown the card can time itself.
    pub fn can_time_gpu(&self) -> Option<bool> {
        self.timer.get().map(Option::is_some)
    }

    /// Draw one frame at `width` x `height` into a separate image and read it
    /// back: RGBA, 8 bits per channel, sRGB, rows top to bottom, no padding.
    /// Used for render out; the image the editor shows is left alone.
    pub fn render_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &FrameSettings,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let size = (width.max(1), height.max(1));
        self.render_offscreen(device, queue, frame, size, DrawParts::VIEW, None)
            .map(|image| image.rgba)
    }

    /// Let go of the render out image.
    pub fn drop_export_image(&mut self) {
        self.release_offscreen();
    }

    fn bind_water_to(&mut self, device: &wgpu::Device, target: &Target) {
        self.water.bind_targets(
            device,
            &self.weather_uniforms,
            &target.color_copy.create_view(&Default::default()),
            &target.depth_copy.create_view(&Default::default()),
        );
    }

    /// Record and submit one frame into `target`. `parts` says what to draw;
    /// `isolated`, when set, is drawn instead of the placed objects.
    #[allow(clippy::too_many_arguments)]
    fn draw_into(
        &self,
        target: &Target,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &FrameSettings,
        parts: DrawParts,
        isolated: Option<&InstanceSet>,
        timer: Option<&stats::GpuTimer>,
    ) -> Drawn {
        let mut drawn = Drawn::default();
        queue.write_buffer(
            &self.uniforms,
            0,
            bytemuck::bytes_of(&SceneUniforms::from(frame)),
        );
        let (rain_drops, snowflakes) = if parts.falling {
            frame.precipitation_counts()
        } else {
            (0, 0)
        };
        let water = parts.water && self.water.has_bodies();
        let look_pass = frame.look_overlay && frame.look.a[0] > 0.5;
        let mut weather = frame.weather;
        weather.time[1] = rain_drops as f32;
        queue.write_buffer(&self.weather_uniforms, 0, bytemuck::bytes_of(&weather));
        let mut look = frame.look;
        // Lines are measured in pixels of a 1080-high picture, whatever this one is.
        look.frame[0] = 1080.0 / target.size.1 as f32;
        queue.write_buffer(&self.look_uniforms, 0, bytemuck::bytes_of(&look));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Without the sky, the background stays see-through.
                        load: wgpu::LoadOp::Clear(if parts.sky {
                            wgpu::Color::BLACK
                        } else {
                            wgpu::Color::TRANSPARENT
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        // Kept for the water pass.
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timer.and_then(|t| t.writes(true, !water && !look_pass)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            if parts.sky {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
                drawn.add(3, 1);
            }
            if parts.terrain {
                // Only the chunks the camera can see.
                let frustum = Frustum::from_view_proj(frame.view_proj);
                let ground: Vec<materials::GroundDraw> = self
                    .terrain
                    .iter()
                    .flatten()
                    .filter(|c| frustum.sees_box(c.bounds.min, c.bounds.max))
                    .map(|c| materials::GroundDraw {
                        vertices: &c.mesh.vertices,
                        indices: &c.mesh.indices,
                        index_count: c.mesh.index_count,
                    })
                    .collect();
                if !ground.is_empty() {
                    pass.set_pipeline(&self.terrain_pipeline);
                    for c in &ground {
                        pass.set_vertex_buffer(0, c.vertices.slice(..));
                        pass.set_index_buffer(c.indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..c.index_count, 0, 0..1);
                        drawn.add(c.index_count, 1);
                    }
                    // Ground layers that use a material, over the ground.
                    self.materials.draw_ground(&mut pass, &ground, &mut drawn);
                }
            }
            if let Some(objects) = isolated.or(parts.objects.then_some(&self.objects)) {
                pass.set_pipeline(&self.object_pipeline);
                objects.draw(
                    &mut pass,
                    &self.object_meshes,
                    |m| !self.materials.has(m),
                    &mut drawn,
                );
                // Solid materials first, then see-through ones over them.
                for see_through in [false, true] {
                    for &(mesh, _, _) in &objects.ranges {
                        let Some((pipeline, bind, blend)) = self.materials.for_mesh(mesh) else {
                            continue;
                        };
                        if blend != see_through {
                            continue;
                        }
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(1, bind, &[]);
                        objects.draw(&mut pass, &self.object_meshes, |m| m == mesh, &mut drawn);
                    }
                }
            }
            // Whole meshes with a material: for now, the character.
            if parts.character {
                self.materials.draw_meshes(&mut pass, false, &mut drawn);
                self.materials.draw_meshes(&mut pass, true, &mut drawn);
            }
            if parts.plants {
                pass.set_pipeline(&self.plant_pipeline);
                self.plants.draw(&mut pass, &self.plant_meshes, &mut drawn);
            }
            if parts.previews {
                pass.set_pipeline(&self.ghost_pipeline);
                self.ghosts
                    .draw(&mut pass, &self.object_meshes, |_| true, &mut drawn);
                pass.set_pipeline(&self.plant_ghost_pipeline);
                self.plant_preview
                    .draw(&mut pass, &self.plant_meshes, &mut drawn);
            }
            let character = self.model.as_ref().filter(|_| parts.character);
            let built = self
                .built_models
                .as_ref()
                .filter(|_| parts.objects && isolated.is_none());
            for mesh in [character, built].into_iter().flatten() {
                pass.set_pipeline(&self.model_pipeline);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                drawn.add(mesh.index_count, 1);
            }
            if parts.objects && isolated.is_none() {
                self.painted.draw(&mut pass, &mut drawn);
            }
            // With water in view, rain and snow come after it (see draw_water).
            if rain_drops + snowflakes > 0 && !water {
                pass.set_pipeline(&self.precip_pipeline);
                pass.draw(0..6, 0..rain_drops + snowflakes);
                drawn.add(6, rain_drops + snowflakes);
            }
        }
        if water {
            let stamp = timer.and_then(|t| t.writes(false, !look_pass));
            let falling = rain_drops + snowflakes;
            self.draw_water(
                queue,
                &mut encoder,
                target,
                frame,
                falling,
                stamp,
                &mut drawn,
            );
        }
        if look_pass {
            let stamp = timer.and_then(|t| t.writes(false, true));
            self.draw_look(device, &mut encoder, target, stamp);
            drawn.add(3, 1);
        }
        if let Some(t) = timer {
            t.resolve(&mut encoder);
        }
        queue.submit([encoder.finish()]);
        if let Some(t) = timer {
            t.submitted();
        }
        drawn
    }
}

impl ViewportRenderer {
    /// Copy the finished picture and its depth (into the water's copies,
    /// which are free again by now), then draw it back with the look's
    /// hatching, paper and ink outlines.
    fn draw_look(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        stamp: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        // Made each time: the copies belong to whichever image is drawn
        // (the editor's or render out's), and this is one small object.
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("look pass bind group"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.look_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &target.color_copy.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &target.depth_copy.create_view(&Default::default()),
                    ),
                },
            ],
        });
        let extent = wgpu::Extent3d {
            width: target.size.0,
            height: target.size.1,
            depth_or_array_layers: 1,
        };
        for (from, to) in [
            (&target.color, &target.color_copy),
            (&target.depth, &target.depth_copy),
        ] {
            encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), extent);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("look pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: stamp,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.post_pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Copy the picture and its depth, then draw the water over it, then
    /// the falling rain and snow so drops show in front of the water.
    #[allow(clippy::too_many_arguments)]
    fn draw_water(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        frame: &FrameSettings,
        falling: u32,
        stamp: Option<wgpu::RenderPassTimestampWrites<'_>>,
        drawn: &mut Drawn,
    ) {
        let extent = wgpu::Extent3d {
            width: target.size.0,
            height: target.size.1,
            depth_or_array_layers: 1,
        };
        for (from, to) in [
            (&target.color, &target.color_copy),
            (&target.depth, &target.depth_copy),
        ] {
            encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), extent);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    // Kept for the look pass's outlines.
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: stamp,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.water.draw(queue, &mut pass, frame, target.size, drawn);
        if falling > 0 {
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.precip_pipeline);
            pass.draw(0..6, 0..falling);
            drawn.add(6, falling);
        }
    }
}

/// The look pass: reads the scene picture and its depth, writes the final picture.
fn post_pipeline(device: &wgpu::Device) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("look pass shader"),
        source: wgpu::ShaderSource::Wgsl(tf_look::post_shader().into()),
    });
    let buffer = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("look pass layout"),
        entries: &[
            buffer(0),
            buffer(1),
            texture(2, wgpu::TextureSampleType::Float { filterable: false }),
            texture(3, wgpu::TextureSampleType::Depth),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("look pass pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("look pass"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_post"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_post"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, layout)
}

fn vertex_bytes(vertices: &[TerrainVertex]) -> &[u8] {
    bytemuck::cast_slice(vertices)
}

/// Copy a texture into memory. Waits for the GPU.
pub(crate) fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
) -> Result<Vec<u8>, String> {
    let row = width * 4;
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("render out read back"),
        size: padded as u64 * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("render out copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("the graphics card did not finish the frame: {e}"))?;
    rx.recv()
        .map_err(|_| "the graphics card did not answer".to_string())?
        .map_err(|e| format!("could not read the frame back: {e}"))?;
    let view = buffer
        .get_mapped_range(..)
        .map_err(|e| format!("could not read the frame back: {e}"))?;
    let mut out = Vec::with_capacity((row * height) as usize);
    for y in 0..height as usize {
        let start = y * padded as usize;
        out.extend_from_slice(&view[start..start + row as usize]);
    }
    drop(view);
    buffer.unmap();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(&shader_source()).expect("WGSL parse error");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation error");
    }

    #[test]
    fn plants_and_ground_share_the_snow_mask() {
        // A snow edge below 0 turns the low spots of the noise white with
        // Snowfall at 0 %.
        let src = shader_source();
        assert!(src.contains("snow_mask(amount, blotch, 0.08)"), "plants");
        assert!(!src.contains("smoothstep(blotch -"));
    }

    #[test]
    fn painted_model_shader_validates() {
        tf_material::wgsl::validate(&painted_shader()).expect("painted shader");
        assert_eq!(std::mem::size_of::<PaintedVertex>(), 48);
    }

    #[test]
    fn object_material_shaders_validate() {
        use tf_material::tf_graph::{InPin, OutPin};
        use tf_material::{ImageStore, ImageUse, MatNode, Material, Op, SurfaceMode};
        for surface in [
            SurfaceMode::Solid,
            SurfaceMode::SeeThrough,
            SurfaceMode::CutOut,
        ] {
            let mut m = Material::new("on objects");
            m.surface = surface;
            let out = m.output();
            for (i, (usage, pin)) in [(ImageUse::Colour, 0), (ImageUse::NormalMap, 3)]
                .into_iter()
                .enumerate()
            {
                let img = m.graph.add(
                    MatNode::new(Op::Image {
                        path: format!("missing {i}.png"),
                        usage,
                        strength: 1.0,
                        unity_name: String::new(),
                    }),
                    [-300.0, 200.0 * i as f32],
                );
                m.graph
                    .connect(OutPin { node: img, pin: 0 }, InPin { node: out, pin })
                    .expect("link");
            }
            let scene = tf_material::scene_material(&m, &mut ImageStore::default()).unwrap();
            let src = object_material_shader(&scene);
            if let Err(e) = tf_material::wgsl::validate(&src) {
                panic!("{surface:?}: object material WGSL does not compile:\n{e}");
            }
        }
    }

    /// A painted material with painted nodes still compiles on placed
    /// objects, where the shared look helpers come from the scene shader.
    #[test]
    fn painted_object_material_validates() {
        use tf_material::tf_graph::{InPin, OutPin};
        use tf_material::{ImageStore, Lighting, MatNode, Material, Op};
        let mut m = Material::new("painted");
        m.lighting = Lighting::Painted;
        let out = m.output();
        let ramp = m.graph.add(MatNode::new(Op::PaintedRamp), [-300.0, 0.0]);
        let light = m.graph.add(MatNode::new(Op::LightOnSurface), [-600.0, 0.0]);
        m.graph
            .connect(
                OutPin {
                    node: light,
                    pin: 0,
                },
                InPin { node: ramp, pin: 0 },
            )
            .expect("link");
        m.graph
            .connect(OutPin { node: ramp, pin: 0 }, InPin { node: out, pin: 0 })
            .expect("link");
        let scene = tf_material::scene_material(&m, &mut ImageStore::default()).unwrap();
        assert!(scene.painted);
        let src = object_material_shader(&scene);
        if let Err(e) = tf_material::wgsl::validate(&src) {
            panic!("painted object material WGSL does not compile:\n{e}");
        }
        assert!(src.contains("const TF_PAINTED: bool = true;"));
    }

    #[test]
    fn look_post_shader_validates() {
        tf_material::wgsl::validate(&tf_look::post_shader()).expect("look pass WGSL");
    }

    #[test]
    fn uniforms_match_shader_size() {
        // 2 mat4 (128 bytes) + 4 vec4 (64 bytes).
        assert_eq!(std::mem::size_of::<SceneUniforms>(), 192);
    }

    #[test]
    fn instance_and_object_vertex_sizes() {
        // mat4 + vec4, and three vec3.
        assert_eq!(std::mem::size_of::<InstanceData>(), 80);
        assert_eq!(std::mem::size_of::<ObjectVertex>(), 36);
    }

    #[test]
    fn model_vertex_has_no_padding() {
        assert_eq!(std::mem::size_of::<ModelVertex>(), 36);
    }

    #[test]
    fn vertex_has_no_padding() {
        assert_eq!(std::mem::size_of::<TerrainVertex>(), 48);
    }
}
