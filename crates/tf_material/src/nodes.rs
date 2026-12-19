//! The material nodes: what each one is called, what goes in and out, and
//! the plain words shown when you hover over it.

use serde::{Deserialize, Serialize};
use tf_graph::NodeKind;

/// What kind of value travels along a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ValueType {
    /// One number, such as roughness.
    Float,
    /// Two numbers, such as a texture position (UV).
    Vec2,
    /// Three numbers: a colour or a direction.
    Vec3,
}

impl ValueType {
    pub fn width(self) -> usize {
        match self {
            Self::Float => 1,
            Self::Vec2 => 2,
            Self::Vec3 => 3,
        }
    }

    /// Plain name for hover cards.
    pub fn label(self) -> &'static str {
        match self {
            Self::Float => "1 number",
            Self::Vec2 => "2 numbers (like a texture position)",
            Self::Vec3 => "3 numbers (a colour or a direction)",
        }
    }
}

/// The type a pin accepts or gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinType {
    Fixed(ValueType),
    /// Takes whatever is linked to it. Every `Any` pin of a node shares one
    /// type: the widest of what is linked in.
    Any,
}

/// What an input uses when nothing is linked to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PinDefault {
    /// The number or colour stored on the node (editable in the Inspector).
    Value([f32; 3]),
    /// The mesh's own texture position.
    MeshUv,
    /// A flat surface: the normal pointing straight out (0, 0, 1).
    FlatNormal,
    /// How much light reaches this point of the surface (0 in shadow, 1 lit).
    SurfaceLight,
}

#[derive(Clone, Copy, Debug)]
pub struct InputInfo {
    pub name: &'static str,
    pub help: &'static str,
    pub ty: PinType,
    pub default: PinDefault,
}

#[derive(Clone, Copy, Debug)]
pub struct OutputInfo {
    pub name: &'static str,
    pub help: &'static str,
    pub ty: PinType,
}

/// How an image file is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageUse {
    /// A picture of colours (sRGB): base colour, glow colour.
    #[default]
    Colour,
    /// Numbers stored as grey or channels (linear): roughness, metallic, masks.
    Data,
    /// A normal map (bumps), blue-purple, OpenGL style (green up), like glTF and Unity.
    NormalMap,
}

impl ImageUse {
    pub const ALL: [ImageUse; 3] = [Self::Colour, Self::Data, Self::NormalMap];

    pub fn label(self) -> &'static str {
        match self {
            Self::Colour => "Colour picture",
            Self::Data => "Numbers (mask, roughness)",
            Self::NormalMap => "Normal map (bumps)",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Colour => "A normal picture of colours, like a photo or a painted texture.",
            Self::Data => {
                "Grey or channel values that are numbers, not colours: masks, roughness, metallic. Read without colour correction."
            }
            Self::NormalMap => {
                "A blue-purple picture that stores small bumps. Gives the Normal input of the Material output its detail."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Min,
    Max,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    OneMinus,
    Absolute,
    Sine,
    Fraction,
    Floor,
    Negate,
    Normalize,
    Saturate,
}

/// What a node does, and the settings that are not inputs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Output,
    Number {
        value: f32,
        /// Some(name): shown as an editable setting on the Unity material.
        unity_setting: Option<String>,
    },
    Colour {
        /// Linear RGB.
        rgb: [f32; 3],
        unity_setting: Option<String>,
    },
    Image {
        /// Path to the picture, as chosen (absolute, or relative to where TerraForge runs).
        path: String,
        usage: ImageUse,
        /// Bump strength for normal maps.
        strength: f32,
        /// Name of the texture setting in Unity.
        unity_name: String,
    },
    TexturePosition {
        tiling: [f32; 2],
        offset: [f32; 2],
    },
    Time {
        speed: f32,
    },
    Maths(MathOp),
    Single(UnaryOp),
    Blend,
    Fresnel,
    Split,
    Combine,
    Slide,
    Noise,
    WorldPosition,
    WorldNormal,
    ViewDirection,
    VertexColour,
    Clamp,
    Step,
    SoftStep,
    Dot,
    Desaturate,
    /// How much sun reaches the surface, and the sun's colour.
    LightOnSurface,
    /// Light in a few flat bands (toon or cel shading).
    ToonSteps,
    /// Pen lines that get denser where the light is low.
    Hatching,
    PaperGrain,
    /// A dark line where the surface turns away from the camera.
    InkEdge,
    /// Shadow, middle and light colours chosen by the light.
    PaintedRamp,
}

/// One node in a material graph: what it does plus the values its inputs
/// use when nothing is linked to them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatNode {
    pub op: Op,
    /// One entry per input. Only inputs with [`PinDefault::Value`] use it.
    pub inputs: Vec<[f32; 3]>,
}

