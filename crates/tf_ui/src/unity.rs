//! Writes each screen as Unity UI Toolkit files: a `.uxml` per screen and
//! one shared `screens.uss`. (The Unity companion package also builds a
//! Canvas with TextMeshPro from `screens.json`; see docs/GAME-UI.md.)
//!
//! An axis that sticks to a point becomes `left: at%` with a margin for the
//! pixel offset; a stretched axis becomes `left` and `right` percentages
//! with margins for the gaps. Groups are flex rows and columns.

use crate::model::{Align, Arrange, Axis, Element, Kind, Overflow, Screen, TextStyle, UiDoc};
use crate::{Rgba, model::walk};

fn attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
}

fn rgba(c: Rgba) -> String {
    format!(
        "rgba({}, {}, {}, {:.3})",
        c[0],
        c[1],
        c[2],
        c[3] as f32 / 255.0
    )
}

fn px(v: f32) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v == 0.0 {
        "0".into()
    } else {
        format!("{v}px")
    }
}

fn pct(v: f32) -> String {
    let v = (v * 10_000.0).round() / 100.0;
    format!("{v}%")
}

/// The USS class for an element.
pub fn class(e: &Element) -> String {
    format!("tf-e{}", e.id)
}

/// One screen as UXML.
pub fn uxml(screen: &Screen) -> String {
    let mut out = String::from(
        "<ui:UXML xmlns:ui=\"UnityEngine.UIElements\">\n  <Style src=\"screens.uss\" />\n",
    );
    let mut root = String::from("tf-screen");
    if screen.dim_behind {
        root.push_str(" tf-dim");
    }
    out.push_str(&format!(
        "  <ui:VisualElement name=\"{}\" class=\"{root}\" picking-mode=\"Ignore\">\n",
        attr(&screen.name)
    ));
    for e in screen.elements.iter().filter(|e| e.shown) {
        element(e, 2, &mut out);
    }
    out.push_str("  </ui:VisualElement>\n</ui:UXML>\n");
    out
}

fn element(e: &Element, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let name = attr(e.name.trim());
    let cls = class(e);
    let shown = |t: &str| attr(&crate::text::fill(t, &|_| Some(0.0)));
    let open = match &e.kind {
        Kind::Panel(_) | Kind::Group(_) => {
            format!("ui:VisualElement name=\"{name}\" class=\"{cls}\"")
        }
        Kind::Text(t) => format!(
            "ui:Label name=\"{name}\" class=\"{cls}\" text=\"{}\"",
            shown(&t.text)
        ),
        Kind::Button(b) => format!(
            "ui:Button name=\"{name}\" class=\"{cls}\" text=\"{}\"",
            shown(&b.text)
        ),
        Kind::Bar(b) => format!(
            "ui:ProgressBar name=\"{name}\" class=\"{cls}\" high-value=\"{}\" value=\"0\"",
            b.max
        ),
        Kind::Slider(s) => format!(
            "ui:Slider name=\"{name}\" class=\"{cls}\" low-value=\"{}\" high-value=\"{}\" value=\"{}\"",
            s.min, s.max, s.start
        ),
        Kind::Toggle(t) => format!(
            "ui:Toggle name=\"{name}\" class=\"{cls}\" text=\"{}\" value=\"{}\"",
            shown(&t.text),
            t.start_on
        ),
    };
    let picking = if e.kind.interactive() {
        ""
    } else {
        " picking-mode=\"Ignore\""
    };
    let kids: Vec<&Element> = e.children.iter().filter(|c| c.shown).collect();
    if kids.is_empty() {
        out.push_str(&format!("{pad}<{open}{picking} />\n"));
    } else {
        out.push_str(&format!("{pad}<{open}{picking}>\n"));
        for k in kids {
            element(k, depth + 1, out);
        }
        let tag = open.split(' ').next().unwrap_or("ui:VisualElement");
        out.push_str(&format!("{pad}</{tag}>\n"));
    }
}

fn justify(a: Align) -> &'static str {
    match a {
        Align::Start => "flex-start",
        Align::Centre => "center",
        Align::End => "flex-end",
    }
}

