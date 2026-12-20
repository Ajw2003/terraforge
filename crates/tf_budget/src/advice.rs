//! Plain advice for each light that is over its budget: the biggest causes,
//! and one thing to do about each that TerraForge can do today.

use crate::{Counts, Light, Measure, Source, SourceKind, Target, game_bytes, memory, thousands};

/// What to change for one light that is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub measure: Measure,
    /// How far over the budget, in the count's unit.
    pub over_by: u64,
    /// "What to change: 112,000 triangles too many".
    pub heading: String,
    /// Up to three causes, biggest first, then sometimes one general line.
    pub lines: Vec<String>,
}

/// Most causes named for one light.
const MOST: usize = 3;

/// Advice for every light of `target` that is Over. Close and Fine lights
/// get none, to keep the tab calm.
pub fn advice(counts: &Counts, target: &Target, models: &[crate::ModelKind]) -> Vec<Advice> {
    Measure::ALL
        .into_iter()
        .filter_map(|m| {
            let value = counts.get(m);
            let limit = target.limit(m);
            (Light::of(value, limit) == Light::Over).then(|| {
                let over_by = value - limit;
                let heading = match m {
                    Measure::TextureMemory => {
                        format!(
                            "What to change: {} of texture memory too much",
                            memory(over_by)
                        )
                    }
                    _ => format!(
                        "What to change: {} {} too many",
                        thousands(over_by),
                        m.words()
                    ),
                };
                Advice {
                    measure: m,
                    over_by,
                    heading,
                    lines: lines_for(m, counts.sources(m), models),
                }
            })
        })
        .collect()
}

fn lines_for(m: Measure, sources: &[Source], models: &[crate::ModelKind]) -> Vec<String> {
    let mut lines: Vec<String> = sources
        .iter()
        .take(MOST)
        .map(|s| line(m, s, models))
        .collect();
    if m == Measure::DrawCalls {
        let kinds = sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Model(_) | SourceKind::Plant(_)))
            .count();
        if kinds > 1 {
            lines.push(format!(
                "{kinds} kinds of model and plant are in view, and each costs at least one draw call, so fewer kinds in view, or models that share one material, need fewer."
            ));
        }
    }
    lines
}

fn line(m: Measure, s: &Source, models: &[crate::ModelKind]) -> String {
    let what = &s.what;
    let n = thousands(s.amount);
    match (m, s.kind) {
        (Measure::Triangles, SourceKind::Model(i)) => {
            let each = thousands(s.amount / s.copies.max(1));
            let copies = copies(s.copies);
            let action = match models.get(i) {
                Some(k) if !k.on_fastest_levels => format!(
                    "Its detail levels are {}; Far scenery drops detail sooner (Scene mode, Prepare models).",
                    k.levels_name
                ),
                _ => "Spread fewer copies of it (Paint and Scatter, Erase objects).".to_string(),
            };
            format!("{what}: {copies} in view, about {each} triangles each ({n}). {action}")
        }
        (Measure::Triangles, SourceKind::Plant(_)) => format!(
            "{what}: {} in view ({n} triangles). Paint them thinner with Paint plants in Paint and Scatter.",
            thousands(s.copies)
        ),
        (Measure::Triangles, SourceKind::Ground) => format!(
            "The ground: {n} triangles here. In the game, the engine's own terrain detail setting decides this (in Unity, Pixel Error on the terrain)."
        ),
        (Measure::Plants, _) => format!(
            "{what}: {n} in view. Paint them thinner with Paint plants in Paint and Scatter."
        ),
        (Measure::DrawCalls, SourceKind::Ground) => format!(
            "The ground: {n} draw calls, one for each piece of ground in view and again for each ground material layer on it. Fewer material layers need fewer."
        ),
        (Measure::DrawCalls, SourceKind::Model(_) | SourceKind::Plant(_)) => {
            format!("{what}: {n} for {} in view.", copies(s.copies))
        }
        (Measure::TextureMemory, SourceKind::Picture { width, height }) => {
            let now = memory(s.amount);
            if width.max(height) > 512 {
                let (w, h) = ((width / 2).max(1), (height / 2).max(1));
                format!(
                    "{what}: {width} by {height} pixels (about {now}). At {w} by {h} it would be about {}.",
                    memory(game_bytes(w, h))
                )
            } else {
                format!("{what}: {width} by {height} pixels (about {now}).")
            }
        }
        (Measure::TextureMemory, _) => format!("{what}: about {}.", memory(s.amount)),
        _ => format!("{what}: {n}."),
    }
}

