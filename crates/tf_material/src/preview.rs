//! The live material preview: draws the material on a ball, box or flat
//! square into an offscreen image the editor shows. Uses the editor's own
//! GPU device, like the 3D viewport.

use crate::codegen::ImageSlot;
use crate::image::{ImageData, ImageStore, srgb_to_linear};
use crate::material::{Material, SurfaceMode};
use crate::mesh::{self, PreviewMesh, PreviewVertex};
use crate::nodes::ImageUse;
use crate::wgsl;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use tf_core::glam::{Mat4, Quat, Vec3};
use wgpu::util::DeviceExt;

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const DISPLAY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PreviewShape {
    #[default]
    Ball,
    Box,
    Flat,
}

impl PreviewShape {
    pub const ALL: [PreviewShape; 3] = [Self::Ball, Self::Box, Self::Flat];
    pub fn label(self) -> &'static str {
        match self {
            Self::Ball => "Ball",
            Self::Box => "Box",
            Self::Flat => "Flat square",
        }
    }
}

/// How the preview is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewView {
    pub shape: PreviewShape,
    /// Turn around the object, in radians.
    pub yaw: f32,
    /// Look from above (positive) or below, in radians.
    pub pitch: f32,
    pub distance: f32,
    /// Seconds, for materials that move.
    pub time: f32,
}

