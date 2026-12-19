//! The nodes of a Terrain graph: what each makes or changes, its pins, and
//! its words for the editor (titles, hover cards).

use crate::noise::NoiseKind;
use serde::{Deserialize, Serialize};
use tf_graph::NodeKind;
use tf_terrain::ErosionSettings;

/// What a pin carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PinKind {
    /// Ground heights in metres.
    Height,
    /// A mask: 1 where something applies, 0 where it doesn't.
    Mask,
    /// Heights or a mask, the same as what goes in.
    Same,
}

impl PinKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Height => "Heights in metres",
            Self::Mask => "Mask, 0 to 1",
            Self::Same => "Heights or a mask, the same as what goes in",
        }
    }

    /// What an input reads when nothing is linked to it.
    pub fn unlinked(self) -> f32 {
        match self {
            Self::Height | Self::Same => 0.0,
            Self::Mask => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinInfo {
    pub name: &'static str,
    pub help: &'static str,
    pub kind: PinKind,
}

const fn pin(name: &'static str, help: &'static str, kind: PinKind) -> PinInfo {
    PinInfo { name, help, kind }
}

const ONE_HEIGHT_IN: [PinInfo; 1] = [pin("Heights", "The ground to change.", PinKind::Height)];
const ONE_HEIGHT_OUT: [PinInfo; 1] = [pin("Heights", "The ground, in metres.", PinKind::Height)];
const GROUND_IN: [PinInfo; 1] = [pin(
    "Heights",
    "What the terrain becomes when you build.",
    PinKind::Height,
)];
const BLEND_IN: [PinInfo; 3] = [
    pin("Bottom", "What Top goes onto.", PinKind::Same),
    pin("Top", "What goes onto Bottom.", PinKind::Same),
    pin(
        "Where",
        "Optional mask: Blend only where it is on. Unlinked means everywhere.",
        PinKind::Mask,
    ),
];
const BLEND_OUT: [PinInfo; 1] = [pin("Result", "Bottom and Top put together.", PinKind::Same)];
const MASK_FROM: [PinInfo; 1] = [pin("Heights", "The ground to look at.", PinKind::Height)];
const MASK_OUT: [PinInfo; 1] = [pin(
    "Mask",
    "1 where the ground fits, 0 where it doesn't.",
    PinKind::Mask,
)];

/// The landforms the Shape node makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    Mountain,
    Bowl,
    Slope,
    Island,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 4] = [Self::Mountain, Self::Bowl, Self::Slope, Self::Island];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mountain => "Mountain",
            Self::Bowl => "Bowl",
            Self::Slope => "Slope",
            Self::Island => "Island",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Mountain => "One peak: Height at the centre, falling to 0 at Radius.",
            Self::Bowl => "A valley or crater: 0 at the centre, rising to Height at Radius.",
            Self::Slope => {
                "The ground tilts one way: 0 on one side, Height on the other, over Radius either side of the centre."
            }
            Self::Island => {
                "Height in the middle, falling to 0 within Radius of the terrain's edges."
            }
        }
    }
}

/// How the Blend node puts its two inputs together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlendMode {
    Add,
    Subtract,
    Highest,
    Lowest,
    Mix,
}

impl BlendMode {
    pub const ALL: [BlendMode; 5] = [
        Self::Add,
        Self::Subtract,
        Self::Highest,
        Self::Lowest,
        Self::Mix,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Subtract => "Subtract",
            Self::Highest => "Highest",
            Self::Lowest => "Lowest",
            Self::Mix => "Mix",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Add => "Puts Top on Bottom: the heights add up.",
            Self::Subtract => "Takes Top away from Bottom, digging it in.",
            Self::Highest => "Keeps whichever is higher at each point.",
            Self::Lowest => "Keeps whichever is lower at each point.",
            Self::Mix => "Goes from Bottom to Top by Strength.",
        }
    }

    pub fn apply(self, bottom: f32, top: f32, strength: f32) -> f32 {
        match self {
            Self::Add => bottom + top * strength,
            Self::Subtract => bottom - top * strength,
            Self::Highest => bottom + (bottom.max(top) - bottom) * strength,
            Self::Lowest => bottom + (bottom.min(top) - bottom) * strength,
            Self::Mix => bottom + (top - bottom) * strength,
        }
    }
}

/// The Erosion node's settings. The same meaning as the Erode brush's
/// (`tf_terrain::ErosionSettings`), kept here so the graph can be saved.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Erosion {
    pub rain: f32,
    pub channel_width: f32,
    pub digging: f32,
    pub settling: f32,
    pub carry: f32,
    pub straightness: f32,
    pub drying: f32,
    pub drop_steps: usize,
    pub crumble_angle: f32,
    pub soften: f32,
    pub remove_spikes: bool,
    pub seed: u32,
}

impl Default for Erosion {
    fn default() -> Self {
        Self::from(ErosionSettings::default())
    }
}

