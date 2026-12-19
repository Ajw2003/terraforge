//! Biomes, their rules and the conditions that say where they apply.

use serde::{Deserialize, Serialize};

/// How wide the soft edge of each condition is, so borders fade instead of
/// cutting off. Height and distance in metres, slope in degrees, wetness
/// and masks in percent.
pub const HEIGHT_EDGE: f32 = 2.0;
pub const SLOPE_EDGE: f32 = 3.0;
pub const WETNESS_EDGE: f32 = 5.0;
pub const WATER_EDGE: f32 = 2.0;
pub const MASK_EDGE: f32 = 5.0;

/// From .. to, inclusive. The order of the two numbers does not matter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub from: f32,
    pub to: f32,
}

impl Range {
    pub fn new(from: f32, to: f32) -> Self {
        Self { from, to }
    }

    /// 1 inside the range, fading to 0 over `edge` outside it.
    pub fn fit(&self, v: f32, edge: f32) -> f32 {
        let (lo, hi) = (self.from.min(self.to), self.from.max(self.to));
        if v >= lo && v <= hi {
            return 1.0;
        }
        let out = if v < lo { lo - v } else { v - hi };
        if edge <= 0.0 {
            return 0.0;
        }
        1.0 - smoothstep(0.0, edge, out)
    }
}

/// A mask by name, kept between `range` (0 to 100%). Masks come from other
/// tools (the terrain graph); see [`crate::MaskSource`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaskRange {
    pub name: String,
    pub range: Range,
}

/// Where something may go. Every condition is optional; one that is off
/// lets everything through.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    /// Ground height, metres.
    pub height: Option<Range>,
    /// Slope, degrees (0 flat, 90 wall).
    pub slope: Option<Range>,
    /// How much rain water runs to the spot, 0 to 100%.
    pub wetness: Option<Range>,
    /// Distance from the nearest lake or river, metres.
    pub water: Option<Range>,
    /// A named mask, 0 to 100%.
    pub mask: Option<MaskRange>,
}

impl Conditions {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Plain words for a section summary: "80 to 200 m high, under 30°".
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        let span = |r: &Range| (r.from.min(r.to), r.from.max(r.to));
        if let Some(r) = &self.height {
            let (a, b) = span(r);
            parts.push(format!("{a:.0} to {b:.0} m high"));
        }
        if let Some(r) = &self.slope {
            let (a, b) = span(r);
            parts.push(format!("slope {a:.0} to {b:.0}°"));
        }
        if let Some(r) = &self.wetness {
            let (a, b) = span(r);
            parts.push(format!("wetness {a:.0} to {b:.0}%"));
        }
        if let Some(r) = &self.water {
            let (a, b) = span(r);
            parts.push(format!("{a:.0} to {b:.0} m from water"));
        }
        if let Some(m) = &self.mask {
            parts.push(format!("mask {}", m.name));
        }
        if parts.is_empty() {
            "Everywhere".into()
        } else {
            parts.join(", ")
        }
    }
}

/// Where objects come from: a scatter pool by name, or one Library object
/// by its key ("builtin:boulder").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum ObjectSource {
    Pool(String),
    Object(String),
}

/// What a rule places.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// Plants of one kind (its id, "pine_tree"), up to `coverage` percent.
    Plants { plant: String, coverage: f32 },
    /// Library objects.
    Objects {
        from: ObjectSource,
        /// Objects per 100 square metres where the rule fully applies.
        density: f32,
        /// Each object gets its own square this wide, in metres.
        spacing: f32,
        /// Size range, as a multiple of the object's own size.
        size_min: f32,
        size_max: f32,
        /// Metres below the surface.
        sink: f32,
        /// 0 = straight up, 1 = square to the ground.
        follow_slope: f32,
    },
    /// A paint layer, up to `strength` percent. `layer_id` is the layer's
    /// fixed id in this scene (`PaintLayer::id`), so moving or renaming the
    /// layer keeps the rule on it; 0 means "not picked in this scene yet",
    /// and then the layer is found by `layer`, its name (presets work so).
    Paint {
        layer: String,
        #[serde(default)]
        layer_id: u32,
        strength: f32,
    },
}

impl What {
    pub fn plants(plant: &str, coverage: f32) -> Self {
        Self::Plants {
            plant: plant.into(),
            coverage,
        }
    }

    pub fn paint(layer: &str, strength: f32) -> Self {
        Self::Paint {
            layer: layer.into(),
            layer_id: 0,
            strength,
        }
    }