fn text_rules(s: &TextStyle, out: &mut String) {
    let v = match s.align[1] {
        Align::Start => "upper",
        Align::Centre => "middle",
        Align::End => "lower",
    };
    let h = match s.align[0] {
        Align::Start => "left",
        Align::Centre => "center",
        Align::End => "right",
    };
    out.push_str(&format!(
        "    font-size: {};\n    color: {};\n    -unity-text-align: {v}-{h};\n",
        px(s.size),
        rgba(s.colour)
    ));
    match s.overflow {
        Overflow::Wrap | Overflow::Shrink { .. } => out.push_str("    white-space: normal;\n"),
        Overflow::CutOff => out.push_str(
            "    white-space: nowrap;\n    overflow: hidden;\n    text-overflow: ellipsis;\n",
        ),
    }
    if s.outline {
        out.push_str(&format!(
            "    -unity-text-outline-width: {};\n    -unity-text-outline-color: rgba(0, 0, 0, 0.85);\n",
            px((s.size / 14.0).max(1.0))
        ));
    }
    if s.shadow {
        out.push_str("    text-shadow: 2px 3px 4px rgba(0, 0, 0, 0.6);\n");
    }
}

fn place_rules(e: &Element, in_group: Option<(Arrange, f32, bool)>, out: &mut String) {
    match in_group {
        Some((arrange, gap, first)) => {
            out.push_str("    position: relative;\n");
            for (a, (size, grow)) in [("width", 0), ("height", 1)]
                .into_iter()
                .map(|(s, a)| (a, (s, a)))
            {
                let along = matches!((arrange, a), (Arrange::Row, 0) | (Arrange::Column, 1));
                if e.fill[grow] && along {
                    out.push_str("    flex-grow: 1;\n");
                } else if e.fill[grow] {
                    out.push_str("    align-self: stretch;\n");
                }
                if let Some(s) = e.place.axis(a).size() {
                    out.push_str(&format!("    {size}: {};\n", px(s)));
                }
            }
            if !first {
                match arrange {
                    Arrange::Row => out.push_str(&format!("    margin-left: {};\n", px(gap))),
                    Arrange::Column => out.push_str(&format!("    margin-top: {};\n", px(gap))),
                    Arrange::Grid { .. } => {}
                }
            }
            if let Arrange::Grid { .. } = arrange {
                out.push_str(&format!(
                    "    margin-right: {};\n    margin-bottom: {};\n",
                    px(gap),
                    px(gap)
                ));
            }
        }
        None => {
            out.push_str("    position: absolute;\n");
            for (a, (lo, hi, size)) in [("left", "right", "width"), ("top", "bottom", "height")]
                .into_iter()
                .enumerate()
            {
                match *e.place.axis(a) {
                    Axis::Stick {
                        at,
                        pivot,
                        pos,
                        size: len,
                    } => {
                        out.push_str(&format!(
                            "    {lo}: {};\n    margin-{lo}: {};\n    {size}: {};\n",
                            pct(at),
                            px(pos - pivot * len),
                            px(len)
                        ));
                    }
                    Axis::Stretch {
                        from,
                        to,
                        start_gap,
                        end_gap,
                    } => {
                        out.push_str(&format!(
                            "    {lo}: {};\n    {hi}: {};\n    margin-{lo}: {};\n    margin-{hi}: {};\n",
                            pct(from),
                            pct(1.0 - to),
                            px(start_gap),
                            px(end_gap)
                        ));
                    }
                }
            }
        }
    }
}

/// One style sheet for every screen.
pub fn uss(doc: &UiDoc) -> String {
    let mut out = String::from(
        "/* Made by TerraForge. Set the Panel Settings' Scale Mode to Scale With Screen Size with the reference size and Match from screens.json. */\n.tf-screen {\n    position: absolute;\n    left: 0;\n    top: 0;\n    right: 0;\n    bottom: 0;\n}\n.tf-dim {\n    background-color: rgba(0, 0, 0, 0.5);\n}\n",
    );
    for s in &doc.screens {
        let mut groups = Vec::new();
        rules(&s.elements, None, &mut out, &mut groups);
    }
    out
}