impl NodeKind for MatNode {
    fn input_count(&self) -> usize {
        self.op.inputs().len()
    }
    fn output_count(&self) -> usize {
        self.op.outputs().len()
    }
    fn removable(&self) -> bool {
        self.op != Op::Output
    }
    fn takes_settings_of(&self, other: &Self) -> bool {
        std::mem::discriminant(&self.op) == std::mem::discriminant(&other.op)
    }
}

impl MatNode {
    pub fn new(op: Op) -> Self {
        let inputs = op
            .inputs()
            .iter()
            .map(|i| match i.default {
                PinDefault::Value(v) => v,
                _ => [0.0; 3],
            })
            .collect();
        Self { op, inputs }
    }

    /// The stored value of input `i`, or its starting value if the node was
    /// saved by an older version with fewer inputs.
    pub fn input_value(&self, i: usize) -> [f32; 3] {
        self.inputs.get(i).copied().unwrap_or_else(|| {
            match self.op.inputs().get(i).map(|p| p.default) {
                Some(PinDefault::Value(v)) => v,
                _ => [0.0; 3],
            }
        })
    }
}

/// Which group a node is listed under when adding nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Inputs,
    Maths,
    Surface,
    Painted,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inputs => "Values and pictures",
            Self::Maths => "Maths and mixing",
            Self::Surface => "Surface and scene",
            Self::Painted => "Painted and ink",
        }
    }
}

/// An entry in the "Add node" list.
pub struct Catalogue {
    pub op: Op,
    pub group: Group,
    /// Shown only after "Show more nodes".
    pub advanced: bool,
}

const fn f(v: f32) -> PinDefault {
    PinDefault::Value([v, v, v])
}

const fn ip(name: &'static str, help: &'static str, ty: PinType, default: PinDefault) -> InputInfo {
    InputInfo {
        name,
        help,
        ty,
        default,
    }
}

const fn op_(name: &'static str, help: &'static str, ty: PinType) -> OutputInfo {
    OutputInfo { name, help, ty }
}

const F: PinType = PinType::Fixed(ValueType::Float);
const V2: PinType = PinType::Fixed(ValueType::Vec2);
const V3: PinType = PinType::Fixed(ValueType::Vec3);
const ANY: PinType = PinType::Any;

const OUT_RESULT: [OutputInfo; 1] = [op_("Result", "The answer.", ANY)];