impl From<ErosionSettings> for Erosion {
    fn from(s: ErosionSettings) -> Self {
        Self {
            rain: s.rain,
            channel_width: s.channel_width,
            digging: s.digging,
            settling: s.settling,
            carry: s.carry,
            straightness: s.straightness,
            drying: s.drying,
            drop_steps: s.drop_steps,
            crumble_angle: s.crumble_angle,
            soften: s.soften,
            remove_spikes: s.remove_spikes,
            seed: s.seed,
        }
    }
}

impl From<Erosion> for ErosionSettings {
    fn from(e: Erosion) -> Self {
        ErosionSettings {
            rain: e.rain,
            channel_width: e.channel_width,
            digging: e.digging,
            settling: e.settling,
            carry: e.carry,
            straightness: e.straightness,
            drying: e.drying,
            drop_steps: e.drop_steps,
            crumble_angle: e.crumble_angle,
            soften: e.soften,
            remove_spikes: e.remove_spikes,
            seed: e.seed,
        }
        .clamped()
    }
}

/// One step of a Terrain graph. Sizes and heights are in metres, slopes in
/// degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TerrainOp {
    /// The result. Build replaces the terrain's heights with what goes in.
    Ground,
    /// Hills or ridges from noise, from 0 to `height` metres.
    Noise {
        kind: NoiseKind,
        /// Size of the biggest features, metres.
        width: f32,
        /// Highest point, metres.
        height: f32,
        /// Layers of smaller and smaller features.
        detail: u32,
        /// How much the smaller layers count (0 to 1).
        roughness: f32,
        seed: u32,
    },
    /// One landform.
    Shape {
        kind: ShapeKind,
        /// Metres from the middle of the terrain, `[x, z]`.
        centre: [f32; 2],
        radius: f32,
        height: f32,
        /// 0 makes a straight cone or ramp, 1 a soft rounded one.
        softness: f32,
        /// Slope only: the way the ground rises, in degrees (0 = +X, 90 = +Z).
        angle: f32,
    },
    /// The terrain as it is now.
    CurrentTerrain,
    /// Heights between `from` move to between `to`; a curve above 1 makes
    /// low ground flatter and peaks sharper.
    HeightRange {
        from: [f32; 2],
        to: [f32; 2],
        curve: f32,
    },
    /// Flat steps `step` metres apart; `sharpness` 1 makes cliffs, 0 none.
    Terrace { step: f32, sharpness: f32 },
    /// Softens the ground over `radius` metres.
    Blur { radius: f32 },
    /// Rain and crumbling slopes, as the Erode brush.
    Erosion(Erosion),
    /// Two inputs into one; the optional mask says where.
    Blend { mode: BlendMode, strength: f32 },
    /// 1 where the ground is between `from` and `to` metres, fading over `soft` metres.
    HeightMask { from: f32, to: f32, soft: f32 },
    /// 1 where the ground is between `from` and `to` degrees steep, fading over `soft` degrees.
    SlopeMask { from: f32, to: f32, soft: f32 },
}

/// Where a node is listed in the Add a step menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Make,
    Change,
    Combine,
    Masks,
}

impl Group {
    pub const ALL: [Group; 4] = [Self::Make, Self::Change, Self::Combine, Self::Masks];

    pub fn label(self) -> &'static str {
        match self {
            Self::Make => "Make ground",
            Self::Change => "Change ground",
            Self::Combine => "Combine",
            Self::Masks => "Masks",
        }
    }
}

/// Every node the Add a step menu offers, with its starting settings.
pub fn catalogue() -> Vec<(Group, TerrainOp)> {
    let mut list = Vec::new();
    for kind in NoiseKind::ALL {
        list.push((Group::Make, TerrainOp::noise(kind)));
    }
    for kind in ShapeKind::ALL {
        list.push((Group::Make, TerrainOp::shape(kind)));
    }
    list.push((Group::Make, TerrainOp::CurrentTerrain));
    list.extend([
        (
            Group::Change,
            TerrainOp::HeightRange {
                from: [0.0, 100.0],
                to: [0.0, 100.0],
                curve: 1.0,
            },
        ),
        (
            Group::Change,
            TerrainOp::Terrace {
                step: 10.0,
                sharpness: 0.7,
            },
        ),
        (Group::Change, TerrainOp::Blur { radius: 8.0 }),
        (Group::Change, TerrainOp::Erosion(Erosion::default())),
    ]);
    for mode in [BlendMode::Add, BlendMode::Highest, BlendMode::Mix] {
        list.push((
            Group::Combine,
            TerrainOp::Blend {
                mode,
                strength: 1.0,
            },
        ));
    }
    list.extend([
        (
            Group::Masks,
            TerrainOp::HeightMask {
                from: 50.0,
                to: 1000.0,
                soft: 10.0,
            },
        ),
        (
            Group::Masks,
            TerrainOp::SlopeMask {
                from: 30.0,
                to: 90.0,
                soft: 5.0,
            },
        ),
    ]);
    list
}