fn rules(list: &[Element], group: Option<(Arrange, f32)>, out: &mut String, _seen: &mut Vec<u64>) {
    let mut first = true;
    for e in list.iter().filter(|e| e.shown) {
        out.push_str(&format!(".{} {{\n", class(e)));
        place_rules(e, group.map(|(a, g)| (a, g, first)), out);
        first = false;
        if let Some(l) = e.kind.look() {
            if l.fill[3] > 0 {
                out.push_str(&format!("    background-color: {};\n", rgba(l.fill)));
            }
            if l.corner > 0.0 {
                out.push_str(&format!("    border-radius: {};\n", px(l.corner)));
            }
            if l.border > 0.0 {
                out.push_str(&format!(
                    "    border-width: {};\n    border-color: {};\n",
                    px(l.border),
                    rgba(l.border_colour)
                ));
            }
        }
        if let Some((_, style)) = e.kind.text() {
            text_rules(style, out);
        }
        let mut inner = None;
        if let Kind::Group(g) = &e.kind {
            let dir = match g.arrange {
                Arrange::Row => "row",
                Arrange::Column => "column",
                Arrange::Grid { .. } => "row",
            };
            let main = if g.arrange == Arrange::Column { 1 } else { 0 };
            out.push_str(&format!(
                "    flex-direction: {dir};\n    justify-content: {};\n    align-items: {};\n    padding: {};\n",
                justify(g.align[main]),
                justify(g.align[1 - main]),
                px(g.padding)
            ));
            if let Arrange::Grid { .. } = g.arrange {
                out.push_str("    flex-wrap: wrap;\n");
            }
            inner = Some((g.arrange, g.gap));
        }
        out.push_str("}\n");
        rules(&e.children, inner, out, _seen);
    }
}

/// How many elements a screen writes, for the export summary.
pub fn count(screen: &Screen) -> usize {
    walk(&screen.elements).iter().filter(|e| e.shown).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ready;

    fn doc() -> UiDoc {
        let mut d = UiDoc::default();
        for n in ready::NAMES {
            d.add_screen(ready::by_name(n).unwrap());
        }
        d
    }

    #[test]
    fn uxml_has_every_element() {
        let d = doc();
        let menu = &d.screens[d.screen_index("Main menu").unwrap()];
        let x = uxml(menu);
        assert!(x.starts_with("<ui:UXML"));
        assert!(x.contains("<ui:Button name=\"Play\""));
        assert!(x.contains("text=\"My game\""));
        assert_eq!(x.matches("tf-e").count(), count(menu));
        // Every opened element is closed.
        assert_eq!(
            x.matches("<ui:VisualElement").count(),
            x.matches("</ui:VisualElement>").count()
                + x.matches("<ui:VisualElement name=\"Backdrop\"").count()
        );
        let hud = uxml(&d.screens[d.screen_index("HUD").unwrap()]);
        assert!(hud.contains("text=\"Score: 0\""));
        assert!(hud.contains("<ui:ProgressBar name=\"Health bar\""));
    }

    #[test]
    fn uss_places_sticks_and_stretches() {
        let d = doc();
        let css = uss(&d);
        let hud = &d.screens[d.screen_index("HUD").unwrap()];
        let bar = walk(&hud.elements)
            .into_iter()
            .find(|e| e.name == "Health bar")
            .unwrap();
        let rule = css.split(&format!(".{} {{", class(bar))).nth(1).unwrap();
        let rule = rule.split('}').next().unwrap();
        assert!(
            rule.contains("left: 100%;\n    margin-left: -400px;\n    width: 360px;"),
            "{rule}"
        );
        let menu = &d.screens[d.screen_index("Main menu").unwrap()];
        let back = &menu.elements[0];
        let rule = css.split(&format!(".{} {{", class(back))).nth(1).unwrap();
        assert!(rule.contains("left: 0%;\n    right: 0%;"));
        assert!(css.contains("flex-direction: column;"));
        assert!(css.contains("-unity-text-outline-width"));
    }

    #[test]
    fn attributes_are_escaped() {
        assert_eq!(attr("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
