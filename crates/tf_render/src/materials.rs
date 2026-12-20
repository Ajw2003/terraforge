//! Node-graph materials in the 3D view: on placed objects (each library
//! object can have one material; every placed copy is drawn with it), on
//! whole meshes such as characters and modelled meshes, and on ground
//! layers. A material's shader is built once and shared; each kind of use
//! gets its own pipeline from it, made the first time it is needed.

use std::collections::HashMap;
use tf_material::{MAX_IMAGES, SceneMaterial};
use wgpu::util::DeviceExt;

use crate::{COLOR_FORMAT, DEPTH_FORMAT, InstanceData, shader_source};
use tf_assets::ObjectVertex;
use tf_terrain::TerrainVertex;

/// One terrain chunk to draw a ground layer over.
pub(crate) struct GroundDraw<'a> {
    pub vertices: &'a wgpu::Buffer,
    pub indices: &'a wgpu::Buffer,
    pub index_count: u32,
}

/// One corner of a mesh drawn with a material ([`crate::ViewportRenderer::set_material_mesh`]).
/// Position and normal are in world space, as shown (posed).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaterialMeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB, given to the material as the vertex colour.
    pub color: [f32; 3],
    /// Texture position, (0, 0) at the top-left of a picture. Used when
    /// `box_normal` is zero.
    pub uv: [f32; 2],
    /// For meshes without texture positions: the point and its normal in
    /// the mesh's own rest shape. Pictures are then laid on from the sides
    /// of a box, once per metre, as on placed objects, and stay on the skin
    /// when the mesh is posed. Leave `box_normal` zero to use `uv`.
    pub box_pos: [f32; 3],
    pub box_normal: [f32; 3],
}

/// How a material is used; each needs its own pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Use {
    Objects,
    Mesh,
    Ground,
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    vertex_count: usize,
    key: u64,
}

struct GroundLayer {
    key: u64,
    size: (u32, u32),
    cover: wgpu::Texture,
    bind: wgpu::BindGroup,
}

const OBJECT_MATERIAL: &str = include_str!("shaders/object_material.wgsl");

/// The whole WGSL for drawing objects with `material`.
pub fn object_material_shader(material: &SceneMaterial) -> String {
    let mut src = shader_source();
    src.push('\n');
    src.push_str(&material.code);
    src.push('\n');
    for i in 0..material.images.len() {
        src.push_str(&format!(
            "@group(1) @binding({}) var tf_image_{i}: texture_2d<f32>;\n",
            i + 1
        ));
    }
    let cutout = material.cutout.unwrap_or(0.0);
    src.push_str(&format!(
        "const TF_CUT_OUT: bool = {};\nconst TF_CUTOUT_LEVEL: f32 = {cutout:?};\nconst TF_SEE_THROUGH: bool = {};\nconst TF_PAINTED: bool = {};\n",
        material.cutout.is_some(),
        material.blend,
        material.painted,
    ));
    src.push_str(OBJECT_MATERIAL);
    src
}

struct GpuMaterial {
    module: wgpu::ShaderModule,
    pipelines: HashMap<Use, wgpu::RenderPipeline>,
    bind: wgpu::BindGroup,
    blend: bool,
    two_sided: bool,
    _textures: Vec<wgpu::Texture>,
}

pub(crate) struct ObjectMaterials {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    /// A plain white picture for unused slots, made on first use.
    white: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Built materials by their key.
    built: HashMap<u64, GpuMaterial>,
    /// Which material each object mesh uses, by mesh index.
    by_mesh: Vec<Option<u64>>,
    /// Whole meshes drawn with a material, by the caller's id.
    meshes: std::collections::BTreeMap<u64, GpuMesh>,
    /// Ground layers drawn with a material, in drawing order.
    ground: Vec<GroundLayer>,
    ground_layout: wgpu::BindGroupLayout,
    ground_pipeline_layout: wgpu::PipelineLayout,
    ground_sampler: wgpu::Sampler,
}

