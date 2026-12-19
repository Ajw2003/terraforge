//! The nodes of a texture graph: what each makes or changes, its pins and
//! its words for the editor (titles, hover cards).

use crate::noise::NoiseKind;
use serde::{Deserialize, Serialize};
use tf_graph::NodeKind;

/// What a pin carries. Any map can be linked to any input: a colour going
/// into a grey input uses its brightness, a grey going into a colour input
/// becomes grey colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinKind {
    /// One number per pixel: heights, masks, roughness.
    Grey,
    /// Three numbers per pixel (linear colour).
    Colour,
    /// A normal map (bump directions stored as colour).
    Normal,
    /// The same kind as what goes in.
    Same,
}

impl PinKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Grey => "Grey map",
            Self::Colour => "Colour map",
            Self::Normal => "Normal map",
            Self::Same => "Grey or colour map, the same as what goes in",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputInfo {
    pub name: &'static str,
    pub help: &'static str,
    pub kind: PinKind,
    /// Used when nothing is linked (grey inputs read the first number).
    pub default: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputInfo {
    pub name: &'static str,
    pub help: &'static str,
    pub kind: PinKind,
}

const fn ip(name: &'static str, help: &'static str, kind: PinKind, v: f32) -> InputInfo {
    InputInfo {
        name,
        help,
        kind,
        default: [v; 3],
    }
}

const fn op(name: &'static str, help: &'static str, kind: PinKind) -> OutputInfo {
    OutputInfo { name, help, kind }
}

/// How the Blend node mixes its two inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Add,
    Subtract,
    Multiply,
    Screen,
    Overlay,
    Lighten,
    Darken,
    Difference,
}

impl BlendMode {
    pub const ALL: [BlendMode; 9] = [
        Self::Normal,
        Self::Add,
        Self::Subtract,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Lighten,
        Self::Darken,
        Self::Difference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Cover",
            Self::Add => "Add",
            Self::Subtract => "Subtract",
            Self::Multiply => "Multiply (darken)",
            Self::Screen => "Screen (lighten)",
            Self::Overlay => "Overlay (more contrast)",
            Self::Lighten => "Lighter of the two",
            Self::Darken => "Darker of the two",
            Self::Difference => "Difference",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Normal => "Top covers Bottom.",
            Self::Add => "Adds Top to Bottom, making it brighter or higher.",
            Self::Subtract => "Takes Top away from Bottom, making it darker or lower.",
            Self::Multiply => "Darkens Bottom by Top. White leaves it as it is.",
            Self::Screen => "Lightens Bottom by Top. Black leaves it as it is.",
            Self::Overlay => "Top pushes Bottom's light parts lighter and dark parts darker.",
            Self::Lighten => "Keeps whichever is lighter or higher at each point.",
            Self::Darken => "Keeps whichever is darker or lower at each point.",
            Self::Difference => "How far apart Top and Bottom are at each point.",
        }
    }

    pub fn apply(self, top: f32, bottom: f32) -> f32 {
        let (a, b) = (top, bottom);
        match self {
            Self::Normal => a,
            Self::Add => a + b,
            Self::Subtract => b - a,
            Self::Multiply => a * b,
            Self::Screen => 1.0 - (1.0 - a) * (1.0 - b),
            Self::Overlay => {
                if b < 0.5 {
                    2.0 * a * b
                } else {
                    1.0 - 2.0 * (1.0 - a) * (1.0 - b)
                }
            }
            Self::Lighten => a.max(b),
            Self::Darken => a.min(b),
            Self::Difference => (a - b).abs(),
        }
    }
}

/// The shape of a Gradient node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GradientKind {
    /// Rises and falls from left to right.
    Across,
    /// Rises and falls from top to bottom.
    Down,
    /// Bright in the middle, dark at the edges.
    Round,
}

impl GradientKind {
    pub const ALL: [GradientKind; 3] = [Self::Across, Self::Down, Self::Round];

    pub fn label(self) -> &'static str {
        match self {
            Self::Across => "Across",
            Self::Down => "Down",
            Self::Round => "Round",
        }
    }
}

/// One colour in a Colour from grey (gradient map) node.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColourStop {
    /// Where on the grey scale, 0 to 1.
    pub at: f32,
    /// Linear RGB.
    pub rgb: [f32; 3],
}