impl Op {
    /// Every node, in the order the "Add node" list shows them.
    pub fn catalogue() -> Vec<Catalogue> {
        use Group::*;
        let e = |op, group, advanced| Catalogue {
            op,
            group,
            advanced,
        };
        vec![
            e(
                Op::Number {
                    value: 0.5,
                    unity_setting: None,
                },
                Inputs,
                false,
            ),
            e(
                Op::Colour {
                    rgb: [0.5, 0.5, 0.5],
                    unity_setting: None,
                },
                Inputs,
                false,
            ),
            e(
                Op::Image {
                    path: String::new(),
                    usage: ImageUse::Colour,
                    strength: 1.0,
                    unity_name: String::new(),
                },
                Inputs,
                false,
            ),
            e(
                Op::TexturePosition {
                    tiling: [1.0, 1.0],
                    offset: [0.0, 0.0],
                },
                Inputs,
                false,
            ),
            e(Op::Time { speed: 1.0 }, Inputs, false),
            e(Op::Maths(MathOp::Add), Maths, false),
            e(Op::Maths(MathOp::Subtract), Maths, false),
            e(Op::Maths(MathOp::Multiply), Maths, false),
            e(Op::Maths(MathOp::Divide), Maths, false),
            e(Op::Blend, Maths, false),
            e(Op::Fresnel, Surface, false),
            e(Op::Noise, Inputs, true),
            e(Op::Slide, Inputs, true),
            e(Op::VertexColour, Inputs, true),
            e(Op::Maths(MathOp::Power), Maths, true),
            e(Op::Maths(MathOp::Min), Maths, true),
            e(Op::Maths(MathOp::Max), Maths, true),
            e(Op::Single(UnaryOp::OneMinus), Maths, true),
            e(Op::Single(UnaryOp::Absolute), Maths, true),
            e(Op::Single(UnaryOp::Negate), Maths, true),
            e(Op::Single(UnaryOp::Saturate), Maths, true),
            e(Op::Clamp, Maths, true),
            e(Op::Step, Maths, true),
            e(Op::SoftStep, Maths, true),
            e(Op::Single(UnaryOp::Sine), Maths, true),
            e(Op::Single(UnaryOp::Fraction), Maths, true),
            e(Op::Single(UnaryOp::Floor), Maths, true),
            e(Op::Single(UnaryOp::Normalize), Maths, true),
            e(Op::Dot, Maths, true),
            e(Op::Split, Maths, true),
            e(Op::Combine, Maths, true),
            e(Op::Desaturate, Maths, true),
            e(Op::WorldPosition, Surface, true),
            e(Op::WorldNormal, Surface, true),
            e(Op::ViewDirection, Surface, true),
            e(Op::LightOnSurface, Painted, true),
            e(Op::PaintedRamp, Painted, true),
            e(Op::ToonSteps, Painted, true),
            e(Op::Hatching, Painted, true),
            e(Op::InkEdge, Painted, true),
            e(Op::PaperGrain, Painted, true),
        ]
    }

