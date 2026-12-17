//! Turns a material graph into shader code: WGSL for TerraForge's own
//! preview and HLSL for Unity URP. Both get the same function, written once
//! here: `material_surface(s)` reads the surface point `s` and returns base
//! colour, metallic, roughness, normal, emissive and opacity.
//!
//! The graph's maths always works in TerraForge's space: texture position
//! (0, 0) at the top-left like glTF, and world directions right-handed. The
//! Unity template converts its inputs into that space before calling the
//! function, so a graph gives the same result in both places.

use crate::material::Material;
use crate::nodes::{ImageUse, MathOp, Op, PinDefault, UnaryOp, ValueType};
use crate::types::Types;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;
use tf_graph::{InPin, NodeId, OutPin};

/// The most images one material can read. Matches the preview's bindings.
pub const MAX_IMAGES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Wgsl,
    Hlsl,
}

/// An Image node the shader reads, in binding order.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageSlot {
    pub node: NodeId,
    pub path: String,
    pub usage: ImageUse,
    /// Unity texture property, such as `_Bark`.
    pub property: String,
    /// Name shown in Unity's material Inspector.
    pub label: String,
}

/// A Number or Colour the user marked "Editable in Unity".
#[derive(Clone, Debug, PartialEq)]
pub enum UnitySetting {
    Number {
        property: String,
        label: String,
        value: f32,
    },
    /// `rgb` is linear.
    Colour {
        property: String,
        label: String,
        rgb: [f32; 3],
    },
}

impl UnitySetting {
    pub fn property(&self) -> &str {
        match self {
            Self::Number { property, .. } | Self::Colour { property, .. } => property,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    /// The `material_surface` function (and nothing else).
    pub function: String,
    pub images: Vec<ImageSlot>,
    pub settings: Vec<UnitySetting>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodegenError {
    TooManyImages(usize),
}

impl CodegenError {
    pub fn message(&self) -> String {
        match self {
            Self::TooManyImages(n) => format!(
                "This material reads {n} images, and the most one material can use is {MAX_IMAGES}. Remove an Image node, or reuse one Image node for both jobs."
            ),
        }
    }
}

/// Names Unity already uses; settings get a number added if they clash.
const RESERVED: [&str; 6] = [
    "_Cutoff", "_Time", "_Surface", "_Cull", "_Color", "_MainTex",
];

/// A Unity property name from a plain name: `_` then letters and digits.
pub fn property_name(label: &str, fallback: &str, taken: &mut HashSet<String>) -> String {
    let mut base: String = label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            let first = c.next().map(|f| f.to_ascii_uppercase()).unwrap_or_default();
            std::iter::once(first).chain(c).collect::<String>()
        })
        .collect();
    if base.is_empty() || base.starts_with(|c: char| c.is_ascii_digit()) {
        base = format!("{fallback}{base}");
    }
    let mut name = format!("_{base}");
    let mut n = 2;
    while RESERVED.contains(&name.as_str()) || taken.contains(&name) {
        name = format!("_{base}{n}");
        n += 1;
    }
    taken.insert(name.clone());
    name
}

/// The nodes the output depends on, plus the output itself.
fn used_nodes(material: &Material) -> BTreeSet<NodeId> {
    let Some(out) = material.output_id() else {
        return BTreeSet::new();
    };
    let mut used = material.graph.upstream(out);
    used.insert(out);
    used
}

/// Images and Unity settings the shader will have, in order. Shared by the
/// shader text and the export manifest so the names always agree.
pub fn slots(material: &Material) -> Result<(Vec<ImageSlot>, Vec<UnitySetting>), CodegenError> {
    let used = used_nodes(material);
    let mut taken = HashSet::new();
    let mut images = Vec::new();
    let mut settings = Vec::new();
    for id in material.graph.order() {
        if !used.contains(&id) {
            continue;
        }
        let node = material.graph.node(id).expect("ordered node exists");
        match &node.kind.op {
            Op::Image {
                path,
                usage,
                unity_name,
                ..
            } => {
                let label = if unity_name.trim().is_empty() {
                    file_label(path).unwrap_or_else(|| format!("Image {}", images.len() + 1))
                } else {
                    unity_name.trim().to_string()
                };
                images.push(ImageSlot {
                    node: id,
                    path: path.clone(),
                    usage: *usage,
                    property: property_name(&label, "Image", &mut taken),
                    label,
                });
            }
            Op::Number {
                value,
                unity_setting: Some(name),
            } => settings.push(UnitySetting::Number {
                property: property_name(name, "Number", &mut taken),
                label: name.clone(),
                value: *value,
            }),
            Op::Colour {
                rgb,
                unity_setting: Some(name),
            } => settings.push(UnitySetting::Colour {
                property: property_name(name, "Colour", &mut taken),
                label: name.clone(),
                rgb: *rgb,
            }),
            _ => {}
        }
    }
    if images.len() > MAX_IMAGES {
        return Err(CodegenError::TooManyImages(images.len()));
    }
    Ok((images, settings))
}

fn file_label(path: &str) -> Option<String> {
    let stem = std::path::Path::new(path).file_stem()?.to_str()?;
    (!stem.is_empty()).then(|| stem.to_string())
}

struct Emit {
    lang: Lang,
}

impl Emit {
    fn ty(&self, t: ValueType) -> &'static str {
        match (self.lang, t) {
            (Lang::Wgsl, ValueType::Float) => "f32",
            (Lang::Wgsl, ValueType::Vec2) => "vec2<f32>",
            (Lang::Wgsl, ValueType::Vec3) => "vec3<f32>",
            (Lang::Hlsl, ValueType::Float) => "float",
            (Lang::Hlsl, ValueType::Vec2) => "float2",
            (Lang::Hlsl, ValueType::Vec3) => "float3",
        }
    }