impl ObjectMaterials {
    pub(crate) fn new(device: &wgpu::Device, scene_layout: &wgpu::BindGroupLayout) -> Self {
        let mut entries = vec![wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }];
        for i in 0..MAX_IMAGES as u32 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: i + 1,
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
            label: Some("object material layout"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("object material pipeline layout"),
            bind_group_layouts: &[Some(scene_layout), Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("object material sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let ground_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground material cover layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let ground_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ground material pipeline layout"),
                bind_group_layouts: &[Some(scene_layout), Some(&layout), Some(&ground_layout)],
                immediate_size: 0,
            });
        let ground_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground cover sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            pipeline_layout,
            sampler,
            white: None,
            built: HashMap::new(),
            by_mesh: Vec::new(),
            meshes: Default::default(),
            ground: Vec::new(),
            ground_layout,
            ground_pipeline_layout,
            ground_sampler,
        }
    }

    /// Give object mesh `index` a material, or take it away with `None`.
    /// A material whose shader does not compile is refused with the reason,
    /// and the object keeps how it looked before.
    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: u32,
        material: Option<&SceneMaterial>,
    ) -> Result<(), String> {
        let i = index as usize;
        if self.by_mesh.len() <= i {
            self.by_mesh.resize(i + 1, None);
        }
        let Some(material) = material else {
            self.by_mesh[i] = None;
            self.forget_unused();
            return Ok(());
        };
        self.ensure(device, queue, material, Use::Objects)?;
        self.by_mesh[i] = Some(material.key);
        self.forget_unused();
        Ok(())
    }

    /// Build `material` and its pipeline for `kind`, if not built yet.
    fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: &SceneMaterial,
        kind: Use,
    ) -> Result<(), String> {
        if self.white.is_none() {
            let texture = upload(device, queue, 1, 1, false, &[vec![255; 4]]);
            let view = texture.create_view(&Default::default());
            self.white = Some((texture, view));
        }
        if !self.built.contains_key(&material.key) {
            let built = self.build(device, queue, material)?;
            self.built.insert(material.key, built);
        }
        let layout = match kind {
            Use::Ground => &self.ground_pipeline_layout,
            _ => &self.pipeline_layout,
        };
        let m = self.built.get_mut(&material.key).expect("just built");
        if !m.pipelines.contains_key(&kind) {
            let pipeline = make_pipeline(device, layout, m, kind);
            m.pipelines.insert(kind, pipeline);
        }
        Ok(())
    }

    /// Draw a whole mesh (`id` is the caller's) with `material`. Replaces
    /// any earlier mesh with that id. Vertices are in world space.
    pub(crate) fn set_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        vertices: &[MaterialMeshVertex],
        indices: &[u32],
        material: &SceneMaterial,
    ) -> Result<(), String> {
        self.ensure(device, queue, material, Use::Mesh)?;
        if vertices.is_empty() || indices.is_empty() {
            self.meshes.remove(&id);
        } else {
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material mesh vertices"),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material mesh indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            self.meshes.insert(
                id,
                GpuMesh {
                    vertices: vertex_buffer,
                    indices: index_buffer,
                    index_count: indices.len() as u32,
                    vertex_count: vertices.len(),
                    key: material.key,
                },
            );
        }
        self.forget_unused();
        Ok(())
    }

    /// Send new vertices for mesh `id` (after posing). False if there is no
    /// such mesh or the count differs; then call `set_mesh`.
    pub(crate) fn update_mesh_vertices(
        &self,
        queue: &wgpu::Queue,
        id: u64,
        vertices: &[MaterialMeshVertex],
    ) -> bool {
        match self.meshes.get(&id) {
            Some(m) if m.vertex_count == vertices.len() => {
                queue.write_buffer(&m.vertices, 0, bytemuck::cast_slice(vertices));
                true
            }
            _ => false,
        }
    }

    pub(crate) fn remove_mesh(&mut self, id: u64) {
        if self.meshes.remove(&id).is_some() {
            self.forget_unused();
        }
    }

    pub(crate) fn has_mesh(&self, id: u64) -> bool {
        self.meshes.contains_key(&id)
    }

    /// The ground layers drawn with a material, in order: each material and
    /// its cover (one byte per ground grid point, row by row from z = 0,
    /// `width` x `depth`), from `tf_terrain::PaintLayers::material_cover`.
    /// Replaces the earlier list. A material that fails is left out and its
    /// reason returned; the others are still drawn.
    pub(crate) fn set_ground(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        depth: u32,
        layers: &[(&SceneMaterial, &[u8])],
    ) -> Vec<String> {
        let mut problems = Vec::new();
        let mut old = std::mem::take(&mut self.ground);
        for (i, (material, cover)) in layers.iter().enumerate() {
            if cover.len() != (width * depth) as usize {
                problems.push("A ground layer's paint did not match the ground's size.".into());
                continue;
            }
            if let Err(e) = self.ensure(device, queue, material, Use::Ground) {
                problems.push(e);
                continue;
            }
            // Reuse the earlier picture in this place if it is the same size.
            let reuse = (i < old.len() && old[i].size == (width, depth)).then_some(i);
            let (texture, bind) = match reuse {
                Some(i) => {
                    let layer = old.swap_remove(i);
                    (layer.cover, layer.bind)
                }
                None => {
                    let texture = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("ground material cover"),
                        size: wgpu::Extent3d {
                            width,
                            height: depth,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::R8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    let view = texture.create_view(&Default::default());
                    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("ground material cover"),
                        layout: &self.ground_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.ground_sampler),
                            },
                        ],
                    });
                    (texture, bind)
                }
            };
            queue.write_texture(
                texture.as_image_copy(),
                cover,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width),
                    rows_per_image: Some(depth),
                },
                wgpu::Extent3d {
                    width,
                    height: depth,
                    depth_or_array_layers: 1,
                },
            );
            self.ground.push(GroundLayer {
                key: material.key,
                size: (width, depth),
                cover: texture,
                bind,
            });
        }
        self.forget_unused();
        problems
    }

    /// Draw the ground layers over the given chunks, right after the ground
    /// itself: each layer over every chunk, layer by layer.
    pub(crate) fn draw_ground<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        chunks: &[GroundDraw<'a>],
        drawn: &mut crate::Drawn,
    ) {
        for layer in &self.ground {
            let Some(m) = self.built.get(&layer.key) else {
                continue;
            };
            let Some(pipeline) = m.pipelines.get(&Use::Ground) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &m.bind, &[]);
            pass.set_bind_group(2, &layer.bind, &[]);
            for c in chunks {
                pass.set_vertex_buffer(0, c.vertices.slice(..));
                pass.set_index_buffer(c.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.index_count, 0, 0..1);
                drawn.add(c.index_count, 1);
            }
        }
    }

    /// Draw the whole meshes: solid ones, or see-through ones.
    pub(crate) fn draw_meshes<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        see_through: bool,
        drawn: &mut crate::Drawn,
    ) {
        for mesh in self.meshes.values() {
            let Some(m) = self.built.get(&mesh.key) else {
                continue;
            };
            if m.blend != see_through {
                continue;
            }
            let Some(pipeline) = m.pipelines.get(&Use::Mesh) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &m.bind, &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            drawn.add(mesh.index_count, 1);
        }
    }

    /// The ground layers' paint pictures: (width, height) each.
    pub(crate) fn ground_sizes(&self) -> Vec<(u32, u32)> {
        self.ground.iter().map(|l| l.size).collect()
    }

    /// Triangles of each whole mesh drawn with a material.
    pub(crate) fn mesh_triangles(&self) -> Vec<u64> {
        self.meshes
            .values()
            .map(|m| m.index_count as u64 / 3)
            .collect()
    }

    pub(crate) fn has(&self, index: u32) -> bool {
        matches!(self.by_mesh.get(index as usize), Some(Some(_)))
    }

    fn forget_unused(&mut self) {
        let used: Vec<u64> = self
            .by_mesh
            .iter()
            .flatten()
            .copied()
            .chain(self.meshes.values().map(|m| m.key))
            .chain(self.ground.iter().map(|g| g.key))
            .collect();
        self.built.retain(|key, _| used.contains(key));
    }

    fn build(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: &SceneMaterial,
    ) -> Result<GpuMaterial, String> {
        if material.images.len() > MAX_IMAGES {
            return Err(format!("A material can use at most {MAX_IMAGES} pictures."));
        }
        let src = object_material_shader(material);
        tf_material::wgsl::validate(&src)?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("object material shader"),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        let textures: Vec<wgpu::Texture> = material
            .images
            .iter()
            .map(|img| upload(device, queue, img.width, img.height, img.srgb, &img.mips))
            .collect();
        let views: Vec<wgpu::TextureView> = textures
            .iter()
            .map(|t| t.create_view(&Default::default()))
            .collect();
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Sampler(&self.sampler),
        }];
        let white = &self.white.as_ref().expect("made in set").1;
        for slot in 0..MAX_IMAGES {
            entries.push(wgpu::BindGroupEntry {
                binding: slot as u32 + 1,
                resource: wgpu::BindingResource::TextureView(views.get(slot).unwrap_or(white)),
            });
        }
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("object material images"),
            layout: &self.layout,
            entries: &entries,
        });
        Ok(GpuMaterial {
            module,
            pipelines: HashMap::new(),
            bind,
            blend: material.blend,
            two_sided: material.two_sided,
            _textures: textures,
        })
    }

    /// The material for mesh `index`, if it has one, and whether it blends.
    pub(crate) fn for_mesh(
        &self,
        index: u32,
    ) -> Option<(&wgpu::RenderPipeline, &wgpu::BindGroup, bool)> {
        let key = (*self.by_mesh.get(index as usize)?)?;
        let m = self.built.get(&key)?;
        Some((m.pipelines.get(&Use::Objects)?, &m.bind, m.blend))
    }
}

