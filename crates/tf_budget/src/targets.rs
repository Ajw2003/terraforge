//! Targets (the devices a game is made for), their budgets and the traffic
//! light for each count.

use serde::{Deserialize, Serialize};

/// The four things a budget limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Measure {
    Triangles,
    DrawCalls,
    TextureMemory,
    Plants,
}

impl Measure {
    pub const ALL: [Measure; 4] = [
        Self::Triangles,
        Self::DrawCalls,
        Self::TextureMemory,
        Self::Plants,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Triangles => 0,
            Self::DrawCalls => 1,
            Self::TextureMemory => 2,
            Self::Plants => 3,
        }
    }

    /// As shown next to its light.
    pub fn label(self) -> &'static str {
        match self {
            Self::Triangles => "Triangles in view",
            Self::DrawCalls => "Draw calls in view",
            Self::TextureMemory => "Texture memory (whole scene)",
            Self::Plants => "Plants in view",
        }
    }

    /// In the middle of a sentence: "112,000 triangles too many".
    pub fn words(self) -> &'static str {
        match self {
            Self::Triangles => "triangles",
            Self::DrawCalls => "draw calls",
            Self::TextureMemory => "of texture memory",
            Self::Plants => "plants",
        }
    }

    /// One sentence for the hover card.
    pub fn help(self) -> &'static str {
        match self {
            Self::Triangles => {
                "How many triangles a game camera here would draw: the ground it sees, and the models and plants in view at the detail level the game would use."
            }
            Self::DrawCalls => {
                "How many times a game would ask the graphics card to draw something for this view: about one for each kind of model, plant and material in view, and for each piece of ground."
            }
            Self::TextureMemory => {
                "About how much memory every picture in the scene takes in a game, stored compressed the way Unity and Godot do by default. The whole scene counts, because a game loads it all."
            }
            Self::Plants => "How many painted plants a game camera here would see.",
        }
    }
}

/// A device the game is made for, with a budget for each [`Measure`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    pub name: String,
    pub triangles: u64,
    pub draw_calls: u64,
    /// Megabytes.
    pub texture_mb: u64,
    pub plants: u64,
}

impl Default for Target {
    fn default() -> Self {
        Self::phone()
    }
}

impl Target {
    /// A mid-range phone from the last few years.
    pub fn phone() -> Self {
        Self {
            name: "Phone".into(),
            triangles: 300_000,
            draw_calls: 150,
            texture_mb: 256,
            plants: 3_000,
        }
    }

    pub fn steam_deck() -> Self {
        Self {
            name: "Steam Deck".into(),
            triangles: 1_500_000,
            draw_calls: 1_500,
            texture_mb: 2_048,
            plants: 20_000,
        }
    }

    /// A mid-range gaming PC at 1080p.
    pub fn pc() -> Self {
        Self {
            name: "PC".into(),
            triangles: 5_000_000,
            draw_calls: 4_000,
            texture_mb: 3_072,
            plants: 100_000,
        }
    }

    /// The three ready-made targets.
    pub fn ready_made() -> Vec<Target> {
        vec![Self::phone(), Self::steam_deck(), Self::pc()]
    }

    /// The ready-made target with this name, for Reset.
    pub fn ready_made_named(name: &str) -> Option<Target> {
        Self::ready_made().into_iter().find(|t| t.name == name)
    }

    /// The budget for `m`, in the same unit as [`crate::Counts`] (bytes for
    /// texture memory).
    pub fn limit(&self, m: Measure) -> u64 {
        match m {
            Measure::Triangles => self.triangles,
            Measure::DrawCalls => self.draw_calls,
            Measure::TextureMemory => self.texture_mb.saturating_mul(1024 * 1024),
            Measure::Plants => self.plants,
        }
    }

    /// The number shown in the budget's box (megabytes for texture memory).
    pub fn shown(&self, m: Measure) -> u64 {
        match m {
            Measure::TextureMemory => self.texture_mb,
            _ => self.limit(m),
        }
    }

    pub fn shown_mut(&mut self, m: Measure) -> &mut u64 {
        match m {
            Measure::Triangles => &mut self.triangles,
            Measure::DrawCalls => &mut self.draw_calls,
            Measure::TextureMemory => &mut self.texture_mb,
            Measure::Plants => &mut self.plants,
        }
    }

    /// "300,000 triangles, 150 calls, 256 MB, 3,000 plants".
    pub fn summary(&self) -> String {
        format!(
            "{} triangles, {} calls, {}, {} plants",
            crate::thousands(self.triangles),
            crate::thousands(self.draw_calls),
            crate::memory(self.limit(Measure::TextureMemory)),
            crate::thousands(self.plants)
        )
    }
}

/// The scene's targets and which one is picked. Saved with the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Budgets {
    pub targets: Vec<Target>,
    /// Index into `targets` of the one the lights show.
    pub picked: usize,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            targets: Target::ready_made(),
            picked: 0,
        }
    }
}

impl Budgets {
    /// The picked target. A scene file with no targets gets the phone.
    pub fn picked(&self) -> Target {
        self.targets
            .get(self.picked)
            .or(self.targets.first())
            .cloned()
            .unwrap_or_else(Target::phone)
    }

    /// Put things right after loading a hand-edited or damaged file.
    pub fn tidy(&mut self) {
        if self.targets.is_empty() {
            self.targets = Target::ready_made();
        }
        if self.picked >= self.targets.len() {
            self.picked = 0;
        }
    }

    /// A new target's name that no other target has: "My target", "My target 2".
    pub fn free_name(&self, base: &str) -> String {
        let taken = |n: &str| self.targets.iter().any(|t| t.name == n);
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|n| !taken(n))
            .expect("some number is free")
    }
}