    fn num(x: f32) -> String {
        let x = if x.is_finite() { x } else { 0.0 };
        let s = format!("{x:?}");
        if s.contains('.') || s.contains('e') {
            s
        } else {
            format!("{s}.0")
        }
    }

    fn lit(&self, v: [f32; 3], t: ValueType) -> String {
        match t {
            // A bare WGSL number is "abstract" and may not reach run-time
            // maths on its own, so give it a type.
            ValueType::Float if self.lang == Lang::Wgsl => format!("{}f", Self::num(v[0])),
            ValueType::Float => Self::num(v[0]),
            _ => {
                let parts: Vec<String> = v[..t.width()].iter().map(|&x| Self::num(x)).collect();
                format!("{}({})", self.ty(t), parts.join(", "))
            }
        }
    }

    /// Turn expression `e` of type `from` into type `to`.
    fn conv(&self, e: &str, from: ValueType, to: ValueType) -> String {
        use ValueType::*;
        match (from, to) {
            (a, b) if a == b => e.to_string(),
            (Float, v) => match self.lang {
                Lang::Wgsl => format!("{}({e})", self.ty(v)),
                Lang::Hlsl => format!("(({})({e}))", self.ty(v)),
            },
            (_, Float) => format!("({e}).x"),
            (Vec3, Vec2) => format!("({e}).xy"),
            (Vec2, Vec3) => format!("{}({e}, 0.0)", self.ty(Vec3)),
            _ => unreachable!(),
        }
    }

    fn decl(&self, out: &mut String, name: &str, t: &str, expr: &str) {
        match self.lang {
            Lang::Wgsl => writeln!(out, "    let {name}: {t} = {expr};"),
            Lang::Hlsl => writeln!(out, "    {t} {name} = {expr};"),
        }
        .expect("writing to a string");
    }

