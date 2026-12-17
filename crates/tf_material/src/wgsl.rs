//! The WGSL preview shader: TerraForge's own material preview, and the
//! starting point for drawing scene objects with a material.
//!
//! Lighting copies Unity URP's Lit shader (`UniversalFragmentPBR`: the
//! "minimal Cook-Torrance" direct light plus its environment reflection
//! term), so a material looks close to how it will look in Unity.

use crate::codegen::{self, CodegenError, Generated, Lang, WGSL_HELPERS};
use crate::material::Material;

/// Group 0: the frame. Group 1: the material's sampler (binding 0) and up to
/// 8 images (bindings 1..=8).
const PREVIEW: &str = r#"
struct Frame {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,   // w: time in seconds
    light_dir: vec4<f32>,    // toward the light
    light_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground: vec4<f32>,
    options: vec4<f32>,      // x: cut-out level, y: surface (0 solid, 1 see-through, 2 cut out), z: checker background, w: 1 = Painted lighting
    background_top: vec4<f32>,
    background_bottom: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var tf_sampler: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec3<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = frame.view_proj * vec4<f32>(v.pos, 1.0);
    o.world_pos = v.pos;
    o.normal = v.normal;
    o.tangent = v.tangent;
    o.uv = v.uv;
    o.color = v.color;
    return o;
}

fn tf_sky(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, -1.0, 1.0);
    let sky = mix(frame.sky_horizon.xyz, frame.sky_zenith.xyz, sqrt(max(up, 0.0)));
    return select(mix(frame.sky_horizon.xyz, frame.ground.xyz, sqrt(-up)), sky, up >= 0.0);
}

// Light from the sky around a surface facing `n` (Unity's ambient probe).
fn tf_ambient(n: vec3<f32>) -> vec3<f32> {
    return mix(frame.ground.xyz, mix(frame.sky_horizon.xyz, frame.sky_zenith.xyz, max(n.y, 0.0)), n.y * 0.5 + 0.5);
}

// Blurry reflection of the sky: rougher surfaces see a softer average.
fn tf_environment(r: vec3<f32>, perceptual_roughness: f32) -> vec3<f32> {
    let average = tf_ambient(r);
    return mix(tf_sky(r), average, sqrt(perceptual_roughness));
}

// URP Lit (UniversalFragmentPBR) with one directional light.
fn tf_urp_lit(m: Surface, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let metallic = clamp(m.metallic, 0.0, 1.0);
    let perceptual = clamp(m.roughness, 0.0, 1.0);
    let roughness = max(perceptual * perceptual, 0.0078125);
    let r2 = roughness * roughness;
    let one_minus_reflectivity = 0.96 * (1.0 - metallic);
    let reflectivity = 1.0 - one_minus_reflectivity;
    let diffuse = m.base_color * one_minus_reflectivity;
    let specular = mix(vec3<f32>(0.04), m.base_color, metallic);
    let grazing = clamp((1.0 - perceptual) + reflectivity, 0.0, 1.0);

    let l = normalize(frame.light_dir.xyz);
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let lh = clamp(dot(l, h), 0.0, 1.0);
    let d = nh * nh * (r2 - 1.0) + 1.00001;
    let spec_term = r2 / ((d * d) * max(0.1, lh * lh) * (roughness * 4.0 + 2.0));
    let direct = (diffuse + specular * spec_term) * frame.light_color.xyz * clamp(dot(n, l), 0.0, 1.0);

    let nv = clamp(dot(n, v), 0.0, 1.0);
    let f = (1.0 - nv) * (1.0 - nv) * (1.0 - nv) * (1.0 - nv);
    let reflection = tf_environment(reflect(-v, n), perceptual);
    let surface_reduction = 1.0 / (r2 + 1.0);
    let indirect = tf_ambient(n) * diffuse
        + reflection * surface_reduction * mix(specular, vec3<f32>(grazing), f);
    return direct + indirect + m.emissive;
}

@fragment
fn fs_main(i: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n_geo = normalize(i.normal);
    if (!front) {
        n_geo = -n_geo;
    }
    var s: SurfaceIn;
    s.uv = i.uv;
    s.world_pos = i.world_pos;
    s.world_normal = n_geo;
    s.view_dir = normalize(frame.camera_pos.xyz - i.world_pos);
    s.vertex_color = i.color;
    s.time = frame.camera_pos.w;
    s.light_dir = normalize(frame.light_dir.xyz);
    s.light_color = frame.light_color.xyz;
    let m = material_surface(s);

    let mode = frame.options.y;
    if (mode > 1.5 && m.opacity < frame.options.x) {
        discard;
    }
    let t = normalize(i.tangent.xyz - n_geo * dot(i.tangent.xyz, n_geo));
    let b = cross(n_geo, t) * i.tangent.w;
    let n = normalize(t * m.normal.x + b * m.normal.y + n_geo * m.normal.z);
    var color = tf_urp_lit(m, n, s.view_dir);
    if (frame.options.w > 0.5) {
        color = m.base_color + m.emissive;
    }
    let alpha = select(1.0, clamp(m.opacity, 0.0, 1.0), mode > 0.5 && mode < 1.5);
    return vec4<f32>(color, alpha);
}

struct BgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_background(@builtin(vertex_index) i: u32) -> BgOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: BgOut;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 1.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

@fragment
fn fs_background(i: BgOut) -> @location(0) vec4<f32> {
    var c = mix(frame.background_top.xyz, frame.background_bottom.xyz, i.uv.y);
    if (frame.options.z > 0.5) {
        let cell = floor(i.clip.xy / 12.0);
        let odd = (cell.x + cell.y) - 2.0 * floor((cell.x + cell.y) / 2.0);
        c = c * (0.75 + 0.5 * odd);
    }
    return vec4<f32>(c, 1.0);
}
"#;

/// The whole preview shader for a material.
pub fn preview_shader(material: &Material) -> Result<(String, Generated), CodegenError> {
    let generated = codegen::generate(material, Lang::Wgsl)?;
    let mut src = String::new();
    src.push_str(WGSL_HELPERS);
    src.push_str(tf_look::STYLISE_WGSL);
    for (i, _) in generated.images.iter().enumerate() {
        src.push_str(&format!(
            "@group(1) @binding({}) var tf_image_{i}: texture_2d<f32>;\n",
            i + 1
        ));
    }
    src.push_str(PREVIEW);
    src.push_str(&generated.function);
    Ok((src, generated))
}

/// Check WGSL the way the GPU driver will, so a bad shader is reported in
/// words instead of stopping the editor.
pub fn validate(src: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(src))?;
    Ok(())
}