/// What a node does, with its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TexOp {
    /// The finished texture. Every texture has exactly one.
    Output {
        /// Used to make bumps from Height when Normal has no line.
        /// Height 1 is this part of the texture's width.
        bump_depth: f32,
    },

    // ---- Make: noise and patterns ----
    Noise {
        kind: NoiseKind,
        /// Cells across and down. Whole numbers keep it tiling.
        scale: [u32; 2],
        /// Layers of finer noise.
        detail: u32,
        /// How strong each finer layer is.
        roughness: f32,
        seed: u32,
    },
    Bricks {
        rows: u32,
        per_row: u32,
        /// Gap between bricks, as part of the texture's width.
        gap: f32,
        /// Width of the rounded edge, as part of the texture's width.
        bevel: f32,
        /// How far each row slides, 0 to 1 of a brick.
        offset: f32,
        /// Corner rounding, 0 square to 1 fully round.
        round: f32,
        seed: u32,
    },
    Tiles {
        across: u32,
        down: u32,
        gap: f32,
        bevel: f32,
        round: f32,
        seed: u32,
    },
    Planks {
        boards: u32,
        /// Pieces each board is cut into.
        pieces: u32,
        gap: f32,
        bevel: f32,
        /// How many grain streaks run along each board.
        grain: f32,
        seed: u32,
    },
    Scales {
        across: u32,
        down: u32,
        /// Size of each scale, 0.6 just touching to 1 heavily overlapped.
        size: f32,
        seed: u32,
    },
    Cells {
        scale: [u32; 2],
        /// 0 is a neat grid, 1 is fully random.
        jitter: f32,
        /// Width of the Borders lines, in cells.
        border: f32,
        seed: u32,
    },
    Waves {
        across: u32,
        down: u32,
    },
    Gradient {
        kind: GradientKind,
        repeats: u32,
    },
    Value {
        value: f32,
    },
    SolidColour {
        /// Linear RGB.
        rgb: [f32; 3],
    },
    /// A picture file, stretched to the texture's size.
    Picture {
        path: String,
    },
    /// A layer painted onto a model (the 3D painting task fills these in).
    PaintedLayer {
        name: String,
    },

    // ---- Change ----
    Blur {
        /// Radius as part of the texture's width.
        radius: f32,
    },
    Warp {
        /// How far pixels move, as part of the texture's width.
        amount: f32,
    },
    Levels {
        in_low: f32,
        in_high: f32,
        /// Middle tones: above 1 lightens them, below 1 darkens them.
        gamma: f32,
        out_low: f32,
        out_high: f32,
    },
    Curves {
        /// (in, out) points, 0 to 1, sorted by `in`.
        points: Vec<[f32; 2]>,
    },
    Invert,
    Edges {
        /// Line thickness, as part of the texture's width.
        width: f32,
        strength: f32,
    },
    NormalFromHeight {
        /// Height 1 is this part of the texture's width.
        depth: f32,
    },
    AoFromHeight {
        /// How far to look for walls around each point, as part of the width.
        radius: f32,
        /// Height 1 is this part of the texture's width.
        depth: f32,
        strength: f32,
    },
    MakeSeamless {
        /// Width of the blended border, as part of the texture's width.
        width: f32,
    },
    RepeatShift {
        repeats: [u32; 2],
        /// Slide, as part of the texture's width and height.
        offset: [f32; 2],
    },

    // ---- Combine ----
    Blend {
        mode: BlendMode,
        opacity: f32,
    },

    // ---- Colour ----
    GradientMap {
        stops: Vec<ColourStop>,
    },
    AdjustColour {
        /// Turns colours around the colour wheel, in degrees.
        hue: f32,
        /// 1 keeps colours as they are, 0 is grey, 2 is twice as strong.
        saturation: f32,
        /// -1 to 1.
        lightness: f32,
    },
    ToGrey,
}

/// Groups in the Tool shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Make,
    Change,
    Combine,
    Colour,
    Bring,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Self::Make,
        Self::Colour,
        Self::Combine,
        Self::Change,
        Self::Bring,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Make => "Noise and patterns",
            Self::Change => "Change",
            Self::Combine => "Combine",
            Self::Colour => "Colour",
            Self::Bring => "Pictures and painting",
        }
    }
}

/// One entry in the Tool shelf's list of nodes to add.
pub struct Catalogue {
    pub op: TexOp,
    pub group: Group,
    /// Hidden in Simple view until "Show more nodes".
    pub advanced: bool,
}

/// One node in a texture graph: what it does plus the values its inputs
/// use when nothing is linked to them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TexNode {
    pub op: TexOp,
    /// One entry per input.
    pub inputs: Vec<[f32; 3]>,
}