    fn fract(&self) -> &'static str {
        match self.lang {
            Lang::Wgsl => "fract",
            Lang::Hlsl => "frac",
        }
    }

    fn mix(&self) -> &'static str {
        match self.lang {
            Lang::Wgsl => "mix",
            Lang::Hlsl => "lerp",
        }
    }
}

fn var(pin: OutPin) -> String {
    format!("n{}_{}", pin.node.0, pin.pin)
}

/// Write the `material_surface` function for `lang`.
pub fn generate(material: &Material, lang: Lang) -> Result<Generated, CodegenError> {
    let graph = &material.graph;
    let types = Types::resolve(graph);
    let used = used_nodes(material);
    let (images, settings) = slots(material)?;
    let e = Emit { lang };
    let mut body = String::new();
    let mut output_lines = String::new();

    for id in graph.order() {
        if !used.contains(&id) {
            continue;
        }
        let node = graph.node(id).expect("ordered node exists");
        let op = &node.kind.op;
        let input = |i: usize| -> String {
            let pin = InPin { node: id, pin: i };
            let want = types.input(graph, pin);
            match graph.source(pin) {
                Some(src) => e.conv(&var(src), types.output(src), want),
                None => match op.inputs()[i].default {
                    PinDefault::Value(_) => e.lit(node.kind.input_value(i), want),
                    PinDefault::MeshUv => e.conv("s.uv", ValueType::Vec2, want),
                    PinDefault::FlatNormal => e.lit([0.0, 0.0, 1.0], want),
                    PinDefault::SurfaceLight => e.conv(
                        "tfl_light_amount(s.world_normal, s.light_dir, 0.0)",
                        ValueType::Float,
                        want,
                    ),
                },
            }
        };
        let out_ty = |k: usize| types.output(OutPin { node: id, pin: k });
        let o = |k: usize| var(OutPin { node: id, pin: k });
        macro_rules! set {
            ($k:expr, $expr:expr $(,)?) => {{
                let k = $k;
                let expr: String = $expr;
                e.decl(&mut body, &o(k), e.ty(out_ty(k)), &expr);
            }};
        }
        let any = types.any(id);
        let setting_property = |id: NodeId| {
            settings
                .iter()
                .zip(setting_nodes(material, &used))
                .find(|(_, n)| *n == id)
                .map(|(s, _)| s.property().to_string())
        };
        match op {
            Op::Output => {
                let names = [
                    "base_color",
                    "metallic",
                    "roughness",
                    "normal",
                    "emissive",
                    "opacity",
                ];
                for (k, name) in names.iter().enumerate() {
                    writeln!(output_lines, "    o.{name} = {};", input(k)).expect("string");
                }
            }
            Op::Number { value, .. } => {
                let expr = match (lang, setting_property(id)) {
                    (Lang::Hlsl, Some(p)) => p,
                    _ => Emit::num(*value),
                };
                set!(0, expr);
            }
            Op::Colour { rgb, .. } => {
                let expr = match (lang, setting_property(id)) {
                    (Lang::Hlsl, Some(p)) => format!("{p}.rgb"),
                    _ => e.lit(*rgb, ValueType::Vec3),
                };
                set!(0, expr);
            }
            Op::Image {
                usage, strength, ..
            } => {
                let slot = images
                    .iter()
                    .position(|s| s.node == id)
                    .expect("image has a slot");
                let uv = input(0);
                let sample = match lang {
                    Lang::Wgsl => format!("textureSample(tf_image_{slot}, tf_sampler, {uv})"),
                    Lang::Hlsl => {
                        let p = &images[slot].property;
                        format!("SAMPLE_TEXTURE2D({p}, sampler{p}, tf_tex_uv({uv}))")
                    }
                };
                let s = format!("n{}_s", id.0);
                let t4 = match lang {
                    Lang::Wgsl => "vec4<f32>",
                    Lang::Hlsl => "float4",
                };
                e.decl(&mut body, &s, t4, &sample);
                match usage {
                    ImageUse::NormalMap => {
                        set!(
                            0,
                            format!("tf_unpack_normal({s}, {})", Emit::num(*strength))
                        );
                        set!(1, "1.0".into());
                    }
                    _ => {
                        set!(0, format!("{s}.xyz"));
                        set!(1, format!("{s}.w"));
                    }
                }
            }
            Op::TexturePosition { tiling, offset } => set!(
                0,
                format!(
                    "s.uv * {} + {}",
                    e.lit([tiling[0], tiling[1], 0.0], ValueType::Vec2),
                    e.lit([offset[0], offset[1], 0.0], ValueType::Vec2)
                ),
            ),
            Op::Time { speed } => set!(0, format!("s.time * {}", Emit::num(*speed))),
            Op::Maths(m) => {
                let (a, b) = (input(0), input(1));
                set!(
                    0,
                    match m {
                        MathOp::Add => format!("({a} + {b})"),
                        MathOp::Subtract => format!("({a} - {b})"),
                        MathOp::Multiply => format!("({a} * {b})"),
                        MathOp::Divide => format!("({a} / {b})"),
                        MathOp::Power => format!("pow({a}, {b})"),
                        MathOp::Min => format!("min({a}, {b})"),
                        MathOp::Max => format!("max({a}, {b})"),
                    },
                );
            }
            Op::Single(u) => {
                let a = input(0);
                set!(
                    0,
                    match u {
                        UnaryOp::OneMinus => format!("(1.0 - {a})"),
                        UnaryOp::Absolute => format!("abs({a})"),
                        UnaryOp::Sine => format!("sin({a})"),
                        UnaryOp::Fraction => format!("{}({a})", e.fract()),
                        UnaryOp::Floor => format!("floor({a})"),
                        UnaryOp::Negate => format!("(-{a})"),
                        UnaryOp::Saturate => format!("saturate({a})"),
                        UnaryOp::Normalize if any == ValueType::Float => format!("sign({a})"),
                        UnaryOp::Normalize => match (lang, any) {
                            (Lang::Wgsl, ValueType::Vec2) => format!("tf_safe_normalize2({a})"),
                            (Lang::Wgsl, _) => format!("tf_safe_normalize3({a})"),
                            (Lang::Hlsl, _) => format!("tf_safe_normalize({a})"),
                        },
                    },
                );
            }
            Op::Blend => set!(
                0,
                format!("{}({}, {}, {})", e.mix(), input(0), input(1), input(2))
            ),
            Op::Fresnel => set!(
                0,
                format!(
                    "pow(1.0 - saturate(dot(s.world_normal, s.view_dir)), max({}, 0.0001))",
                    input(0)
                ),
            ),
            Op::Split => {
                let c = input(0);
                set!(0, format!("({c}).x"));
                set!(1, format!("({c}).y"));
                set!(2, format!("({c}).z"));
            }
            Op::Combine => set!(
                0,
                format!(
                    "{}({}, {}, {})",
                    e.ty(ValueType::Vec3),
                    input(0),
                    input(1),
                    input(2)
                ),
            ),
            Op::Slide => set!(0, format!("({} + {} * s.time)", input(0), input(1))),
            Op::Noise => set!(0, format!("tf_noise({} * {})", input(0), input(1))),
            Op::WorldPosition => set!(0, "s.world_pos".into()),
            Op::WorldNormal => set!(0, "s.world_normal".into()),
            Op::ViewDirection => set!(0, "s.view_dir".into()),
            Op::VertexColour => set!(0, "s.vertex_color".into()),
            Op::Clamp => set!(
                0,
                format!("clamp({}, {}, {})", input(0), input(1), input(2))
            ),
            Op::Step => set!(0, format!("step({}, {})", input(0), input(1))),
            Op::SoftStep => set!(
                0,
                format!("smoothstep({}, {}, {})", input(0), input(1), input(2))
            ),
            Op::Dot => set!(0, format!("dot({}, {})", input(0), input(1))),
            Op::Desaturate => {
                let c = input(0);
                let w = e.lit([0.299, 0.587, 0.114], ValueType::Vec3);
                let t3 = e.ty(ValueType::Vec3);
                let grey = match lang {
                    Lang::Wgsl => format!("{t3}(dot({c}, {w}))"),
                    Lang::Hlsl => format!("(({t3})dot({c}, {w}))"),
                };
                set!(0, format!("{}({c}, {grey}, {})", e.mix(), input(1)));
            }
            Op::LightOnSurface => {
                set!(
                    0,
                    format!(
                        "tfl_light_amount(s.world_normal, s.light_dir, {})",
                        input(0)
                    )
                );
                set!(1, "s.light_color".into());
            }
            Op::ToonSteps => set!(
                0,
                format!("tfl_toon({}, {}, {})", input(0), input(1), input(2))
            ),
            Op::Hatching => set!(
                0,
                format!(
                    "tfl_hatch({}, {} * {}, {}, {})",
                    input(0),
                    input(1),
                    input(2),
                    input(3),
                    input(4)
                )
            ),
            Op::PaperGrain => set!(
                0,
                format!("tfl_paper({} * {}, {})", input(0), input(1), input(2))
            ),
            Op::InkEdge => set!(
                0,
                format!(
                    "tfl_ink_edge(s.world_normal, s.view_dir, {}, {})",
                    input(0),
                    input(1)
                )
            ),
            Op::PaintedRamp => set!(
                0,
                format!(
                    "tfl_ramp3({}, {}, {}, {}, {})",
                    input(0),
                    input(1),
                    input(2),
                    input(3),
                    input(4)
                )
            ),
        }
    }

    let mut function = String::new();
    match lang {
        Lang::Wgsl => {
            function.push_str("fn material_surface(s: SurfaceIn) -> Surface {\n");
            function.push_str(&body);
            function.push_str("    var o: Surface;\n");
            function.push_str(&output_lines);
            function.push_str("    return o;\n}\n");
        }
        Lang::Hlsl => {
            function.push_str("TFSurface tf_material_surface(TFSurfaceIn s)\n{\n");
            function.push_str(&body);
            function.push_str("    TFSurface o;\n");
            function.push_str(&output_lines);
            function.push_str("    return o;\n}\n");
        }
    }
    Ok(Generated {
        function,
        images,
        settings,
    })
}