/// The pipeline that draws `m` for one kind of use.
fn make_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    m: &GpuMaterial,
    kind: Use,
) -> wgpu::RenderPipeline {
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
    let mesh_layouts = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<MaterialMeshVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2,
            4 => Float32x3, 5 => Float32x3
        ],
    })];
    let ground_layouts = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<TerrainVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2
        ],
    })];
    let (vs, fs, buffers): (&str, &str, &[Option<wgpu::VertexBufferLayout>]) = match kind {
        Use::Objects => ("vs_object_material", "fs_object_material", &object_layouts),
        Use::Mesh => ("vs_material_mesh", "fs_material_mesh", &mesh_layouts),
        Use::Ground => ("vs_ground_material", "fs_ground_material", &ground_layouts),
    };
    // Ground layers lie over the ground: always mixed in by their paint,
    // never writing depth, and passing where the depth is the ground's own.
    let ground = kind == Use::Ground;
    let blend = (m.blend || ground).then_some(wgpu::BlendState::ALPHA_BLENDING);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("material"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &m.module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: &m.module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: (ground || !m.two_sided).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!m.blend && !ground),
            depth_compare: Some(if ground {
                wgpu::CompareFunction::LessEqual
            } else {
                wgpu::CompareFunction::Less
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    srgb: bool,
    mips: &[Vec<u8>],
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("object material image"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::MipMajor,
        &mips.concat(),
    )
}