impl Default for PreviewView {
    fn default() -> Self {
        Self {
            shape: PreviewShape::Ball,
            yaw: 0.0,
            pitch: 0.25,
            distance: 3.4,
            time: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    light_dir: [f32; 4],
    light_color: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    ground: [f32; 4],
    options: [f32; 4],
    background_top: [f32; 4],
    background_bottom: [f32; 4],
}

fn hex(rgb: u32) -> [f32; 4] {
    let c = |s: u32| srgb_to_linear(((rgb >> s) & 0xff) as f32 / 255.0);
    [c(16), c(8), c(0), 1.0]
}

impl FrameUniforms {
    fn new(material: &Material, view: &PreviewView, aspect: f32) -> Self {
        let eye = Vec3::new(
            view.yaw.sin() * view.pitch.cos(),
            view.pitch.sin(),
            view.yaw.cos() * view.pitch.cos(),
        ) * view.distance;
        let proj = Mat4::perspective_rh(35f32.to_radians(), aspect.max(0.01), 0.05, 100.0);
        let look = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        // The light turns with the camera, so the lit side always faces you.
        let light = Quat::from_rotation_y(view.yaw) * Vec3::new(-0.55, 0.6, 0.6).normalize();
        let mode = match material.surface {
            SurfaceMode::Solid => 0.0,
            SurfaceMode::SeeThrough => 1.0,
            SurfaceMode::CutOut => 2.0,
        };
        let checker = if material.surface == SurfaceMode::Solid {
            0.0
        } else {
            1.0
        };
        Self {
            view_proj: (proj * look).to_cols_array_2d(),
            camera_pos: eye.extend(view.time).to_array(),
            light_dir: light.extend(0.0).to_array(),
            light_color: [1.1, 1.05, 0.98, 1.0],
            sky_zenith: [0.26, 0.46, 0.80, 1.0],
            sky_horizon: [0.70, 0.78, 0.88, 1.0],
            ground: [0.20, 0.19, 0.17, 1.0],
            options: [
                material.cutout_level,
                mode,
                checker,
                if material.lighting == crate::Lighting::Painted {
                    1.0
                } else {
                    0.0
                },
            ],
            background_top: hex(0x2E333A),
            background_bottom: hex(0x1E2126),
        }
    }
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Target {
    /// Drawn into as sRGB, so lighting maths stays linear.
    color_view: wgpu::TextureView,
    /// The same pixels read as plain bytes, for egui, which expects
    /// textures that are not sRGB-aware.
    display_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    size: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Variant {
    Solid { cull: Option<wgpu::Face> },
    Blend { cull: Option<wgpu::Face> },
}

struct Compiled {
    source: String,
    module: wgpu::ShaderModule,
    pipelines: HashMap<Variant, wgpu::RenderPipeline>,
    images: Vec<ImageSlot>,
}

struct GpuImage {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub struct MaterialPreview {
    frame_buffer: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    background: wgpu::RenderPipeline,
    meshes: [GpuMesh; 3],
    defaults: HashMap<ImageUse, GpuImage>,
    images: HashMap<(String, ImageUse), GpuImage>,
    images_generation: u64,
    compiled: Option<Compiled>,
    material_bind: Option<(Vec<(String, ImageUse)>, wgpu::BindGroup)>,
    target: Option<Target>,
    /// Why the last material could not be shown, in words.
    pub error: Option<String>,
}

impl MaterialPreview {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("material preview frame"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material preview frame layout"),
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
        let frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material preview frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });
        let mut entries = vec![wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }];
        for i in 0..crate::MAX_IMAGES as u32 {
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
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material layout"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("material preview pipeline layout"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("material sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        // The background never changes, so it uses a shader of its own made
        // from the plain starting material.
        let (bg_src, _) =
            wgsl::preview_shader(&Material::new("background")).expect("starter material");
        let bg_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("material preview background"),
            source: wgpu::ShaderSource::Wgsl(bg_src.into()),
        });
        let background = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("material preview background"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &bg_module,
                entry_point: Some("vs_background"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bg_module,
                entry_point: Some("fs_background"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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

        let upload = |m: PreviewMesh| GpuMesh {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("preview mesh vertices"),
                contents: bytemuck::cast_slice(&m.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("preview mesh indices"),
                contents: bytemuck::cast_slice(&m.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: m.indices.len() as u32,
        };
        let meshes = [
            upload(mesh::sphere(64, 32)),
            // Sized so each shape fits the frame as the ball does.
            upload(mesh::cube(0.58)),
            upload(mesh::plane(0.8)),
        ];

        let mut defaults = HashMap::new();
        defaults.insert(
            ImageUse::Colour,
            upload_image(device, queue, &ImageData::solid([255; 4]), ImageUse::Colour),
        );
        defaults.insert(
            ImageUse::Data,
            upload_image(device, queue, &ImageData::solid([255; 4]), ImageUse::Data),
        );
        defaults.insert(
            ImageUse::NormalMap,
            upload_image(
                device,
                queue,
                &ImageData::solid([128, 128, 255, 255]),
                ImageUse::NormalMap,
            ),
        );

        Self {
            frame_buffer,
            frame_bind,
            material_layout,
            pipeline_layout,
            sampler,
            background,
            meshes,
            defaults,
            images: HashMap::new(),
            images_generation: u64::MAX,
            compiled: None,
            material_bind: None,
            target: None,
            error: None,
        }
    }

    /// Make the offscreen image `width` x `height`. Returns true when a new
    /// image was made (the editor must register it again).
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        let size = (width.max(1), height.max(1));
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let make = |format, usage, view_formats: &[wgpu::TextureFormat]| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("material preview target"),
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
            COLOR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            &[DISPLAY_FORMAT],
        );
        let depth = make(DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT, &[]);
        self.target = Some(Target {
            color_view: color.create_view(&Default::default()),
            display_view: color.create_view(&wgpu::TextureViewDescriptor {
                format: Some(DISPLAY_FORMAT),
                ..Default::default()
            }),
            depth_view: depth.create_view(&Default::default()),
            size,
        });
        true
    }

    /// The finished picture, for `egui_wgpu::Renderer::register_native_texture`.
    pub fn display_view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|t| &t.display_view)
    }

    /// Get the material ready to draw: build its shader if the graph changed
    /// and upload any pictures not yet on the GPU.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: &Material,
        images: &mut ImageStore,
    ) {
        let (src, generated) = match wgsl::preview_shader(material) {
            Ok(x) => x,
            Err(e) => {
                self.error = Some(e.message());
                return;
            }
        };
        if self.compiled.as_ref().is_none_or(|c| c.source != src) {
            if let Err(e) = wgsl::validate(&src) {
                // A bug in the shader writer, not something the user did.
                self.error = Some(format!(
                    "TerraForge could not build this material's shader. Please report it. Details: {e}"
                ));
                return;
            }
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("material preview"),
                source: wgpu::ShaderSource::Wgsl(src.clone().into()),
            });
            self.compiled = Some(Compiled {
                source: src,
                module,
                pipelines: HashMap::new(),
                images: generated.images,
            });
            self.material_bind = None;
        }
        self.error = None;