/// The nodes behind `slots`'s settings, in the same order.
fn setting_nodes(material: &Material, used: &BTreeSet<NodeId>) -> Vec<NodeId> {
    material
        .graph
        .order()
        .into_iter()
        .filter(|id| used.contains(id))
        .filter(|id| {
            matches!(
                material.graph.node(*id).map(|n| &n.kind.op),
                Some(
                    Op::Number {
                        unity_setting: Some(_),
                        ..
                    } | Op::Colour {
                        unity_setting: Some(_),
                        ..
                    }
                )
            )
        })
        .collect()
}

/// True when the material uses a painted or ink node, which call the
/// `tfl_` helpers from `tf_look` (stylise.wgsl, TerraForgeStylise.hlsl).
pub fn uses_painted_nodes(material: &Material) -> bool {
    let used = used_nodes(material);
    material.graph.nodes().iter().any(|n| {
        used.contains(&n.id)
            && (matches!(
                n.kind.op,
                Op::LightOnSurface
                    | Op::ToonSteps
                    | Op::Hatching
                    | Op::PaperGrain
                    | Op::InkEdge
                    | Op::PaintedRamp
            ) || n
                .kind
                .op
                .inputs()
                .iter()
                .any(|i| i.default == PinDefault::SurfaceLight))
    })
}

