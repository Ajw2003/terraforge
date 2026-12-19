//! Text: fill-ins like `{Score}`, and what happens when text is too long.

use crate::layout::Measure;
use crate::model::{Overflow, TextStyle};

/// A number as a player expects to read it: `3`, `2.5`, `0.25`, never
/// `3.0000001`.
pub fn number(v: f32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 100.0).round() / 100.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        let s = format!("{r:.2}");
        s.trim_end_matches('0').to_owned()
    }
}

/// The names in `{...}` fill-ins, in order, each once.
pub fn names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parts(text) {
        if let Part::Fill(n) = part
            && !out.iter().any(|o| o.eq_ignore_ascii_case(n))
        {
            out.push(n.to_owned());
        }
    }
    out
}

enum Part<'a> {
    Plain(&'a str),
    Fill(&'a str),
}

/// Splits text into plain runs and fill-ins. `{{` and `}}` are a brace.
fn parts(text: &str) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        let (before, from) = rest.split_at(i);
        if !before.is_empty() {
            out.push(Part::Plain(before));
        }
        if let Some(r) = from.strip_prefix("{{") {
            out.push(Part::Plain("{"));
            rest = r;
        } else if let Some(r) = from.strip_prefix("}}") {
            out.push(Part::Plain("}"));
            rest = r;
        } else if from.starts_with('{')
            && let Some(end) = from.find('}')
            && !from[1..end].contains('{')
        {
            let name = from[1..end].trim();
            if name.is_empty() {
                out.push(Part::Plain(&from[..end + 1]));
            } else {
                out.push(Part::Fill(name));
            }
            rest = &from[end + 1..];
        } else {
            out.push(Part::Plain(&from[..1]));
            rest = &from[1..];
        }
    }
    if !rest.is_empty() {
        out.push(Part::Plain(rest));
    }
    out
}

/// The text with each fill-in replaced by its value. A value nothing has
/// set yet shows 0, as a new Logic variable starts at 0.
pub fn fill(text: &str, value: &dyn Fn(&str) -> Option<f32>) -> String {
    let mut out = String::with_capacity(text.len());
    for p in parts(text) {
        match p {
            Part::Plain(s) => out.push_str(s),
            Part::Fill(n) => out.push_str(&number(value(n).unwrap_or(0.0))),
        }
    }
    out
}

/// What to draw: the words and their size in screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub text: String,
    pub px: f32,
    /// Lines may wrap at the box's width.
    pub wrap: bool,
}

/// Fits filled-in text to a box `w` by `h` screen pixels.
pub fn fit(text: &str, style: &TextStyle, w: f32, h: f32, scale: f32, m: &dyn Measure) -> Fitted {
    let px = (style.size * scale).max(1.0);
    match style.overflow {
        Overflow::Wrap => Fitted {
            text: text.to_owned(),
            px,
            wrap: true,
        },
        Overflow::Shrink { smallest } => {
            let low = (smallest * scale).clamp(1.0, px);
            let fits = |px: f32| {
                let [tw, th] = m.text(text, px, Some(w));
                tw <= w + 0.5 && th <= h + 0.5 && longest_word(text, px, m) <= w + 0.5
            };
            let mut p = px;
            while p > low && !fits(p) {
                p = (p * 0.94).max(low);
            }
            Fitted {
                text: text.to_owned(),
                px: p,
                wrap: true,
            }
        }
        Overflow::CutOff => {
            let one = text.replace('\n', " ");
            if m.text(&one, px, None)[0] <= w + 0.5 {
                return Fitted {
                    text: one,
                    px,
                    wrap: false,
                };
            }
            let chars: Vec<char> = one.chars().collect();
            let mut n = chars.len();
            let cut = |n: usize| format!("{}...", chars[..n].iter().collect::<String>().trim_end());
            while n > 0 && m.text(&cut(n), px, None)[0] > w + 0.5 {
                n -= 1;
            }
            Fitted {
                text: cut(n),
                px,
                wrap: false,
            }
        }
    }
}

fn longest_word(text: &str, px: f32, m: &dyn Measure) -> f32 {
    text.split_whitespace()
        .map(|w| m.text(w, px, None)[0])
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Estimate;

    #[test]
    fn numbers_read_well() {
        assert_eq!(number(3.0), "3");
        assert_eq!(number(2.5), "2.5");
        assert_eq!(number(0.25), "0.25");
        assert_eq!(number(3.000_000_1), "3");
        assert_eq!(number(-1.0), "-1");
        assert_eq!(number(f32::NAN), "0");
        assert_eq!(number(1.0 / 3.0), "0.33");
    }

    #[test]
    fn fill_ins() {
        let v = |n: &str| match n {
            "Score" => Some(120.0),
            "Time" => Some(9.5),
            _ => None,
        };
        assert_eq!(fill("Score: {Score}", &v), "Score: 120");
        assert_eq!(fill("{ Time }s", &v), "9.5s");
        assert_eq!(fill("Lives {Lives}", &v), "Lives 0");
        assert_eq!(fill("{{Score}}", &v), "{Score}");
        assert_eq!(fill("a {} b { c", &v), "a {} b { c");
        assert_eq!(names("{Score} of {Max} {score}"), vec!["Score", "Max"]);
        assert!(names("{{Score}}").is_empty());
    }

    #[test]
    fn shrink_to_fit_stops_at_the_smallest() {
        let style = TextStyle::default();
        let long = "A very long title that will never fit in a small box";
        let f = fit(long, &style, 200.0, 40.0, 1.0, &Estimate);
        assert!(f.px < 28.0);
        assert!(f.px >= 18.0 - 1e-3);
        let short = fit("Play", &style, 300.0, 60.0, 1.0, &Estimate);
        assert_eq!(short.px, 28.0);
        // Scaled up, the starting size scales too.
        assert_eq!(fit("Play", &style, 600.0, 120.0, 2.0, &Estimate).px, 56.0);
    }

    #[test]
    fn cut_off_ends_with_dots() {
        let style = TextStyle {
            overflow: Overflow::CutOff,
            ..TextStyle::default()
        };
        let f = fit(
            "Settings and more settings",
            &style,
            120.0,
            40.0,
            1.0,
            &Estimate,
        );
        assert!(f.text.ends_with("..."), "{}", f.text);
        assert!(Estimate.text(&f.text, f.px, None)[0] <= 120.5);
        assert_eq!(fit("Go", &style, 120.0, 40.0, 1.0, &Estimate).text, "Go");
    }
}