        if images.generation != self.images_generation {
            self.images.clear();
            self.material_bind = None;
            self.images_generation = images.generation;
        }
        let slots = &self.compiled.as_ref().expect("just compiled").images;
        let key: Vec<(String, ImageUse)> =
            slots.iter().map(|s| (s.path.clone(), s.usage)).collect();
        for (path, usage) in &key {
            if !path.is_empty()
                && !self.images.contains_key(&(path.clone(), *usage))
                && let Some(img) = images.get(path)
            {
                let gpu = upload_image(device, queue, &img, *usage);
                self.images.insert((path.clone(), *usage), gpu);
            }
        }
        // Loading may have bumped the generation; that is fine, the
        // pictures just uploaded are current.
        self.images_generation = images.generation;
        if self.material_bind.as_ref().is_none_or(|(k, _)| *k != key) {
            let views: Vec<&wgpu::TextureView> = (0..crate::MAX_IMAGES)
                .map(|i| match key.get(i) {
                    Some((path, usage)) => self
                        .images
                        .get(&(path.clone(), *usage))
                        .map(|g| &g.view)
                        .unwrap_or(&self.defaults[usage].view),
                    None => &self.defaults[&ImageUse::Colour].view,
                })
                .collect();
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            }];
            for (i, view) in views.iter().enumerate() {
                entries.push(wgpu::BindGroupEntry {
                    binding: i as u32 + 1,
                    resource: wgpu::BindingResource::TextureView(view),
                });
            }
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("material images"),
                layout: &self.material_layout,
                entries: &entries,
            });
            self.material_bind = Some((key, bind));
        }
    }

    fn pipeline(
        &mut self,
        device: &wgpu::Device,
        variant: Variant,
    ) -> Option<&wgpu::RenderPipeline> {
        let layout = &self.pipeline_layout;
        let compiled = self.compiled.as_mut()?;
        Some(compiled.pipelines.entry(variant).or_insert_with(|| {
            let (blend, depth_write, cull) = match variant {
                Variant::Solid { cull } => (None, true, cull),
                Variant::Blend { cull } => (Some(wgpu::BlendState::ALPHA_BLENDING), false, cull),
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("material preview"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &compiled.module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<PreviewVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Float32x3
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &compiled.module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        }))
    }

    /// Draw the material (call [`prepare`](Self::prepare) first).
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: &Material,
        view: &PreviewView,
    ) {
        let Some(target) = &self.target else { return };
        let aspect = target.size.0 as f32 / target.size.1 as f32;
        queue.write_buffer(
            &self.frame_buffer,
            0,
            bytemuck::bytes_of(&FrameUniforms::new(material, view, aspect)),
        );
        let back = if material.two_sided {
            None
        } else {
            Some(wgpu::Face::Back)
        };
        let variants: Vec<Variant> = match material.surface {
            SurfaceMode::SeeThrough if material.two_sided => vec![
                Variant::Blend {
                    cull: Some(wgpu::Face::Front),
                },
                Variant::Blend {
                    cull: Some(wgpu::Face::Back),
                },
            ],
            SurfaceMode::SeeThrough => vec![Variant::Blend { cull: back }],
            _ => vec![Variant::Solid { cull: back }],
        };
        let ready = self.error.is_none() && self.compiled.is_some() && self.material_bind.is_some();
        let pipelines: Vec<wgpu::RenderPipeline> = if ready {
            variants
                .into_iter()
                .filter_map(|v| self.pipeline(device, v).cloned())
                .collect()
        } else {
            Vec::new()
        };
        let target = self.target.as_ref().expect("checked above");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("material preview"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("material preview"),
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
            pass.set_bind_group(0, &self.frame_bind, &[]);
            // The background needs group 1 too; any material's will do, or
            // nothing is drawn at all if no material is ready yet.
            if let Some((_, bind)) = &self.material_bind {
                pass.set_bind_group(1, bind, &[]);
                pass.set_pipeline(&self.background);
                pass.draw(0..3, 0..1);
            }
            let mesh = &self.meshes[view.shape as usize];
            for p in &pipelines {
                pass.set_pipeline(p);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

/// Upload a picture with all its smaller copies (mipmaps), so it stays
/// smooth when far away.
fn upload_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    img: &ImageData,
    usage: ImageUse,
) -> GpuImage {
    let format = match usage {
        ImageUse::Colour => wgpu::TextureFormat::Rgba8UnormSrgb,
        _ => wgpu::TextureFormat::Rgba8Unorm,
    };
    let levels = mip_chain(img, usage == ImageUse::Colour);
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("material image"),
            size: wgpu::Extent3d {
                width: img.width.max(1),
                height: img.height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::MipMajor,
        &levels.concat(),
    );
    GpuImage {
        view: texture.create_view(&Default::default()),
        _texture: texture,
    }
}

/// Every mip level's bytes, largest first. Colour pictures are averaged as
/// light (linear), not as stored numbers, so they do not darken.
pub fn mip_chain(img: &ImageData, srgb: bool) -> Vec<Vec<u8>> {
    let mut levels = vec![img.rgba.clone()];
    let (mut w, mut h) = (img.width.max(1) as usize, img.height.max(1) as usize);
    let to_lin = |v: u8| {
        if srgb {
            srgb_to_linear(v as f32 / 255.0)
        } else {
            v as f32 / 255.0
        }
    };
    let from_lin = |v: f32| {
        let s = if srgb {
            crate::image::linear_to_srgb(v)
        } else {
            v.clamp(0.0, 1.0)
        };
        (s * 255.0 + 0.5) as u8
    };
    while w > 1 || h > 1 {
        let prev = levels.last().expect("at least one level");
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(w - 1);
                        let sy = (y * 2 + dy).min(h - 1);
                        let v = prev[(sy * w + sx) * 4 + c];
                        sum += if c == 3 { v as f32 / 255.0 } else { to_lin(v) };
                    }
                    let avg = sum / 4.0;
                    next[(y * nw + x) * 4 + c] = if c == 3 {
                        (avg.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
                    } else {
                        from_lin(avg)
                    };
                }
            }
        }
        levels.push(next);
        (w, h) = (nw, nh);
    }
    levels
}