/// Helper functions every generated WGSL function may call.
pub const WGSL_HELPERS: &str = r#"
struct SurfaceIn {
    uv: vec2<f32>,
    world_pos: vec3<f32>,
    world_normal: vec3<f32>,
    view_dir: vec3<f32>,
    vertex_color: vec3<f32>,
    time: f32,
    // Toward the sun, and its colour with shadows (for the painted nodes).
    light_dir: vec3<f32>,
    light_color: vec3<f32>,
};

struct Surface {
    base_color: vec3<f32>,
    metallic: f32,
    roughness: f32,
    normal: vec3<f32>,
    emissive: vec3<f32>,
    opacity: f32,
};

fn tf_hash12(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn tf_value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(tf_hash12(i), tf_hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(tf_hash12(i + vec2<f32>(0.0, 1.0)), tf_hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

fn tf_noise(p: vec2<f32>) -> f32 {
    var q = p;
    var sum = 0.0;
    var amp = 0.5;
    for (var k = 0; k < 4; k = k + 1) {
        sum = sum + tf_value_noise(q) * amp;
        q = q * 2.03 + vec2<f32>(17.0, 9.0);
        amp = amp * 0.5;
    }
    return sum / 0.9375;
}

fn tf_unpack_normal(p: vec4<f32>, strength: f32) -> vec3<f32> {
    var n = p.xyz * 2.0 - 1.0;
    n = vec3<f32>(n.xy * strength, n.z);
    return normalize(n);
}

fn tf_safe_normalize2(v: vec2<f32>) -> vec2<f32> {
    let l = length(v);
    return select(v, v / l, l > 0.0);
}

fn tf_safe_normalize3(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    return select(v, v / l, l > 0.0);
}
"#;

/// Helper functions every generated HLSL function may call. Needs Unity's
/// Core.hlsl (for SAMPLE_TEXTURE2D and UnpackNormalScale) included first.
pub const HLSL_HELPERS: &str = r#"
struct TFSurfaceIn
{
    float2 uv;            // TerraForge texture position: (0, 0) is the top-left
    float3 world_pos;     // TerraForge space (x mirrored from Unity)
    float3 world_normal;
    float3 view_dir;
    float3 vertex_color;
    float time;
    float3 light_dir;     // toward the sun, TerraForge space
    float3 light_color;   // the sun's colour, with shadows in the lit pass
};

struct TFSurface
{
    float3 base_color;
    float metallic;
    float roughness;
    float3 normal;        // tangent space, green up (same in TerraForge and Unity)
    float3 emissive;
    float opacity;
};

// Unity pictures start at the bottom row; TerraForge's at the top.
float2 tf_tex_uv(float2 uv) { return float2(uv.x, 1.0 - uv.y); }

// Unity = (-x, y, z) of TerraForge (export-notes.md section 0.1a).
float3 tf_space(float3 v) { return float3(-v.x, v.y, v.z); }

float tf_hash12(float2 p)
{
    float2 q = frac(p * float2(0.1031, 0.1030));
    float2 r = q + dot(q, q.yx + 33.33);
    return frac((r.x + r.y) * r.x);
}

float tf_value_noise(float2 p)
{
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(tf_hash12(i), tf_hash12(i + float2(1.0, 0.0)), u.x),
        lerp(tf_hash12(i + float2(0.0, 1.0)), tf_hash12(i + float2(1.0, 1.0)), u.x),
        u.y);
}

float tf_noise(float2 p)
{
    float2 q = p;
    float sum = 0.0;
    float amp = 0.5;
    [unroll] for (int k = 0; k < 4; k++)
    {
        sum += tf_value_noise(q) * amp;
        q = q * 2.03 + float2(17.0, 9.0);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

float3 tf_unpack_normal(float4 p, float strength)
{
    return normalize(UnpackNormalScale(p, strength));
}

float2 tf_safe_normalize(float2 v) { float l = length(v); return l > 0.0 ? v / l : v; }
float3 tf_safe_normalize(float3 v) { float l = length(v); return l > 0.0 ? v / l : v; }
"#;
