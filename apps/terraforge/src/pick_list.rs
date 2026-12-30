//! Picking a thing from a list of the ones that exist, instead of typing
//! its name: screens, buttons, objects, variables, messages, keys. Nothing
//! is missed by a typo, and the list shows what there is to pick.
//!
//! Where a new name is allowed (a new message or variable), the last line
//! of the list is "New ...", which opens a text box under the list. What
//! is typed there is kept aside until Enter or Use, so the box being set
//! doesn't change, and nothing else moves, while a name is half typed.

use eframe::egui::{self, RichText};

use crate::guide::{Spot, Spotted};
use crate::help::Note;

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// What picking it puts in the box.
    pub value: String,
    /// How the list shows it, when that is more than the value: "Play (on
    /// Main menu)".
    pub label: String,
    /// The note when the mouse is on it. Empty for none.
    pub note: String,
}

impl Choice {
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: value.clone(),
            value,
            note: String::new(),
        }
    }

    pub fn labelled(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            note: String::new(),
        }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

/// What was picked.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// The choice at this place in the list.
    At(usize),
    /// A new name, typed under the list.
    New(String),
}

/// How a picker reads.
pub struct Picker<'a> {
    /// What one thing is called, for the list's words: "screen".
    pub what: &'a str,
    /// The note on the list.
    pub note: &'a str,
    /// The list's last line, such as "New message...", which opens a text
    /// box for a name the list doesn't have yet. None for no such line.
    pub new: Option<&'a str>,
    /// Say "not found" when the name isn't in the list. Off for keys,
    /// where any of Unity's names works too.
    pub must_exist: bool,
    /// Said under the list when it is empty.
    pub empty: &'a str,
    /// Where a walk's outline can sit on the list.
    pub spot: Option<Spot>,
}

/// Which line of `choices` the box's `current` name is: the one with the
/// same value, or else one whose value matches ignoring case and spaces at
/// the ends, as Play mode finds names.
pub fn find(choices: &[Choice], current: &str) -> Option<usize> {
    choices.iter().position(|c| c.value == current).or_else(|| {
        choices
            .iter()
            .position(|c| c.value.trim().eq_ignore_ascii_case(current.trim()))
    })
}

impl Picker<'_> {
    /// The list, with `current` picked (`at` when the caller knows which
    /// line it is, as a linked box does). Returns what was picked this
    /// frame, if anything.
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        salt: impl std::hash::Hash + std::fmt::Debug,
        current: &str,
        at: Option<usize>,
        choices: &[Choice],
    ) -> Option<Picked> {
        let id = egui::Id::unique(("pick_list", salt));
        let at = at.or_else(|| find(choices, current));
        let typing_id = id.with("typing");
        let mut typing: Option<String> = ui.data(|d| d.get_temp(typing_id));
        let shown = match at {
            Some(i) => RichText::new(&choices[i].label),
            None if current.trim().is_empty() => RichText::new(format!("Pick {}", a(self.what))),
            None if self.must_exist => RichText::new(format!("{} (not found)", current.trim()))
                .color(ui.visuals().warn_fg_color),
            None => RichText::new(current.trim()),
        };
        let note = if at.is_none() && !current.trim().is_empty() && self.must_exist {
            format!(
                "{}\nNothing called {} is here now. Pick one from the list.",
                self.note,
                current.trim()
            )
        } else {
            self.note.to_owned()
        };
        let mut picked = None;
        let combo = egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .width(ui.available_width().clamp(120.0, 220.0))
            .show_ui(ui, |ui| {
                for (i, c) in choices.iter().enumerate() {
                    let r = ui.selectable_label(at == Some(i), &c.label);
                    let r = if c.note.is_empty() {
                        r
                    } else {
                        r.note(&c.note)
                    };
                    if r.clicked() {
                        picked = Some(Picked::At(i));
                        typing = None;
                        ui.close();
                    }
                }
                if let Some(new) = self.new {
                    if !choices.is_empty() {
                        ui.separator();
                    }
                    if ui
                        .selectable_label(typing.is_some(), new)
                        .note(format!(
                            "{}\nType a name the list doesn't have, in the box under it.",
                            new.trim_end_matches('.')
                        ))
                        .clicked()
                    {
                        typing = Some(String::new());
                        ui.close();
                    }
                }
            })
            .response
            .note(note);
        if let Some(s) = self.spot {
            combo.spot(s);
        }
        if choices.is_empty() && !self.empty.is_empty() && typing.is_none() {
            ui.label(RichText::new(self.empty).weak());
        }
        if let Some(text) = &mut typing {
            // Under the list, where the caller's row wraps, not off its edge.
            ui.end_row();
            let edit_id = id.with("name");
            let mut done = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(text)
                        .id(edit_id)
                        .hint_text(format!("{} name", self.what))
                        .desired_width(140.0),
                );
                let r = r.note(format!(
                    "{} name\nPress Enter or Use to keep it, or Esc to leave it.",
                    capital(self.what)
                ));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = true;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
                if ui
                    .small_button("Use")
                    .note(format!("Use\nThis box uses the {} named here.", self.what))
                    .clicked()
                {
                    done = true;
                }
            });
            if done && !text.trim().is_empty() {
                picked = Some(Picked::New(text.trim().to_owned()));
                cancel = true;
            }
            if cancel {
                typing = None;
            }
        }
        ui.data_mut(|d| match typing {
            Some(t) => {
                d.insert_temp(typing_id, t);
            }
            None => d.remove::<String>(typing_id),
        });
        picked
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "a screen", "an object".
fn a(what: &str) -> String {
    match what.chars().next() {
        Some(c) if "aeiou".contains(c.to_ascii_lowercase()) => format!("an {what}"),
        _ => format!("a {what}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_name_as_play_mode_does() {
        let list = [Choice::new("You win"), Choice::new("you WIN")];
        assert_eq!(find(&list, "you WIN"), Some(1), "the exact one first");
        assert_eq!(find(&list, " YOU win "), Some(0));
        assert_eq!(find(&list, "You lose"), None);
        assert_eq!(a("object"), "an object");
        assert_eq!(a("screen"), "a screen");
    }
}