impl Budgets {
    /// A plain History line for the change from `before` to `self`, or
    /// None when nothing changed.
    pub fn describe_change(&self, before: &Budgets) -> Option<String> {
        if self == before {
            return None;
        }
        let (now, old) = (&self.targets, &before.targets);
        if now.len() > old.len() {
            let added = now.iter().find(|t| !old.iter().any(|o| o.name == t.name));
            return Some(format!(
                "Add the target {}",
                added.map_or("", |t| t.name.as_str())
            ));
        }
        if now.len() < old.len() {
            let gone = old.iter().find(|o| !now.iter().any(|t| t.name == o.name));
            return Some(format!(
                "Remove the target {}",
                gone.map_or("", |t| t.name.as_str())
            ));
        }
        for (t, o) in now.iter().zip(old) {
            if t.name != o.name {
                return Some(format!("Rename the target {} to {}", o.name, t.name));
            }
            let changed: Vec<Measure> = Measure::ALL
                .into_iter()
                .filter(|m| t.shown(*m) != o.shown(*m))
                .collect();
            match changed.as_slice() {
                [] => {}
                [m] => {
                    let what = match m {
                        Measure::Triangles => "triangle",
                        Measure::DrawCalls => "draw call",
                        Measure::TextureMemory => "texture memory",
                        Measure::Plants => "plant",
                    };
                    return Some(format!(
                        "Set the {} {what} budget to {}",
                        t.name,
                        crate::amount(*m, t.limit(*m))
                    ));
                }
                _ => return Some(format!("Reset the {} budgets", t.name)),
            }
        }
        if self.picked != before.picked {
            return Some(format!("Pick {}", self.picked().name));
        }
        Some("Change the performance budgets".into())
    }
}

/// A traffic light: a colour and a word, never colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Light {
    /// Under 75% of the budget.
    Fine,
    /// From 75% up to the budget.
    Close,
    /// Over the budget.
    Over,
}

impl Light {
    /// Share of the budget at which a light turns from Fine to Close. Leaves
    /// room, because the counts are estimates and a game adds its UI and
    /// effects on top.
    pub const CLOSE_AT: f64 = 0.75;

    pub fn of(value: u64, limit: u64) -> Light {
        if value > limit {
            Light::Over
        } else if (value as f64) >= limit as f64 * Self::CLOSE_AT && value > 0 {
            Light::Close
        } else {
            Light::Fine
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Light::Fine => "Fine",
            Light::Close => "Close",
            Light::Over => "Over",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_at_the_edges() {
        assert_eq!(Light::of(74, 100), Light::Fine);
        assert_eq!(Light::of(75, 100), Light::Close);
        assert_eq!(Light::of(100, 100), Light::Close);
        assert_eq!(Light::of(101, 100), Light::Over);
        assert_eq!(Light::of(0, 0), Light::Fine);
        assert_eq!(Light::of(1, 0), Light::Over);
    }

    #[test]
    fn texture_budget_is_in_bytes() {
        assert_eq!(
            Target::phone().limit(Measure::TextureMemory),
            256 * 1024 * 1024
        );
        assert_eq!(Target::phone().shown(Measure::TextureMemory), 256);
    }

    #[test]
    fn budgets_save_and_load() {
        let mut b = Budgets::default();
        b.targets[0].triangles = 400_000;
        b.picked = 2;
        let text = serde_json::to_string(&b).unwrap();
        let back: Budgets = serde_json::from_str(&text).unwrap();
        assert_eq!(back, b);
    }

    #[test]
    fn missing_or_damaged_budgets_get_the_ready_made_targets() {
        let mut b: Budgets = serde_json::from_str("{}").unwrap();
        b.tidy();
        assert_eq!(b.targets.len(), 3);
        assert_eq!(b.picked().name, "Phone");
        let mut b: Budgets = serde_json::from_str(r#"{"targets": [], "picked": 7}"#).unwrap();
        b.tidy();
        assert_eq!(b.picked, 0);
        assert_eq!(b.targets.len(), 3);
    }

    #[test]
    fn free_names_count_up() {
        let mut b = Budgets::default();
        assert_eq!(b.free_name("My target"), "My target");
        b.targets.push(Target {
            name: "My target".into(),
            ..Target::phone()
        });
        assert_eq!(b.free_name("My target"), "My target 2");
    }

    #[test]
    fn history_lines_say_what_changed() {
        let before = Budgets::default();
        let mut b = before.clone();
        assert_eq!(b.describe_change(&before), None);
        b.targets[0].triangles = 400_000;
        assert_eq!(
            b.describe_change(&before).unwrap(),
            "Set the Phone triangle budget to 400,000"
        );
        let mut b = before.clone();
        b.targets[1].texture_mb = 1024;
        assert_eq!(
            b.describe_change(&before).unwrap(),
            "Set the Steam Deck texture memory budget to 1 GB"
        );
        let mut b = before.clone();
        b.picked = 2;
        assert_eq!(b.describe_change(&before).unwrap(), "Pick PC");
        let mut b = before.clone();
        b.targets.push(Target {
            name: "Quest 3".into(),
            ..Target::phone()
        });
        assert_eq!(
            b.describe_change(&before).unwrap(),
            "Add the target Quest 3"
        );
        assert_eq!(
            before.describe_change(&b).unwrap(),
            "Remove the target Quest 3"
        );
        let mut b = before.clone();
        b.targets[0].name = "Old phone".into();
        assert_eq!(
            b.describe_change(&before).unwrap(),
            "Rename the target Phone to Old phone"
        );
    }

    #[test]
    fn summary_reads_plainly() {
        assert_eq!(
            Target::phone().summary(),
            "300,000 triangles, 150 calls, 256 MB, 3,000 plants"
        );
    }
}