    /// Objects with the scatter brush's usual numbers.
    pub fn objects(from: ObjectSource, density: f32, spacing: f32) -> Self {
        Self::Objects {
            from,
            density,
            spacing,
            size_min: 0.8,
            size_max: 1.2,
            sink: 0.05,
            follow_slope: 0.0,
        }
    }

    /// "Plants", "Objects" or "Paint".
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Plants { .. } => "Plants",
            Self::Objects { .. } => "Objects",
            Self::Paint { .. } => "Paint",
        }
    }
}

/// One line of a biome: what to place and where inside the biome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Stays the same while the rule exists; seeds its placement, so
    /// editing one rule never moves another rule's objects.
    pub id: u32,
    #[serde(default = "yes")]
    pub on: bool,
    pub what: What,
    /// Extra conditions, inside the biome's own.
    #[serde(default)]
    pub only: Conditions,
}

/// A named set of rules that applies where its conditions fit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Biome {
    pub id: u32,
    pub name: String,
    /// Colour of its preview tint and its row, sRGB.
    pub color: [u8; 3],
    #[serde(default = "yes")]
    pub on: bool,
    /// Where the biome grows.
    #[serde(default)]
    pub grows: Conditions,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

fn yes() -> bool {
    true
}

/// Every biome in a scene, top of the list first. Saved with the scene as
/// `biomes/biomes.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Biomes {
    pub list: Vec<Biome>,
    /// Re-run the rules when the ground changes.
    pub keep_up_to_date: bool,
    /// Chunks whose ground changed since the rules last ran there (only
    /// collected while `keep_up_to_date` is off). Ascending.
    pub waiting: Vec<usize>,
    next_id: u32,
}

impl Biomes {
    /// A new id for a biome or rule. Never reused.
    pub fn new_id(&mut self) -> u32 {
        let used = self
            .list
            .iter()
            .flat_map(|b| std::iter::once(b.id).chain(b.rules.iter().map(|r| r.id)))
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(used) + 1;
        self.next_id
    }

    /// Add a biome, giving it and its rules fresh ids. Returns its index.
    pub fn add(&mut self, mut biome: Biome) -> usize {
        biome.id = self.new_id();
        for r in &mut biome.rules {
            r.id = self.new_id();
        }
        self.list.push(biome);
        self.list.len() - 1
    }

    /// Add a rule to biome `b`, with a fresh id.
    pub fn add_rule(&mut self, b: usize, what: What) {
        let id = self.new_id();
        self.list[b].rules.push(Rule {
            id,
            on: true,
            what,
            only: Conditions::default(),
        });
    }

    /// Note chunks as waiting for an update, keeping the list sorted.
    pub fn add_waiting(&mut self, chunks: impl IntoIterator<Item = usize>) {
        self.waiting.extend(chunks);
        self.waiting.sort_unstable();
        self.waiting.dedup();
    }
}

pub(crate) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_fits_inside_and_fades_outside() {
        let r = Range::new(10.0, 20.0);
        assert_eq!(r.fit(15.0, 2.0), 1.0);
        assert_eq!(r.fit(10.0, 2.0), 1.0);
        assert_eq!(r.fit(25.0, 2.0), 0.0);
        let half = r.fit(21.0, 2.0);
        assert!(half > 0.4 && half < 0.6, "{half}");
        // Swapped ends mean the same range.
        assert_eq!(Range::new(20.0, 10.0).fit(15.0, 2.0), 1.0);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut b = Biomes::default();
        let biome = Biome {
            id: 0,
            name: "A".into(),
            color: [0; 3],
            on: true,
            grows: Conditions::default(),
            rules: vec![],
        };
        b.add(biome.clone());
        b.add_rule(0, What::paint("Grass", 100.0));
        let ids: Vec<u32> = vec![b.list[0].id, b.list[0].rules[0].id];
        b.list.clear();
        b.add(biome);
        assert!(!ids.contains(&b.list[0].id));
    }

    #[test]
    fn biomes_save_and_load_as_json() {
        let mut b = Biomes::default();
        let i = b.add(Biome {
            id: 0,
            name: "Lake shore".into(),
            color: [40, 120, 160],
            on: true,
            grows: Conditions {
                water: Some(Range::new(0.0, 10.0)),
                ..Default::default()
            },
            rules: vec![],
        });
        b.add_rule(
            i,
            What::objects(ObjectSource::Object("builtin:boulder".into()), 2.0, 4.0),
        );
        let json = serde_json::to_string(&b).unwrap();
        let back: Biomes = serde_json::from_str(&json).unwrap();
        assert_eq!(back, b);
        // Older files without new fields still open.
        let old: Biomes = serde_json::from_str(r#"{"list":[]}"#).unwrap();
        assert!(old.list.is_empty());
    }
}
