//! Models with painted texture sets (from texture painting), each with its
//! own four maps: base colour, occlusion-roughness-metallic, normal and glow.
//! The editor can send a changed corner of a map without sending it all.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::{COLOR_FORMAT, DEPTH_FORMAT, GpuMesh, shader_source};

const OBJECT_MATERIAL: &str = include_str!("shaders/object_material.wgsl");
const PAINTED: &str = include_str!("shaders/painted.wgsl");

/// One corner of a painted model, world space. Matches `PaintedIn`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PaintedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Direction of +u along the surface, and +1 or -1 for which way +v goes.
    pub tangent: [f32; 4],
}

/// The four maps of a painted model: RGBA bytes, `size` x `size`, rows from
/// the top. `base` and `glow` are sRGB; `orm` and `normal` are linear.
#[derive(Clone, Copy, Debug)]
pub struct PaintedMaps<'a> {
    pub size: u32,
    pub base: &'a [u8],
    pub orm: &'a [u8],
    pub normal: &'a [u8],
    pub glow: &'a [u8],
}

/// The whole WGSL for painted models.
pub fn painted_shader() -> String {
    let mut src = shader_source();
    src.push('\n');
    src.push_str(tf_material::codegen::WGSL_HELPERS);
    src.push_str(
        "\nfn material_surface(s: SurfaceIn) -> Surface {\n    var m: Surface;\n    m.base_color = s.vertex_color;\n    m.metallic = 0.0;\n    m.roughness = 0.6;\n    m.normal = vec3<f32>(0.0, 0.0, 1.0);\n    m.emissive = vec3<f32>(0.0);\n    m.opacity = 1.0;\n    return m;\n}\n",
    );
    src.push_str(
        "const TF_CUT_OUT: bool = false;\nconst TF_CUTOUT_LEVEL: f32 = 0.0;\nconst TF_SEE_THROUGH: bool = false;\nconst TF_PAINTED: bool = false;\n",
    );
    src.push_str(OBJECT_MATERIAL);
    src.push('\n');
    src.push_str(PAINTED);
    src
}

struct GpuPainted {
    mesh: Option<GpuMesh>,
    size: u32,
    textures: [wgpu::Texture; 4],
    bind: wgpu::BindGroup,
}

pub(crate) struct PaintedModels {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    models: HashMap<u64, GpuPainted>,
}

impl PaintedModels {
    pub(crate) fn new(device: &wgpu::Device, scene_layout: &wgpu::BindGroupLayout) -> Self {
        let mut entries = vec![wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }];
        for i in 1..=4 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: i,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("painted model layout"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("painted model pipeline layout"),
            bind_group_layouts: &[Some(scene_layout), Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("painted model shader"),
            source: wgpu::ShaderSource::Wgsl(painted_shader().into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PaintedVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4],
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("painted model"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_painted"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_painted"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("painted model sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            pipeline,
            sampler,
            models: HashMap::new(),
        }
    }

    pub(crate) fn set_maps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        maps: &PaintedMaps,
        rect: Option<[u32; 4]>,
    ) {
        let fresh = !matches!(self.models.get(&id), Some(m) if m.size == maps.size);
        if fresh {
            let make = |srgb: bool| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("painted map"),
                    size: wgpu::Extent3d {
                        width: maps.size,
                        height: maps.size,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: if srgb {
                        wgpu::TextureFormat::Rgba8UnormSrgb
                    } else {
                        wgpu::TextureFormat::Rgba8Unorm
                    },
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            };
            let textures = [make(true), make(false), make(false), make(true)];
            let views: Vec<wgpu::TextureView> = textures
                .iter()
                .map(|t| t.create_view(&Default::default()))
                .collect();
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            }];
            for (i, v) in views.iter().enumerate() {
                entries.push(wgpu::BindGroupEntry {
                    binding: i as u32 + 1,
                    resource: wgpu::BindingResource::TextureView(v),
                });
            }
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("painted maps"),
                layout: &self.layout,
                entries: &entries,
            });
            let mesh = self.models.remove(&id).and_then(|m| m.mesh);
            self.models.insert(
                id,
                GpuPainted {
                    mesh,
                    size: maps.size,
                    textures,
                    bind,
                },
            );
        }
        let m = &self.models[&id];
        let rect = if fresh {
            [0, 0, maps.size, maps.size]
        } else {
            rect.unwrap_or([0, 0, maps.size, maps.size])
        };
        let [x0, y0, x1, y1] = rect;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for (tex, bytes) in m
            .textures
            .iter()
            .zip([maps.base, maps.orm, maps.normal, maps.glow])
        {
            let row = maps.size as usize * 4;
            let start = y0 as usize * row + x0 as usize * 4;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[start..],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: x1 - x0,
                    height: y1 - y0,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    pub(crate) fn set_mesh(
        &mut self,
        device: &wgpu::Device,
        id: u64,
        vertices: &[PaintedVertex],
        indices: &[u32],
    ) {
        let Some(m) = self.models.get_mut(&id) else {
            return;
        };
        if vertices.is_empty() || indices.is_empty() {
            m.mesh = None;
            return;
        }
        m.mesh = Some(GpuMesh {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("painted model vertices"),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("painted model indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: indices.len() as u32,
            vertex_count: vertices.len(),
        });
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        self.models.retain(|id, _| keep(*id));
    }

    pub(crate) fn has(&self, id: u64) -> bool {
        self.models.contains_key(&id)
    }

    /// Each painted model's (triangles, map size in pixels a side). Every
    /// model has four maps: colour, roughness and metal, bumps, glow.
    pub(crate) fn sizes(&self) -> Vec<(u64, u32)> {
        self.models
            .values()
            .map(|m| {
                (
                    m.mesh.as_ref().map_or(0, |g| g.index_count as u64 / 3),
                    m.size,
                )
            })
            .collect()
    }

    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, drawn: &mut crate::Drawn) {
        let mut first = true;
        for m in self.models.values() {
            let Some(mesh) = &m.mesh else {
                continue;
            };
            if first {
                pass.set_pipeline(&self.pipeline);
                first = false;
            }
            pass.set_bind_group(1, &m.bind, &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            drawn.add(mesh.index_count, 1);
        }
    }
}