impl TexNode {
    pub fn new(op: TexOp) -> Self {
        let inputs = op.inputs().iter().map(|i| i.default).collect();
        Self { op, inputs }
    }

    /// The value input `i` uses with nothing linked.
    pub fn input_value(&self, i: usize) -> [f32; 3] {
        self.inputs.get(i).copied().unwrap_or_else(|| {
            self.op
                .inputs()
                .get(i)
                .map(|x| x.default)
                .unwrap_or([0.0; 3])
        })
    }

    pub fn is_output(&self) -> bool {
        matches!(self.op, TexOp::Output { .. })
    }
}

impl NodeKind for TexNode {
    fn input_count(&self) -> usize {
        self.op.inputs().len()
    }
    fn output_count(&self) -> usize {
        self.op.outputs().len()
    }
    fn removable(&self) -> bool {
        !self.is_output()
    }
    fn takes_settings_of(&self, other: &Self) -> bool {
        std::mem::discriminant(&self.op) == std::mem::discriminant(&other.op)
    }
}

/// Which input of the Texture output is which.
pub mod output_pin {
    pub const BASE_COLOUR: usize = 0;
    pub const NORMAL: usize = 1;
    pub const ROUGHNESS: usize = 2;
    pub const METALLIC: usize = 3;
    pub const HEIGHT: usize = 4;
    pub const EMISSIVE: usize = 5;
    pub const OCCLUSION: usize = 6;
}

pub fn grey_stops() -> Vec<ColourStop> {
    vec![
        ColourStop {
            at: 0.0,
            rgb: [0.0; 3],
        },
        ColourStop {
            at: 1.0,
            rgb: [1.0; 3],
        },
    ]
}

impl TexOp {
    pub fn output() -> Self {
        Self::Output { bump_depth: 0.02 }
    }