impl TerrainOp {
    pub fn noise(kind: NoiseKind) -> Self {
        let (width, height) = match kind {
            NoiseKind::SmoothHills => (300.0, 40.0),
            NoiseKind::SharpRidges => (400.0, 120.0),
            NoiseKind::Puffy => (150.0, 20.0),
            NoiseKind::Cells => (120.0, 15.0),
        };
        Self::Noise {
            kind,
            width,
            height,
            detail: 5,
            roughness: 0.5,
            seed: 1,
        }
    }

    pub fn shape(kind: ShapeKind) -> Self {
        let (radius, height) = match kind {
            ShapeKind::Mountain => (300.0, 150.0),
            ShapeKind::Bowl => (250.0, 40.0),
            ShapeKind::Slope => (400.0, 60.0),
            ShapeKind::Island => (150.0, 30.0),
        };
        Self::Shape {
            kind,
            centre: [0.0, 0.0],
            radius,
            height,
            softness: 0.7,
            angle: 0.0,
        }
    }

    pub fn title(&self) -> String {
        match self {
            Self::Ground => "Ground".into(),
            Self::Noise { kind, .. } => format!("Noise: {}", kind.label()),
            Self::Shape { kind, .. } => format!("Shape: {}", kind.label()),
            Self::CurrentTerrain => "Current terrain".into(),
            Self::HeightRange { .. } => "Height range".into(),
            Self::Terrace { .. } => "Terrace".into(),
            Self::Blur { .. } => "Blur".into(),
            Self::Erosion(_) => "Erosion".into(),
            Self::Blend { mode, .. } => format!("Blend: {}", mode.label()),
            Self::HeightMask { .. } => "Height mask".into(),
            Self::SlopeMask { .. } => "Slope mask".into(),
        }
    }

    /// One or two sentences for the node's hover card.
    pub fn help(&self) -> String {
        match self {
            Self::Ground => {
                "The result. Build preview replaces the terrain's heights with what goes in here. Paint, plants and water stay.".into()
            }
            Self::Noise { kind, .. } => format!("Makes ground from noise. {}", kind.help()),
            Self::Shape { kind, .. } => format!("Makes one landform. {}", kind.help()),
            Self::CurrentTerrain => {
                "The terrain as it is now, with your sculpting, so the graph can build on it.".into()
            }
            Self::HeightRange { .. } => {
                "Moves heights into a new lowest and highest, like stretching or squashing the ground.".into()
            }
            Self::Terrace { .. } => "Cuts the ground into flat steps, like rice fields or mesas.".into(),
            Self::Blur { .. } => "Softens the ground, rounding off bumps and edges.".into(),
            Self::Erosion(_) => {
                "Wears the ground down with rain and crumbling slopes, with the same settings as the Erode brush.".into()
            }
            Self::Blend { mode, .. } => format!("Puts two inputs together. {}", mode.help()),
            Self::HeightMask { .. } => {
                "A mask that is on where the ground is between two heights, with a soft edge.".into()
            }
            Self::SlopeMask { .. } => {
                "A mask that is on where the ground is between two steepnesses, with a soft edge.".into()
            }
        }
    }

    pub fn inputs(&self) -> &'static [PinInfo] {
        match self {
            Self::Ground => &GROUND_IN,
            Self::Noise { .. } | Self::Shape { .. } | Self::CurrentTerrain => &[],
            Self::HeightRange { .. }
            | Self::Terrace { .. }
            | Self::Blur { .. }
            | Self::Erosion(_) => &ONE_HEIGHT_IN,
            Self::Blend { .. } => &BLEND_IN,
            Self::HeightMask { .. } | Self::SlopeMask { .. } => &MASK_FROM,
        }
    }

    pub fn outputs(&self) -> &'static [PinInfo] {
        match self {
            Self::Ground => &[],
            Self::Blend { .. } => &BLEND_OUT,
            Self::HeightMask { .. } | Self::SlopeMask { .. } => &MASK_OUT,
            _ => &ONE_HEIGHT_OUT,
        }
    }

    /// True when this node's picture is a rough guide to the full-size
    /// result, not a true small copy of it.
    pub fn rough_preview(&self) -> bool {
        matches!(self, Self::Erosion(_))
    }

    /// What its output is, for the picture's look.
    pub fn output_kind(&self) -> PinKind {
        self.outputs().first().map_or(PinKind::Height, |p| p.kind)
    }

    /// How long it takes compared to a simple step, for the progress bar.
    pub fn weight(&self) -> u32 {
        match self {
            Self::Erosion(_) => 20,
            Self::Blur { .. } | Self::Noise { .. } => 2,
            _ => 1,
        }
    }
}

impl NodeKind for TerrainOp {
    fn input_count(&self) -> usize {
        self.inputs().len()
    }

    fn output_count(&self) -> usize {
        self.outputs().len()
    }

    fn removable(&self) -> bool {
        !matches!(self, Self::Ground)
    }

    fn takes_settings_of(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}