fn copies(n: u64) -> String {
    if n == 1 {
        "1 copy".into()
    } else {
        format!("{} copies", thousands(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModelKind;
    use tf_core::glam::Vec3;

    fn source(what: &str, amount: u64, copies: u64, kind: SourceKind) -> Source {
        Source {
            what: what.into(),
            amount,
            copies,
            kind,
        }
    }

    fn pine(on_fastest_levels: bool) -> ModelKind {
        ModelKind {
            name: "Pine tree".into(),
            triangles: 1_800,
            centre: Vec3::ZERO,
            radius: 4.0,
            materials: 1,
            levels: vec![],
            levels_name: "Balanced".into(),
            on_fastest_levels,
        }
    }

    fn counts() -> Counts {
        let mut c = Counts::default();
        c.values[Measure::Triangles.index()] = 412_000;
        c.sources[Measure::Triangles.index()] = vec![
            source("Pine tree", 324_000, 180, SourceKind::Model(0)),
            source("Rock arch", 72_000, 12, SourceKind::Model(1)),
            source("The ground", 10_000, 0, SourceKind::Ground),
            source("Ferns", 6_000, 150, SourceKind::Plant(0)),
        ];
        c.values[Measure::TextureMemory.index()] = 220 * 1024 * 1024;
        c
    }

    #[test]
    fn names_the_three_biggest_causes_in_order() {
        let a = advice(&counts(), &Target::phone(), &[pine(false), pine(true)]);
        assert_eq!(a.len(), 1, "texture memory is Close, so it gets no advice");
        let a = &a[0];
        assert_eq!(a.measure, Measure::Triangles);
        assert_eq!(a.over_by, 112_000);
        assert_eq!(a.heading, "What to change: 112,000 triangles too many");
        assert_eq!(a.lines.len(), 3);
        assert!(
            a.lines[0].starts_with(
                "Pine tree: 180 copies in view, about 1,800 triangles each (324,000)."
            )
        );
        assert!(a.lines[0].contains("Far scenery"));
        assert!(a.lines[1].starts_with("Rock arch"));
        assert!(a.lines[1].contains("Spread fewer copies"));
        assert!(a.lines[2].starts_with("The ground"));
    }

    #[test]
    fn fine_and_close_lights_get_no_advice() {
        let mut c = counts();
        c.values[Measure::Triangles.index()] = 250_000;
        assert!(advice(&c, &Target::phone(), &[]).is_empty());
    }

    #[test]
    fn big_pictures_say_what_half_size_would_save() {
        let mut c = Counts::default();
        c.values[Measure::TextureMemory.index()] = 300 * 1024 * 1024;
        c.sources[Measure::TextureMemory.index()] = vec![source(
            "Rock wall colour",
            game_bytes(4096, 4096),
            0,
            SourceKind::Picture {
                width: 4096,
                height: 4096,
            },
        )];
        let a = advice(&c, &Target::phone(), &[]);
        assert_eq!(
            a[0].lines[0],
            "Rock wall colour: 4096 by 4096 pixels (about 21 MB). At 2048 by 2048 it would be about 5.3 MB."
        );
        assert_eq!(
            a[0].heading,
            "What to change: 44 MB of texture memory too much"
        );
    }

    #[test]
    fn draw_calls_add_a_line_about_kinds() {
        let mut c = Counts::default();
        c.values[Measure::DrawCalls.index()] = 200;
        c.sources[Measure::DrawCalls.index()] = vec![
            source("The ground", 120, 0, SourceKind::Ground),
            source("Pine tree", 1, 80, SourceKind::Model(0)),
            source("Ferns", 1, 300, SourceKind::Plant(0)),
        ];
        let a = advice(&c, &Target::phone(), &[pine(false)]);
        assert_eq!(a[0].lines.len(), 4);
        assert!(a[0].lines[3].starts_with("2 kinds of model and plant"));
    }
}
