//! Lakes and rivers in the viewport. Drawn in a second pass after the sky,
//! ground and models, reading a copy of that picture and its depth (the
//! way Unity URP water reads the opaque and depth textures), so the Unity
//! shader can match it step for step.

use crate::{COLOR_FORMAT, DEPTH_FORMAT, FrameSettings};
use bytemuck::{Pod, Zeroable};
use tf_water::gpu::{BodyUniforms, Conditions};
use tf_water::{WaterMesh, WaterVertex};
use wgpu::util::DeviceExt;

const SHADER: &str = include_str!("shaders/water.wgsl");

/// Matches `Frame` in water.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct WaterFrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun_color: [f32; 4],
    pub fog: [f32; 4],
    pub sky_top: [f32; 4],
    pub screen: [f32; 4],
    pub conditions: Conditions,
}

impl WaterFrameUniforms {
    pub fn new(f: &FrameSettings, size: (u32, u32), conditions: Conditions) -> Self {
        Self {
            view_proj: f.view_proj.to_cols_array_2d(),
            inv_view_proj: f.view_proj.inverse().to_cols_array_2d(),
            camera_pos: f.camera_pos.extend(1.0).to_array(),
            sun_dir: f
                .sun_dir
                .normalize_or(tf_core::glam::Vec3::Y)
                .extend(0.0)
                .to_array(),
            sun_color: f.sun_color.extend(1.0).to_array(),
            fog: f.horizon_color.extend(f.fog_density).to_array(),
            sky_top: f.sky_top_color.extend(1.0).to_array(),
            screen: [size.0 as f32, size.1 as f32, 0.0, 0.0],
            conditions,
        }
    }
}

/// One lake or river as uploaded.
struct GpuBody {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub struct WaterRenderer {
    pipeline: wgpu::RenderPipeline,
    frame_layout: wgpu::BindGroupLayout,
    body_layout: wgpu::BindGroupLayout,
    frame_uniforms: wgpu::Buffer,
    /// Rebuilt when the picture size changes.
    frame_bind_group: Option<wgpu::BindGroup>,
    bodies: Vec<GpuBody>,
    conditions: Conditions,
}

impl WaterRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("water shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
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
        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water frame layout"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
                texture_entry(2, wgpu::TextureSampleType::Depth),
            ],
        });
        let body_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water body layout"),
            entries: &[uniform_entry(0)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water pipeline layout"),
            bind_group_layouts: &[Some(&frame_layout), Some(&body_layout)],
            immediate_size: 0,
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<WaterVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32],
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_water"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_water"),
                compilation_options: Default::default(),
                // The shader mixes in what is behind itself, so no blending.
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                // Seen from above and from below.
                cull_mode: None,
                ..Default::default()
            },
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
        let frame_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water frame uniforms"),
            size: std::mem::size_of::<WaterFrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            frame_layout,
            body_layout,
            frame_uniforms,
            frame_bind_group: None,
            bodies: Vec::new(),
            conditions: Conditions::zeroed(),
        }
    }

    /// Replace every lake and river. Call when the water or the terrain
    /// under it changes; the look alone can change with `set_looks`.
    pub fn set_bodies(&mut self, device: &wgpu::Device, bodies: &[(&WaterMesh, BodyUniforms)]) {
        self.bodies = bodies
            .iter()
            .filter(|(m, _)| !m.is_empty())
            .map(|(mesh, u)| {
                let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("water vertices"),
                    contents: bytemuck::cast_slice(&mesh.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("water indices"),
                    contents: bytemuck::cast_slice(&mesh.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("water body uniforms"),
                    contents: bytemuck::bytes_of(u),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("water body"),
                    layout: &self.body_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms.as_entire_binding(),
                    }],
                });
                GpuBody {
                    vertices,
                    indices,
                    index_count: mesh.indices.len() as u32,
                    uniforms,
                    bind_group,
                }
            })
            .collect();
    }

    /// New looks and waves for the bodies given to `set_bodies`, in the
    /// same order (empty meshes left out). Extra entries are ignored.
    pub fn set_looks(&self, queue: &wgpu::Queue, looks: &[BodyUniforms]) {
        for (b, u) in self.bodies.iter().zip(looks) {
            queue.write_buffer(&b.uniforms, 0, bytemuck::bytes_of(u));
        }
    }

    /// Wind, rain, clock and ripples for this frame.
    pub fn set_conditions(&mut self, conditions: Conditions) {
        self.conditions = conditions;
    }

    pub fn has_bodies(&self) -> bool {
        !self.bodies.is_empty()
    }

    /// The picture size changed: point at the new copies.
    pub(crate) fn bind_targets(
        &mut self,
        device: &wgpu::Device,
        color_copy: &wgpu::TextureView,
        depth_copy: &wgpu::TextureView,
    ) {
        self.frame_bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water frame"),
            layout: &self.frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.frame_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(color_copy),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth_copy),
                },
            ],
        }));
    }

    /// Draw every body. The pass must have the picture's colour and depth
    /// loaded, and the copies must hold what was drawn before it.
    pub(crate) fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &FrameSettings,
        size: (u32, u32),
    ) {
        let Some(bind_group) = &self.frame_bind_group else {
            return;
        };
        let u = WaterFrameUniforms::new(frame, size, self.conditions);
        queue.write_buffer(&self.frame_uniforms, 0, bytemuck::bytes_of(&u));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        for b in &self.bodies {
            pass.set_bind_group(1, &b.bind_group, &[]);
            pass.set_vertex_buffer(0, b.vertices.slice(..));
            pass.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..b.index_count, 0, 0..1);
        }
    }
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
    fn frame_uniforms_match_shader_size() {
        // 2 mat4, 6 vec4, then 2 vec4 and 16 ripples.
        assert_eq!(
            std::mem::size_of::<WaterFrameUniforms>(),
            128 + 6 * 16 + (2 + 16) * 16
        );
    }

    #[test]
    fn vertex_has_no_padding() {
        assert_eq!(std::mem::size_of::<WaterVertex>(), 24);
    }
}
