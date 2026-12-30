//! Hover notes. Every hover card in the app goes through [`Note`], so any
//! card that uses a Glossary word can point to the Glossary.
//!
//! The card shows the same text as egui's own `on_hover_text`, with the
//! same delay and size. When the text uses Glossary words it gets one last
//! line, in weak text: "In the Glossary: heightmap, brush (F1)". While the
//! card's widget is under the mouse, F1 opens the Glossary at those words
//! (see [`super::HelpState::take_hovered_terms`]).
//!
//! clippy.toml forbids calling `on_hover_text` and its relatives directly in
//! this crate, so new code uses `.note(...)` too.

#![allow(clippy::disallowed_methods)] // this is the one place that calls them

use super::glossary;
use eframe::egui::{self, Color32, Response, TextFormat, TextStyle, WidgetText, text::LayoutJob};

/// Where the Glossary words of the note under the mouse are kept until the
/// next frame reads them.
pub(super) fn hovered_terms_id() -> egui::Id {
    egui::Id::unique("terraforge_hovered_note_terms")
}

/// Hover notes that can point to the Glossary.
pub trait Note: Sized {
    /// Like `on_hover_text`, plus a last line naming the Glossary words used.
    fn note(self, text: impl Into<WidgetText>) -> Self;
    /// Like `on_disabled_hover_text`, plus the same Glossary line.
    fn disabled_note(self, text: impl Into<WidgetText>) -> Self;
}

impl Note for Response {
    fn note(self, text: impl Into<WidgetText>) -> Self {
        let text = text.into();
        // Only the note under the mouse needs the words looked up.
        let text = if self.hovered() && self.enabled() {
            with_glossary_line(&self, text)
        } else {
            text
        };
        self.on_hover_text(text)
    }

    fn disabled_note(self, text: impl Into<WidgetText>) -> Self {
        let text = text.into();
        let text = if !self.enabled() && self.contains_pointer() {
            with_glossary_line(&self, text)
        } else {
            text
        };
        self.on_disabled_hover_text(text)
    }
}

/// The note's text with the Glossary line added, if it uses Glossary words.
/// Also records those words for F1.
fn with_glossary_line(response: &Response, text: WidgetText) -> WidgetText {
    let terms = glossary::find_terms(text.text());
    if terms.is_empty() {
        return text;
    }
    let style = response.ctx.global_style();
    let font = TextStyle::Body.resolve(&style);
    let mut job = LayoutJob::default();
    job.append(
        text.text(),
        0.0,
        TextFormat {
            font_id: font.clone(),
            // Placeholder: the label uses its normal text colour.
            color: Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    job.append(
        &format!("\n{}", glossary::note_line(&terms)),
        0.0,
        TextFormat {
            font_id: font,
            color: style.visuals.weak_text_color(),
            ..Default::default()
        },
    );
    response
        .ctx
        .data_mut(|d| d.insert_temp(hovered_terms_id(), terms));
    WidgetText::from(job)
}

#[cfg(test)]
mod tests {
    /// A grey button with only a hover note says nothing: egui shows
    /// `on_hover_text` only on buttons you can press. So every
    /// `add_enabled` gets a `disabled_note` saying why it is grey.
    #[test]
    fn every_grey_control_says_why() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    let lines: Vec<&str> = text.lines().collect();
                    for (i, l) in lines.iter().enumerate() {
                        let near = &lines[i..(i + 12).min(lines.len())];
                        if l.contains(".add_enabled(")
                            && !near.iter().any(|n| n.contains("disabled_note"))
                        {
                            out.push(format!("{}:{}", p.display(), i + 1));
                        }
                    }
                }
            }
        }
        let mut missing = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut missing,
        );
        assert!(
            missing.is_empty(),
            "add .disabled_note(why it is grey) at: {missing:#?}"
        );
    }
}