    /// Every node that can be added, in Tool shelf order, with its
    /// starting settings.
    pub fn catalogue() -> Vec<Catalogue> {
        use Group::*;
        let e = |op, group, advanced| Catalogue {
            op,
            group,
            advanced,
        };
        vec![
            e(
                Self::Noise {
                    kind: NoiseKind::Clouds,
                    scale: [4, 4],
                    detail: 5,
                    roughness: 0.5,
                    seed: 1,
                },
                Make,
                false,
            ),
            e(
                Self::Bricks {
                    rows: 8,
                    per_row: 4,
                    gap: 0.008,
                    bevel: 0.01,
                    offset: 0.5,
                    round: 0.1,
                    seed: 1,
                },
                Make,
                false,
            ),
            e(
                Self::Tiles {
                    across: 4,
                    down: 4,
                    gap: 0.01,
                    bevel: 0.015,
                    round: 0.1,
                    seed: 1,
                },
                Make,
                false,
            ),
            e(
                Self::Planks {
                    boards: 6,
                    pieces: 2,
                    gap: 0.004,
                    bevel: 0.006,
                    grain: 10.0,
                    seed: 1,
                },
                Make,
                false,
            ),
            e(
                Self::Cells {
                    scale: [6, 6],
                    jitter: 0.9,
                    border: 0.08,
                    seed: 1,
                },
                Make,
                false,
            ),
            e(
                Self::Scales {
                    across: 8,
                    down: 10,
                    size: 0.75,
                    seed: 1,
                },
                Make,
                true,
            ),
            e(Self::Waves { across: 0, down: 6 }, Make, true),
            e(
                Self::Gradient {
                    kind: GradientKind::Down,
                    repeats: 1,
                },
                Make,
                true,
            ),
            e(
                Self::SolidColour {
                    rgb: [0.5, 0.5, 0.5],
                },
                Colour,
                false,
            ),
            e(
                Self::GradientMap {
                    stops: grey_stops(),
                },
                Colour,
                false,
            ),
            e(
                Self::AdjustColour {
                    hue: 0.0,
                    saturation: 1.0,
                    lightness: 0.0,
                },
                Colour,
                true,
            ),
            e(Self::ToGrey, Colour, true),
            e(Self::Value { value: 0.5 }, Colour, true),
            e(
                Self::Blend {
                    mode: BlendMode::Normal,
                    opacity: 1.0,
                },
                Combine,
                false,
            ),
            e(
                Self::Levels {
                    in_low: 0.0,
                    in_high: 1.0,
                    gamma: 1.0,
                    out_low: 0.0,
                    out_high: 1.0,
                },
                Change,
                false,
            ),
            e(Self::Blur { radius: 0.005 }, Change, false),
            e(Self::Warp { amount: 0.03 }, Change, false),
            e(
                Self::Curves {
                    points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]],
                },
                Change,
                true,
            ),
            e(Self::Invert, Change, true),
            e(
                Self::Edges {
                    width: 0.002,
                    strength: 4.0,
                },
                Change,
                true,
            ),
            e(Self::NormalFromHeight { depth: 0.02 }, Change, true),
            e(
                Self::AoFromHeight {
                    radius: 0.03,
                    depth: 0.02,
                    strength: 1.0,
                },
                Change,
                true,
            ),
            e(Self::MakeSeamless { width: 0.15 }, Change, true),
            e(
                Self::RepeatShift {
                    repeats: [2, 2],
                    offset: [0.0, 0.0],
                },
                Change,
                true,
            ),
            e(
                Self::Picture {
                    path: String::new(),
                },
                Bring,
                true,
            ),
            e(
                Self::PaintedLayer {
                    name: "Paint 1".into(),
                },
                Bring,
                true,
            ),
        ]
    }

    pub fn title(&self) -> &'static str {
        match self {
            Self::Output { .. } => "Texture output",
            Self::Noise { .. } => "Noise",
            Self::Bricks { .. } => "Bricks",
            Self::Tiles { .. } => "Tiles",
            Self::Planks { .. } => "Planks",
            Self::Scales { .. } => "Scales",
            Self::Cells { .. } => "Cells",
            Self::Waves { .. } => "Waves",
            Self::Gradient { .. } => "Gradient",
            Self::Value { .. } => "Grey value",
            Self::SolidColour { .. } => "Solid colour",
            Self::Picture { .. } => "Picture",
            Self::PaintedLayer { .. } => "Painted layer",
            Self::Blur { .. } => "Blur",
            Self::Warp { .. } => "Warp",
            Self::Levels { .. } => "Levels",
            Self::Curves { .. } => "Curves",
            Self::Invert => "Invert",
            Self::Edges { .. } => "Find edges",
            Self::NormalFromHeight { .. } => "Bumps from height",
            Self::AoFromHeight { .. } => "Shadows in creases",
            Self::MakeSeamless { .. } => "Make seamless",
            Self::RepeatShift { .. } => "Repeat and shift",
            Self::Blend { .. } => "Blend",
            Self::GradientMap { .. } => "Colour from grey",
            Self::AdjustColour { .. } => "Adjust colour",
            Self::ToGrey => "To grey",
        }
    }

    pub fn help(&self) -> &'static str {
        match self {
            Self::Output { .. } => {
                "The finished texture: the maps that are exported and shown on the 3D preview."
            }
            Self::Noise { .. } => {
                "Random patterns that repeat seamlessly: clouds, hills, ridges, speckles or cells."
            }
            Self::Bricks { .. } => {
                "Rows of bricks with gaps for mortar. Gives the brick shape and a random grey per brick."
            }
            Self::Tiles { .. } => {
                "A grid of tiles with gaps between. Gives the tile shape and a random grey per tile."
            }
            Self::Planks { .. } => {
                "Wooden boards cut into pieces, with wood grain running along each board."
            }
            Self::Scales { .. } => "Overlapping rounded scales, like a fish or a dragon.",
            Self::Cells { .. } => {
                "Random cells like pebbles or cracked mud: distance to each cell's middle, borders and a random grey per cell."
            }
            Self::Waves { .. } => "Smooth stripes, like ripples in sand.",
            Self::Gradient { .. } => {
                "A smooth ramp from dark to light. Round is bright in the middle."
            }
            Self::Value { .. } => "One grey value everywhere.",
            Self::SolidColour { .. } => "One colour everywhere.",
            Self::Picture { .. } => {
                "A picture file (PNG, JPG, TGA or BMP), stretched to fill the texture."
            }
            Self::PaintedLayer { .. } => {
                "Paint added by hand onto a model. Empty until something is painted on this layer."
            }
            Self::Blur { .. } => "Softens the map.",
            Self::Warp { .. } => {
                "Pushes the picture around using a second grey map, for wobbly, natural shapes."
            }
            Self::Levels { .. } => {
                "Sets which greys become black and white, and lightens or darkens the middle tones."
            }
            Self::Curves { .. } => "Remaps brightness along a curve you shape with points.",
            Self::Invert => "Swaps dark and light.",
            Self::Edges { .. } => "Finds where the map changes sharply and draws lines there.",
            Self::NormalFromHeight { .. } => {
                "Turns a height map into a normal map, the blue-purple picture that makes flat surfaces look bumpy."
            }
            Self::AoFromHeight { .. } => {
                "Darkens creases and gaps that light can barely reach (ambient occlusion), worked out from height."
            }
            Self::MakeSeamless { .. } => {
                "Hides the seam where a picture's edges meet when it repeats."
            }
            Self::RepeatShift { .. } => "Repeats the map a whole number of times and slides it.",
            Self::Blend { .. } => "Mixes Top over Bottom, in the chosen way, where Mask is white.",
            Self::GradientMap { .. } => {
                "Turns greys into colours: each grey picks a colour along a row of colours you choose."
            }
            Self::AdjustColour { .. } => "Changes hue, colour strength and lightness.",
            Self::ToGrey => "Turns colours into their brightness.",
        }
    }

    pub fn inputs(&self) -> &'static [InputInfo] {
        use PinKind::*;
        const OUTPUT: [InputInfo; 7] = [
            InputInfo {
                name: "Base colour",
                help: "The surface's colour, without light or shadow.",
                kind: Colour,
                default: [0.5, 0.5, 0.5],
            },
            ip(
                "Normal",
                "Small bumps as a normal map. With no line, bumps are made from Height.",
                Normal,
                0.0,
            ),
            ip(
                "Roughness",
                "0 is a sharp mirror shine, 1 is matte like chalk.",
                Grey,
                0.6,
            ),
            ip(
                "Metallic",
                "0 for most things, 1 for bare metal.",
                Grey,
                0.0,
            ),
            ip(
                "Height",
                "How high each point is. Used for bumps, and exported as a height map.",
                Grey,
                0.5,
            ),
            ip(
                "Emissive (glow)",
                "Light the surface gives off by itself. Black is none.",
                Colour,
                0.0,
            ),
            ip(
                "Ambient occlusion",
                "Shadow in creases, 1 is none. Exported as the occlusion map.",
                Grey,
                1.0,
            ),
        ];
        const ONE: [InputInfo; 1] = [ip("Image", "The map to change.", Same, 0.5)];
        const HEIGHT: [InputInfo; 1] =
            [ip("Height", "A grey height map: white is high.", Grey, 0.5)];
        const GREY: [InputInfo; 1] = [ip("Grey", "The grey map to colour.", Grey, 0.5)];
        const COLOUR: [InputInfo; 1] = [ip("Colour", "The colours to change.", Colour, 0.5)];
        const WARP: [InputInfo; 2] = [
            ip("Image", "The map to push around.", Same, 0.5),
            ip(
                "Warp map",
                "A grey map that says which way to push. Noise works well.",
                Grey,
                0.5,
            ),
        ];
        const BLEND: [InputInfo; 3] = [
            ip("Top", "Goes over Bottom.", Same, 1.0),
            ip("Bottom", "What Top goes over.", Same, 0.0),
            ip(
                "Mask",
                "Where Top shows: white fully, black not at all. With no line, everywhere.",
                Grey,
                1.0,
            ),
        ];
        match self {
            Self::Output { .. } => &OUTPUT,
            Self::Blur { .. }
            | Self::Levels { .. }
            | Self::Curves { .. }
            | Self::Invert
            | Self::Edges { .. }
            | Self::MakeSeamless { .. }
            | Self::RepeatShift { .. } => &ONE,
            Self::NormalFromHeight { .. } | Self::AoFromHeight { .. } => &HEIGHT,
            Self::Warp { .. } => &WARP,
            Self::Blend { .. } => &BLEND,
            Self::GradientMap { .. } => &GREY,
            Self::AdjustColour { .. } | Self::ToGrey => &COLOUR,
            Self::Noise { .. }
            | Self::Bricks { .. }
            | Self::Tiles { .. }
            | Self::Planks { .. }
            | Self::Scales { .. }
            | Self::Cells { .. }
            | Self::Waves { .. }
            | Self::Gradient { .. }
            | Self::Value { .. }
            | Self::SolidColour { .. }
            | Self::Picture { .. }
            | Self::PaintedLayer { .. } => &[],
        }
    }

    pub fn outputs(&self) -> &'static [OutputInfo] {
        use PinKind::*;
        const RESULT_GREY: [OutputInfo; 1] = [op("Result", "The grey map.", Grey)];
        const RESULT_COLOUR: [OutputInfo; 1] = [op("Result", "The colour map.", Colour)];
        const RESULT_SAME: [OutputInfo; 1] = [op(
            "Result",
            "The changed map, grey or colour like what went in.",
            Same,
        )];
        const SHAPE: [OutputInfo; 2] = [
            op(
                "Shape",
                "White on each piece, black in the gaps, with rounded edges. Good as height.",
                Grey,
            ),
            op(
                "Random",
                "A different grey for each piece, to vary colour or height.",
                Grey,
            ),
        ];
        const PLANKS: [OutputInfo; 3] = [
            op(
                "Shape",
                "White on each board, black in the gaps, with rounded edges. Good as height.",
                Grey,
            ),
            op("Random", "A different grey for each piece of board.", Grey),
            op(
                "Grain",
                "Wood grain streaks running along each board.",
                Grey,
            ),
        ];
        const SCALES: [OutputInfo; 2] = [
            op("Height", "Each scale as a smooth dome.", Grey),
            op("Random", "A different grey for each scale.", Grey),
        ];
        const CELLS: [OutputInfo; 3] = [
            op(
                "Distance",
                "Dark in the middle of each cell, lighter towards its edge.",
                Grey,
            ),
            op("Borders", "White lines where cells meet.", Grey),
            op("Random", "A different grey for each cell.", Grey),
        ];
        const PICTURE: [OutputInfo; 2] = [
            op("Colour", "The picture's colours.", Colour),
            op(
                "Alpha",
                "The picture's see-through channel (white if it has none).",
                Grey,
            ),
        ];
        const PAINTED: [OutputInfo; 2] = [
            op("Colour", "The painted colours.", Colour),
            op(
                "Mask",
                "White where paint was put on, black elsewhere.",
                Grey,
            ),
        ];
        const NORMAL: [OutputInfo; 1] = [op(
            "Normal",
            "The normal map, ready for the Texture output's Normal.",
            Normal,
        )];
        match self {
            Self::Output { .. } => &[],
            Self::Noise { .. }
            | Self::Waves { .. }
            | Self::Gradient { .. }
            | Self::Value { .. }
            | Self::Edges { .. }
            | Self::AoFromHeight { .. }
            | Self::ToGrey => &RESULT_GREY,
            Self::SolidColour { .. } | Self::GradientMap { .. } | Self::AdjustColour { .. } => {
                &RESULT_COLOUR
            }
            Self::Bricks { .. } | Self::Tiles { .. } => &SHAPE,
            Self::Planks { .. } => &PLANKS,
            Self::Scales { .. } => &SCALES,
            Self::Cells { .. } => &CELLS,
            Self::Picture { .. } => &PICTURE,
            Self::PaintedLayer { .. } => &PAINTED,
            Self::NormalFromHeight { .. } => &NORMAL,
            Self::Blur { .. }
            | Self::Warp { .. }
            | Self::Levels { .. }
            | Self::Curves { .. }
            | Self::Invert
            | Self::MakeSeamless { .. }
            | Self::RepeatShift { .. }
            | Self::Blend { .. } => &RESULT_SAME,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_has_words_and_an_output() {
        for c in TexOp::catalogue() {
            let o = &c.op;
            assert!(!o.title().is_empty());
            assert!(o.help().ends_with('.'), "{}", o.title());
            for i in o.inputs() {
                assert!(i.help.ends_with('.'), "{} {}", o.title(), i.name);
            }
            for p in o.outputs() {
                assert!(p.help.ends_with('.'), "{} {}", o.title(), p.name);
            }
            assert!(!o.outputs().is_empty(), "{} has no output", o.title());
        }
        assert!(TexOp::output().help().ends_with('.'));
    }

    #[test]
    fn simple_list_stays_short() {
        let basic = TexOp::catalogue().iter().filter(|c| !c.advanced).count();
        assert!(
            basic <= 14,
            "the Simple list should stay short, has {basic}"
        );
    }

    #[test]
    fn output_cannot_be_removed() {
        assert!(!TexNode::new(TexOp::output()).removable());
        assert!(TexNode::new(TexOp::Invert).removable());
    }

    #[test]
    fn blend_modes_keep_white_and_black_rules() {
        assert_eq!(BlendMode::Multiply.apply(1.0, 0.3), 0.3);
        assert_eq!(BlendMode::Screen.apply(0.0, 0.3), 0.3);
        assert_eq!(BlendMode::Normal.apply(0.8, 0.3), 0.8);
        assert!((BlendMode::Difference.apply(0.2, 0.5) - 0.3).abs() < 1e-6);
    }
}
