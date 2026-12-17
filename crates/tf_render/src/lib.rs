//! Draws the 3D viewport into an offscreen texture. The editor shows that
//! texture as an image, so the same code can later render frames for
//! cinematics export without a window.

use bytemuck::{Pod, Zeroable};
use tf_core::glam::{Mat4, Vec3, Vec4};
use tf_terrain::{TerrainMesh, TerrainVertex};
use wgpu::util::DeviceExt;

pub use wgpu;

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// How the editor shows the colour texture: same bytes, no sRGB decoding,
/// so the viewport matches rendered movies and saved images.
const SHOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADER: &str = include_str!("shaders/scene.wgsl");

/// Everything the shader needs for one frame. Matches `Scene` in scene.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun_color: [f32; 4],
    pub fog: [f32; 4],
    pub sky_top: [f32; 4],
    pub brush: [f32; 4],
    pub misc: [f32; 4],
    pub marker: [f32; 4],
}

/// Plain settings the editor fills in; turned into [`SceneUniforms`].
#[derive(Clone, Copy, Debug)]
pub struct FrameSettings {
    pub view_proj: Mat4,
    pub camera_pos: Vec3,
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub horizon_color: Vec3,
    pub sky_top_color: Vec3,
    pub fog_density: f32,
    /// (x, z, radius) of the brush outline, or None to hide it.
    pub brush: Option<(f32, f32, f32)>,
    /// (x, z, radius) of a second, fixed ring, such as where a ramp
    /// starts. None hides it.
    pub marker: Option<(f32, f32, f32)>,
    /// World units between grid lines; 0 hides the grid.
    pub grid_spacing: f32,
    pub max_height: f32,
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
            sun_dir: f.sun_dir.normalize_or(Vec3::Y).extend(0.0).to_array(),
            sun_color: f.sun_color.extend(1.0).to_array(),
            fog: f.horizon_color.extend(f.fog_density).to_array(),
            sky_top: f.sky_top_color.extend(1.0).to_array(),
            brush: ring(f.brush),
            marker: ring(f.marker),
            misc: Vec4::new(f.grid_spacing, f.max_height, 0.0, 0.0).to_array(),
        }
    }
}

struct Target {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    /// The same pixels read without sRGB decoding, for egui, which expects
    /// textures that hold sRGB-encoded bytes as plain values.
    show_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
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
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            &[],
        );
        Self {
            color_view: color.create_view(&Default::default()),
            show_view: color.create_view(&wgpu::TextureViewDescriptor {
                format: Some(SHOW_FORMAT),
                ..Default::default()
            }),
            depth_view: depth.create_view(&Default::default()),
            color,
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

pub struct ViewportRenderer {
    sky_pipeline: wgpu::RenderPipeline,
    terrain_pipeline: wgpu::RenderPipeline,
    model_pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    target: Option<Target>,
    /// A second image for render out, so rendering a movie never resizes
    /// the image the editor shows.
    export_target: Option<Target>,
    terrain: Option<GpuMesh>,
    model: Option<GpuMesh>,
}

impl ViewportRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene uniforms"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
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
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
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

        Self {
            sky_pipeline,
            terrain_pipeline,
            model_pipeline,
            uniforms,
            bind_group,
            target: None,
            export_target: None,
            terrain: None,
            model: None,
        }
    }

    /// Make sure the offscreen image is `width` x `height`.
    /// Returns true when a new texture was made (the editor must re-register it).
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        let size = (width.max(1), height.max(1));
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        self.target = Some(Target::new(device, size));
        true
    }

    /// The finished image, for showing in the UI.
    pub fn color_view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|t| &t.show_view)
    }

    pub fn color_texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|t| &t.color)
    }

    /// Upload a whole new terrain mesh.
    pub fn set_terrain(&mut self, device: &wgpu::Device, mesh: &TerrainMesh) {
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain vertices"),
            contents: vertex_bytes(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.terrain = Some(GpuMesh {
            vertices,
            indices,
            index_count: mesh.indices.len() as u32,
            vertex_count: mesh.vertices.len(),
        });
    }

    /// Re-send vertices after sculpting. Same vertex count as `set_terrain`.
    pub fn update_terrain_vertices(&self, queue: &wgpu::Queue, vertices: &[TerrainVertex]) {
        if let Some(mesh) = &self.terrain {
            debug_assert_eq!(mesh.vertex_count, vertices.len());
            queue.write_buffer(&mesh.vertices, 0, vertex_bytes(vertices));
        }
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

    /// Draw one frame into the offscreen image.
    pub fn render(&self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &FrameSettings) {
        if let Some(target) = &self.target {
            self.draw_into(target, device, queue, frame);
        }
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
        if self.export_target.as_ref().is_none_or(|t| t.size != size) {
            self.export_target = Some(Target::new(device, size));
        }
        let target = self.export_target.as_ref().expect("just made");
        self.draw_into(target, device, queue, frame);
        read_back(device, queue, &target.color, size)
    }

    /// Let go of the render out image.
    pub fn drop_export_image(&mut self) {
        self.export_target = None;
    }

    fn draw_into(
        &self,
        target: &Target,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &FrameSettings,
    ) {
        queue.write_buffer(
            &self.uniforms,
            0,
            bytemuck::bytes_of(&SceneUniforms::from(frame)),
        );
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
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.sky_pipeline);
            pass.draw(0..3, 0..1);
            if let Some(mesh) = &self.terrain {
                pass.set_pipeline(&self.terrain_pipeline);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            if let Some(mesh) = &self.model {
                pass.set_pipeline(&self.model_pipeline);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

/// Copy a texture into memory. Waits for the GPU.
fn read_back(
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

fn vertex_bytes(vertices: &[TerrainVertex]) -> &[u8] {
    bytemuck::cast_slice(vertices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL parse error");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation error");
    }

    #[test]
    fn uniforms_match_shader_size() {
        // 2 mat4 (128 bytes) + 8 vec4 (128 bytes).
        assert_eq!(std::mem::size_of::<SceneUniforms>(), 256);
    }

    #[test]
    fn model_vertex_has_no_padding() {
        assert_eq!(std::mem::size_of::<ModelVertex>(), 36);
    }

    #[test]
    fn vertex_has_no_padding() {
        assert_eq!(std::mem::size_of::<TerrainVertex>(), 40);
    }
}