    /// Plain, literal name.
    pub fn title(&self) -> &'static str {
        match self {
            Op::Output => "Material output",
            Op::Number { .. } => "Number",
            Op::Colour { .. } => "Colour",
            Op::Image { .. } => "Image",
            Op::TexturePosition { .. } => "Texture position (UV)",
            Op::Time { .. } => "Time",
            Op::Maths(m) => match m {
                MathOp::Add => "Add",
                MathOp::Subtract => "Subtract",
                MathOp::Multiply => "Multiply",
                MathOp::Divide => "Divide",
                MathOp::Power => "Power",
                MathOp::Min => "Smaller of two",
                MathOp::Max => "Larger of two",
            },
            Op::Single(u) => match u {
                UnaryOp::OneMinus => "One minus",
                UnaryOp::Absolute => "Remove minus sign",
                UnaryOp::Sine => "Wave (sine)",
                UnaryOp::Fraction => "Repeat 0 to 1",
                UnaryOp::Floor => "Round down",
                UnaryOp::Negate => "Flip sign",
                UnaryOp::Normalize => "Make length 1",
                UnaryOp::Saturate => "Keep between 0 and 1",
            },
            Op::Blend => "Blend between two",
            Op::Fresnel => "Edge glow (Fresnel)",
            Op::Split => "Split into R, G, B",
            Op::Combine => "Combine R, G, B",
            Op::Slide => "Slide over time",
            Op::Noise => "Cloudy noise",
            Op::WorldPosition => "Position in the world",
            Op::WorldNormal => "Surface direction",
            Op::ViewDirection => "Direction to the camera",
            Op::VertexColour => "Vertex colour",
            Op::Clamp => "Keep between",
            Op::Step => "Hard step",
            Op::SoftStep => "Soft step",
            Op::Dot => "Dot product",
            Op::Desaturate => "Remove colour",
            Op::LightOnSurface => "Light on surface",
            Op::ToonSteps => "Light in bands (toon)",
            Op::Hatching => "Hatching",
            Op::PaperGrain => "Paper grain",
            Op::InkEdge => "Ink outline (edge line)",
            Op::PaintedRamp => "Painted colours by light",
        }
    }

    /// One sentence for the hover card.
    pub fn help(&self) -> &'static str {
        match self {
            Op::Output => {
                "The finished surface. Whatever is linked here is what the object looks like. Every material has exactly one."
            }
            Op::Number { .. } => "One number that you type in.",
            Op::Colour { .. } => "One colour that you pick.",
            Op::Image { .. } => "Reads colours or numbers from a picture file (a texture).",
            Op::TexturePosition { .. } => {
                "Where on the picture each point of the surface reads from (UV). Change Repeat to tile a picture more often."
            }
            Op::Time { .. } => {
                "Seconds since the preview started. Use it to make things move. Stands still when Reduce motion is on."
            }
            Op::Maths(m) => match m {
                MathOp::Add => "A plus B.",
                MathOp::Subtract => "A minus B.",
                MathOp::Multiply => {
                    "A times B. Multiplying a colour by a number makes it darker (below 1) or brighter (above 1)."
                }
                MathOp::Divide => "A divided by B.",
                MathOp::Power => {
                    "A to the power of B. Makes gradients sharper (B above 1) or softer."
                }
                MathOp::Min => "The smaller of A and B.",
                MathOp::Max => "The larger of A and B.",
            },
            Op::Single(u) => match u {
                UnaryOp::OneMinus => {
                    "1 minus the value. Turns black into white and white into black."
                }
                UnaryOp::Absolute => "Makes negative numbers positive.",
                UnaryOp::Sine => "A smooth wave between -1 and 1. Feed it Time to make a pulse.",
                UnaryOp::Fraction => {
                    "Keeps only the part after the decimal point, so values repeat from 0 to 1."
                }
                UnaryOp::Floor => "Rounds down to a whole number.",
                UnaryOp::Negate => "Turns plus into minus and minus into plus.",
                UnaryOp::Normalize => "Keeps the direction but makes the length exactly 1.",
                UnaryOp::Saturate => "Anything below 0 becomes 0 and anything above 1 becomes 1.",
            },
            Op::Blend => {
                "Mixes A and B. Amount 0 gives A, 1 gives B, 0.5 gives half of each (lerp)."
            }
            Op::Fresnel => {
                "1 at the edges of an object, where the surface turns away from the camera, and 0 where it faces you."
            }
            Op::Split => "Takes the three parts of a colour or direction apart.",
            Op::Combine => "Puts three numbers together into a colour or direction.",
            Op::Slide => {
                "Moves a texture position steadily over time (panner), for flowing water or scrolling."
            }
            Op::Noise => {
                "Soft, cloudy grey patterns between 0 and 1. Size sets how many clouds fit across."
            }
            Op::WorldPosition => "Where the point is in the scene, in metres.",
            Op::WorldNormal => {
                "Which way the surface faces in the scene (its normal). Up is (0, 1, 0)."
            }
            Op::ViewDirection => "Direction from the surface to the camera.",
            Op::VertexColour => {
                "Colour painted on the mesh's corners (vertex colour). White if the mesh has none."
            }
            Op::Clamp => "Keeps the value between Lowest and Highest.",
            Op::Step => "0 below Edge, 1 at or above Edge. A sharp cut.",
            Op::SoftStep => "0 below Start, 1 above End, and a smooth ramp between (smoothstep).",
            Op::Dot => {
                "How much two directions point the same way: 1 same, 0 at right angles, -1 opposite."
            }
            Op::Desaturate => "Moves a colour toward grey. Amount 1 is fully grey.",
            Op::LightOnSurface => {
                "How much sunlight reaches the surface: 0 in shade, 1 facing the sun. Cloud and object shadows included in Unity."
            }
            Op::ToonSteps => {
                "Turns smooth light into a few flat bands, like a cartoon. Feed it Light on surface."
            }
            Op::Hatching => {
                "Pen lines drawn across the surface: none where it is bright, crossing lines where it is dark. 1 is ink."
            }
            Op::PaperGrain => {
                "The texture of rough paper, around 1. Multiply a colour by it to make it look printed."
            }
            Op::InkEdge => {
                "1 where the surface turns away from the camera, for a drawn outline on the object itself."
            }
            Op::PaintedRamp => {
                "Picks a shadow, middle or light colour by how lit the surface is, for painted shading. Set the material's Lighting to Painted."
            }
        }
    }

    pub fn inputs(&self) -> &'static [InputInfo] {
        const OUTPUT: [InputInfo; 6] = [
            ip(
                "Base colour",
                "The main colour of the surface (albedo).",
                V3,
                PinDefault::Value([0.8, 0.8, 0.8]),
            ),
            ip(
                "Metallic",
                "0 for most things, 1 for bare metal.",
                F,
                f(0.0),
            ),
            ip(
                "Roughness",
                "0 is a sharp mirror shine, 1 is matte like chalk.",
                F,
                f(0.5),
            ),
            ip(
                "Normal",
                "Small bumps, usually from a normal map Image. Leave empty for a smooth surface.",
                V3,
                PinDefault::FlatNormal,
            ),
            ip(
                "Emissive (glow)",
                "Light the surface gives off by itself. Black is none.",
                V3,
                f(0.0),
            ),
            ip(
                "Opacity",
                "1 is solid, 0 is invisible. Used when the material's Surface is See-through or Cut out.",
                F,
                f(1.0),
            ),
        ];
        const UV_IN: InputInfo = ip(
            "UV",
            "Where on the picture to read. Empty uses the mesh's own texture position.",
            V2,
            PinDefault::MeshUv,
        );
        const AB: [InputInfo; 2] = [
            ip("A", "First value.", ANY, f(0.0)),
            ip("B", "Second value.", ANY, f(1.0)),
        ];
        const ADD: [InputInfo; 2] = [
            ip("A", "First value.", ANY, f(0.0)),
            ip("B", "Second value.", ANY, f(0.0)),
        ];
        const MUL: [InputInfo; 2] = [
            ip("A", "First value.", ANY, f(1.0)),
            ip("B", "Second value.", ANY, f(1.0)),
        ];
        const POW: [InputInfo; 2] = [
            ip("A", "The value.", ANY, f(1.0)),
            ip("B", "The power.", ANY, f(2.0)),
        ];
        const ONE: [InputInfo; 1] = [ip("Value", "The value to change.", ANY, f(0.0))];
        const BLEND: [InputInfo; 3] = [
            ip("A", "Used when Amount is 0.", ANY, f(0.0)),
            ip("B", "Used when Amount is 1.", ANY, f(1.0)),
            ip("Amount", "How much of B, from 0 to 1.", F, f(0.5)),
        ];
        const FRESNEL: [InputInfo; 1] = [ip(
            "Sharpness",
            "Higher makes the glow a thinner line at the very edge.",
            F,
            f(5.0),
        )];
        const SPLIT: [InputInfo; 1] = [ip(
            "Colour",
            "The colour or direction to split.",
            V3,
            f(0.0),
        )];
        const COMBINE: [InputInfo; 3] = [
            ip("R", "Red, or x.", F, f(0.0)),
            ip("G", "Green, or y.", F, f(0.0)),
            ip("B", "Blue, or z.", F, f(0.0)),
        ];
        const SLIDE: [InputInfo; 2] = [
            UV_IN,
            ip(
                "Speed",
                "How far it moves each second, across (x) and down (y).",
                V2,
                PinDefault::Value([0.1, 0.0, 0.0]),
            ),
        ];
        const NOISE: [InputInfo; 2] = [
            UV_IN,
            ip("Size", "How many clouds fit across the texture.", F, f(8.0)),
        ];
        const CLAMP: [InputInfo; 3] = [
            ip("Value", "The value to keep in range.", ANY, f(0.5)),
            ip("Lowest", "Nothing goes below this.", ANY, f(0.0)),
            ip("Highest", "Nothing goes above this.", ANY, f(1.0)),
        ];
        const STEP: [InputInfo; 2] = [
            ip("Edge", "Where the cut is.", ANY, f(0.5)),
            ip("Value", "The value to compare.", ANY, f(0.0)),
        ];
        const SOFT: [InputInfo; 3] = [
            ip("Start", "Below this the result is 0.", ANY, f(0.0)),
            ip("End", "Above this the result is 1.", ANY, f(1.0)),
            ip("Value", "The value to compare.", ANY, f(0.5)),
        ];
        const DOT: [InputInfo; 2] = [
            ip(
                "A",
                "First direction.",
                V3,
                PinDefault::Value([0.0, 1.0, 0.0]),
            ),
            ip(
                "B",
                "Second direction.",
                V3,
                PinDefault::Value([0.0, 1.0, 0.0]),
            ),
        ];
        const DESAT: [InputInfo; 2] = [
            ip("Colour", "The colour to change.", V3, f(0.5)),
            ip("Amount", "0 keeps the colour, 1 is fully grey.", F, f(1.0)),
        ];
        const IMAGE: [InputInfo; 1] = [UV_IN];
        const LIGHT_IN: InputInfo = ip(
            "Light",
            "How lit the point is, 0 to 1. Empty uses the light on the surface.",
            F,
            PinDefault::SurfaceLight,
        );
        const LIGHT_ON: [InputInfo; 1] = [ip(
            "Wrap",
            "0 is a hard day-night line; higher lets light wrap round to the shaded side, for soft things like skin and leaves.",
            F,
            f(0.0),
        )];
        const TOON: [InputInfo; 3] = [
            LIGHT_IN,
            ip("Bands", "How many flat bands of light.", F, f(3.0)),
            ip(
                "Softness",
                "0 is a hard edge between bands, 1 is very soft.",
                F,
                f(0.1),
            ),
        ];
        const HATCH: [InputInfo; 5] = [
            LIGHT_IN,
            UV_IN,
            ip(
                "Lines across",
                "How many lines fit across the texture.",
                F,
                f(40.0),
            ),
            ip(
                "Line width",
                "How thick each line is, as a share of the gap.",
                F,
                f(0.35),
            ),
            ip(
                "Angle",
                "Direction of the first lines, in degrees.",
                F,
                f(45.0),
            ),
        ];
        const PAPER: [InputInfo; 3] = [
            UV_IN,
            ip(
                "Size",
                "How many grains fit across the texture.",
                F,
                f(60.0),
            ),
            ip("Strength", "How rough the paper looks.", F, f(0.3)),
        ];
        const INK: [InputInfo; 2] = [
            ip(
                "Thickness",
                "How far in from the edge the line reaches, 0 to 1.",
                F,
                f(0.3),
            ),
            ip(
                "Softness",
                "0 is a hard line, higher fades it in.",
                F,
                f(0.1),
            ),
        ];
        const RAMP: [InputInfo; 5] = [
            LIGHT_IN,
            ip(
                "Shadow colour",
                "Colour in shade.",
                V3,
                PinDefault::Value([0.16, 0.18, 0.32]),
            ),
            ip(
                "Middle colour",
                "Colour half lit.",
                V3,
                PinDefault::Value([0.5, 0.42, 0.36]),
            ),
            ip(
                "Light colour",
                "Colour in full light.",
                V3,
                PinDefault::Value([1.0, 0.88, 0.7]),
            ),
            ip(
                "Hardness",
                "0 blends smoothly between the colours, 1 gives three flat bands.",
                F,
                f(0.7),
            ),
        ];
        match self {
            Op::Output => &OUTPUT,
            Op::Image { .. } => &IMAGE,
            Op::Maths(MathOp::Add | MathOp::Subtract) => &ADD,
            Op::Maths(MathOp::Multiply | MathOp::Divide) => &MUL,
            Op::Maths(MathOp::Power) => &POW,
            Op::Maths(MathOp::Min | MathOp::Max) => &AB,
            Op::Single(_) => &ONE,
            Op::Blend => &BLEND,
            Op::Fresnel => &FRESNEL,
            Op::Split => &SPLIT,
            Op::Combine => &COMBINE,
            Op::Slide => &SLIDE,
            Op::Noise => &NOISE,
            Op::Clamp => &CLAMP,
            Op::Step => &STEP,
            Op::SoftStep => &SOFT,
            Op::Dot => &DOT,
            Op::Desaturate => &DESAT,
            Op::LightOnSurface => &LIGHT_ON,
            Op::ToonSteps => &TOON,
            Op::Hatching => &HATCH,
            Op::PaperGrain => &PAPER,
            Op::InkEdge => &INK,
            Op::PaintedRamp => &RAMP,
            Op::Number { .. }
            | Op::Colour { .. }
            | Op::TexturePosition { .. }
            | Op::Time { .. }
            | Op::WorldPosition
            | Op::WorldNormal
            | Op::ViewDirection
            | Op::VertexColour => &[],
        }
    }

    pub fn outputs(&self) -> &'static [OutputInfo] {
        const NUMBER: [OutputInfo; 1] = [op_("Value", "The number.", F)];
        const COLOUR: [OutputInfo; 1] = [op_("Colour", "The colour.", V3)];
        const IMAGE: [OutputInfo; 2] = [
            op_(
                "Colour",
                "The picture's colour at this point. For a normal map: the bump direction, ready for the Normal input.",
                V3,
            ),
            op_(
                "Alpha",
                "The picture's see-through channel (1 if it has none).",
                F,
            ),
        ];
        const UV: [OutputInfo; 1] = [op_("UV", "Texture position.", V2)];
        const TIME: [OutputInfo; 1] = [op_("Seconds", "Seconds, times Speed.", F)];
        const FLOAT_OUT: [OutputInfo; 1] = [op_("Result", "The answer, one number.", F)];
        const SPLIT: [OutputInfo; 3] = [
            op_("R", "Red, or x.", F),
            op_("G", "Green, or y.", F),
            op_("B", "Blue, or z.", F),
        ];
        const V3_OUT: [OutputInfo; 1] = [op_("Result", "Three numbers.", V3)];
        const SLIDE: [OutputInfo; 1] = [op_("UV", "The moving texture position.", V2)];
        const LIGHT: [OutputInfo; 2] = [
            op_("Amount", "0 in shade, 1 facing the sun.", F),
            op_("Light colour", "The sun's colour and brightness.", V3),
        ];
        const BANDS: [OutputInfo; 1] = [op_("Light", "The light, in flat bands.", F)];
        const INK_OUT: [OutputInfo; 1] = [op_("Ink", "0 is paper, 1 is ink.", F)];
        const GRAIN: [OutputInfo; 1] = [op_("Grain", "Around 1: brighter and darker specks.", F)];
        const RAMP_OUT: [OutputInfo; 1] = [op_("Colour", "The painted colour.", V3)];
        match self {
            Op::Output => &[],
            Op::Number { .. } => &NUMBER,
            Op::Colour { .. } => &COLOUR,
            Op::Image { .. } => &IMAGE,
            Op::TexturePosition { .. } => &UV,
            Op::Time { .. } => &TIME,
            Op::Fresnel | Op::Noise | Op::Dot => &FLOAT_OUT,
            Op::Split => &SPLIT,
            Op::Combine
            | Op::WorldPosition
            | Op::WorldNormal
            | Op::ViewDirection
            | Op::VertexColour
            | Op::Desaturate => &V3_OUT,
            Op::Slide => &SLIDE,
            Op::LightOnSurface => &LIGHT,
            Op::ToonSteps => &BANDS,
            Op::Hatching | Op::InkEdge => &INK_OUT,
            Op::PaperGrain => &GRAIN,
            Op::PaintedRamp => &RAMP_OUT,
            Op::Maths(_) | Op::Single(_) | Op::Blend | Op::Clamp | Op::Step | Op::SoftStep => {
                &OUT_RESULT
            }
        }
    }

    /// True if the result changes while time passes.
    pub fn moves(&self) -> bool {
        matches!(self, Op::Time { .. } | Op::Slide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_has_words() {
        for c in Op::catalogue() {
            assert!(!c.op.title().is_empty());
            assert!(c.op.help().ends_with('.'), "{}", c.op.title());
            for i in c.op.inputs() {
                assert!(i.help.ends_with('.'), "{} {}", c.op.title(), i.name);
            }
            for o in c.op.outputs() {
                assert!(o.help.ends_with('.'), "{} {}", c.op.title(), o.name);
            }
            assert!(!c.op.outputs().is_empty(), "{} has no output", c.op.title());
        }
    }

    #[test]
    fn small_default_set() {
        let basic = Op::catalogue().iter().filter(|c| !c.advanced).count();
        assert!(
            basic <= 12,
            "the starting list should stay short, has {basic}"
        );
    }
}
