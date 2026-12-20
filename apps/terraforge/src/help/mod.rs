//! Help that never covers the work: the Glossary, the Keyboard shortcuts
//! list, hover notes that point to the Glossary, and Focus mode.
//!
//! - The Glossary and Keyboard shortcuts open as tabs in the Help slot, the
//!   Guide region at the foot of the left column. While either is open the
//!   slot shows in every mode, at the height of a running guide, until its
//!   Close button. When more than one of Guide (Rigging steps in Characters
//!   mode), Glossary and Keyboard shortcuts is open, the slot shows tabs.
//! - What's new (Help > What's new, or Settings > Updates) opens as a tab
//!   in the same slot: the release notes of this version, of every version
//!   since TerraForge last ran, and of an update that is ready to install.
//! - Every hover card goes through [`Note`]. A card that uses Glossary words
//!   ends with "In the Glossary: ... (F1)", and F1 opens the Glossary at them.
//! - Focus mode (F11, or View > Focus mode) keeps the Top bar, the tool
//!   options strip, the Status bar, the Viewport and the one region the
//!   pointer last pressed before it was turned on. That choice is frozen
//!   while Focus mode is on, so clicking around never changes the layout.
//!
//! All of this lasts for the session only; nothing new is saved, except the
//! last version whose notes were seen (`Settings::notes_seen`).
//! docs/HELP-AND-FOCUS.md explains it for users.

pub mod glossary;
pub mod keys;
mod note;

pub use note::Note;

use crate::app::EditorApp;
use crate::layout::Mode;
use crate::mode_panels::Panels;
use eframe::egui::{self, Align, Layout, RichText};

/// A region Focus mode can keep. The Top bar, tool options strip and
/// Status bar always stay, so they are not here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Region {
    ToolShelf,
    /// The Scene list and the Library.
    LeftColumn,
    /// The Guide region: Guide, Rigging steps, Glossary or Keyboard shortcuts.
    HelpSlot,
    Inspector,
    Timeline,
    /// The 3D view, or the node graph in Materials mode. Always kept.
    #[default]
    Viewport,
}

impl Region {
    /// The region's name in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Self::ToolShelf => "Tool shelf",
            Self::LeftColumn => "Scene list and Library",
            Self::HelpSlot => "help panel",
            Self::Inspector => "Inspector",
            Self::Timeline => "Timeline",
            Self::Viewport => "main view",
        }
    }
}

/// The tabs of the Help slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HelpTab {
    /// A running guide, or the Rigging steps in Characters mode.
    #[default]
    Guide,
    Glossary,
    Keys,
    WhatsNew,
    /// Performance budgets and the profiler (performance_ui.rs).
    Performance,
    /// Build your game (build_game.rs).
    Build,
}

/// Help and Focus mode state. Lasts for the session only.
#[derive(Debug, Default)]
pub struct HelpState {
    pub glossary_open: bool,
    pub keys_open: bool,
    pub whats_new_open: bool,
    pub performance_open: bool,
    pub build_open: bool,
    /// When TerraForge was updated since it last ran: the version it ran
    /// before. What's new marks every version after it as new.
    pub updated_from: Option<String>,
    /// The tab the Help slot shows, when it has more than one.
    pub tab: HelpTab,
    /// The Glossary search box.
    pub search: String,
    /// Glossary words the hover note pointed to when F1 opened it, shown at the top.
    pub pointed: Vec<usize>,
    /// The Keyboard shortcuts list shows every mode, not just this one.
    pub keys_every_mode: bool,
    /// Focus mode is on and keeps this region (with the ones that always stay).
    pub focus: Option<Region>,
    /// The region the pointer last pressed while Focus mode was off.
    pub last_pressed: Region,
    /// Glossary words of the note under the mouse in the last frame.
    hovered_terms: Vec<usize>,
    /// Regions drawn this frame and where, to find the one a press lands in.
    /// `None` marks a region that never counts (tool options strip...).
    drawn: Vec<(Option<Region>, egui::Rect)>,
}

/// Which regions are drawn this frame. `panels.guide` is the Help slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visible {
    pub panels: Panels,
    pub inspector: bool,
}

/// The regions to draw, from the ones the mode shows (`normal`) and Focus mode.
///
/// In Focus mode only the kept region is drawn, and only if the mode shows it
/// now; the Inspector can always be kept. A kept region the mode does not
/// have leaves the Viewport alone, and comes back in a mode that has it.
pub fn visible(normal: Panels, focus: Option<Region>) -> Visible {
    let Some(keep) = focus else {
        return Visible {
            panels: normal,
            inspector: true,
        };
    };
    let mut panels = Panels::NONE;
    let mut inspector = false;
    match keep {
        Region::ToolShelf => panels.tool_shelf = normal.tool_shelf,
        Region::LeftColumn => {
            panels.scene_list = normal.scene_list;
            panels.library = normal.library;
        }
        Region::HelpSlot => panels.guide = normal.guide,
        Region::Inspector => inspector = true,
        Region::Timeline => panels.timeline = normal.timeline,
        Region::Viewport => {}
    }
    Visible { panels, inspector }
}

/// The region a press at `pos` landed in: the smallest drawn region that
/// holds it. `None` when it landed in no region, or one that never counts.
fn region_at(drawn: &[(Option<Region>, egui::Rect)], pos: egui::Pos2) -> Option<Region> {
    drawn
        .iter()
        .filter(|(_, r)| r.contains(pos))
        .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
        .and_then(|(region, _)| *region)
}

impl HelpState {
    /// Read the Glossary words the hover note under the mouse left last frame.
    /// Call once a frame, before the key handlers.
    pub fn take_hovered_terms(&mut self, ctx: &egui::Context) {
        self.hovered_terms = ctx
            .data_mut(|d| d.remove_temp::<Vec<usize>>(note::hovered_terms_id()))
            .unwrap_or_default();
    }

    /// Note where a region was drawn this frame.
    pub fn drawn(&mut self, region: Option<Region>, rect: egui::Rect) {
        self.drawn.push((region, rect));
    }

    /// After all regions are drawn: remember the region a press landed in.
    /// Presses on menus, windows and cards over the regions do not count.
    /// While Focus mode is on, the choice stays as it is.
    pub fn finish_frame(&mut self, ctx: &egui::Context) {
        let drawn = std::mem::take(&mut self.drawn);
        if self.focus.is_some() {
            return;
        }
        let Some(pos) = ctx.input(|i| {
            i.pointer
                .any_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        }) else {
            return;
        };
        let on_top = ctx
            .layer_id_at(pos)
            .is_some_and(|l| l.order != egui::Order::Background);
        if on_top {
            return;
        }
        if let Some(region) = region_at(&drawn, pos) {
            self.last_pressed = region;
        }
    }

    /// The Status bar line while Focus mode is on.
    pub fn focus_status(&self) -> Option<&'static str> {
        self.focus.map(|_| "Focus mode: F11 shows every panel")
    }
}

impl EditorApp {
    /// The regions to draw this frame.
    pub fn visible_regions(&self) -> Visible {
        visible(self.shown_panels(), self.help.focus)
    }

    /// Whether the Help slot has a Guide tab: a running guide, the Rigging
    /// steps in Characters mode, or "Show every panel".
    fn guide_tab_shown(&self) -> bool {
        self.settings.show_every_panel
            || self.mode.panels().guide
            || self.guide.is_some()
            || self.guides.picker_open
            || self.guides.list_open
    }

    /// F1, F11, Ctrl+/ and Ctrl+Shift+P. None of them fires while typing in a text box.
    pub fn help_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let keys_sheet = KeyboardShortcut::new(Modifiers::COMMAND, Key::Slash);
        let performance_key = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
        let (keys, glossary, focus, performance) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&keys_sheet),
                i.consume_key(Modifiers::NONE, Key::F1),
                i.consume_key(Modifiers::NONE, Key::F11),
                i.consume_shortcut(&performance_key),
            )
        });
        if performance {
            self.open_performance();
        }
        if keys {
            self.open_keys();
        }
        if glossary {
            let terms = std::mem::take(&mut self.help.hovered_terms);
            self.open_glossary(terms);
        }
        if focus {
            self.toggle_focus();
        }
    }

    /// Open the Glossary, at these words if there are any.
    pub fn open_glossary(&mut self, terms: Vec<usize>) {
        let help = &mut self.help;
        help.glossary_open = true;
        help.tab = HelpTab::Glossary;
        if !terms.is_empty() {
            help.search.clear();
        }
        help.pointed = terms;
        self.message = "The Glossary is open at the foot of the left column.".into();
        self.keep_help_in_focus();
    }

    /// Open the Keyboard shortcuts list.
    pub fn open_keys(&mut self) {
        self.help.keys_open = true;
        self.help.tab = HelpTab::Keys;
        self.message = "Keyboard shortcuts are open at the foot of the left column.".into();
        self.keep_help_in_focus();
    }

    /// Open the guide list, or "What do you want to make?" with `picker`.
    pub fn open_guides(&mut self, picker: bool) {
        self.guides.picker_open = picker;
        self.guides.list_open = !picker;
        self.help.tab = HelpTab::Guide;
        self.message = if picker {
            "\"What do you want to make?\" is open at the foot of the left column.".into()
        } else {
            "The guides are listed at the foot of the left column.".into()
        };
        self.keep_help_in_focus();
    }

    /// Open What's new: the release notes.
    pub fn open_whats_new(&mut self) {
        self.help.whats_new_open = true;
        self.help.tab = HelpTab::WhatsNew;
        self.message = "What's new is open at the foot of the left column.".into();
        self.keep_help_in_focus();
    }

    /// Open the Performance tab: budget lights, advice and the profiler.
    pub fn open_performance(&mut self) {
        self.help.performance_open = true;
        self.help.tab = HelpTab::Performance;
        self.message = "Performance is open at the foot of the left column.".into();
        self.keep_help_in_focus();
    }

    /// In Focus mode, help asked for becomes the region kept.
    fn keep_help_in_focus(&mut self) {
        if self.help.focus.is_some_and(|r| r != Region::HelpSlot) {
            self.help.focus = Some(Region::HelpSlot);
            self.message = "Focus mode now keeps the help panel. F11 shows every panel.".into();
        }
    }

    /// Focus mode on or off.
    pub fn toggle_focus(&mut self) {
        if self.help.focus.take().is_some() {
            self.message = "Focus mode is off. Every panel is back.".into();
            return;
        }
        let keep = self.help.last_pressed;
        self.help.focus = Some(keep);
        self.message = match keep {
            Region::Viewport => "Focus mode: only the main view. F11 shows every panel.".into(),
            r => format!(
                "Focus mode: only the main view and the {}. F11 shows every panel.",
                r.name()
            ),
        };
    }

    /// The tab row of the Help slot, when it has more than one tab, and the
    /// tab to show.
    pub fn help_tabs(&mut self, ui: &mut egui::Ui) -> HelpTab {
        let guide_label = if self.mode == Mode::Characters {
            "Rigging steps"
        } else {
            "Guide"
        };
        let tabs: Vec<(HelpTab, &str)> = [
            (HelpTab::Guide, guide_label, self.guide_tab_shown()),
            (HelpTab::Glossary, "Glossary", self.help.glossary_open),
            (HelpTab::Keys, "Keyboard shortcuts", self.help.keys_open),
            (HelpTab::WhatsNew, "What's new", self.help.whats_new_open),
            (
                HelpTab::Performance,
                "Performance",
                self.help.performance_open,
            ),
            (HelpTab::Build, "Build", self.help.build_open),
        ]
        .into_iter()
        .filter(|t| t.2)
        .map(|(tab, label, _)| (tab, label))
        .collect();
        if !tabs.iter().any(|t| t.0 == self.help.tab) {
            self.help.tab = tabs.first().map_or(HelpTab::Guide, |t| t.0);
        }
        if tabs.len() > 1 {
            ui.horizontal(|ui| {
                for (tab, label) in &tabs {
                    if ui
                        .selectable_label(self.help.tab == *tab, *label)
                        .note(match tab {
                            HelpTab::Guide => "The steps of what you are doing now.",
                            HelpTab::Glossary => "Key words in plain language. F1",
                            HelpTab::Keys => "Every keyboard shortcut. Ctrl+/",
                            HelpTab::WhatsNew => "What changed in each version of TerraForge.",
                            HelpTab::Performance => {
                                "Whether this view fits your target devices, and where this computer spends each frame. Ctrl+Shift+P"
                            }
                            HelpTab::Build => {
                                "Build your game: a folder anyone can run, with no Terra Forge needed."
                            }
                        })
                        .clicked()
                    {
                        self.help.tab = *tab;
                    }
                }
            });
            ui.separator();
        }
        self.help.tab
    }

    /// A heading with a Close button at the right. Returns true when pressed.
    pub(crate) fn heading_with_close(ui: &mut egui::Ui, title: &str, hover: &str) -> bool {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = ui.button("Close").note(hover).clicked();
            });
        });
        close
    }

    /// The Glossary tab: a search box, the words the hover note pointed to,
    /// then every word in alphabetical order.
    pub fn glossary_panel(&mut self, ui: &mut egui::Ui) {
        if Self::heading_with_close(ui, "Glossary", "Closes the Glossary. F1 opens it again.") {
            self.help.glossary_open = false;
            self.help.pointed.clear();
            return;
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.help.search)
                .hint_text("Search words and meanings")
                .desired_width(f32::INFINITY),
        )
        .note("Finds a word by its name or by what it means.");
        let help = &self.help;
        let accent = ui.visuals().selection.bg_fill;
        if help.search.trim().is_empty() && !help.pointed.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("From the hover note").weak());
            for &i in &help.pointed {
                let term = &glossary::GLOSSARY[i];
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.5, accent))
                    .corner_radius(4.0)
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(term.word).strong());
                        ui.label(term.meaning);
                    });
            }
            ui.separator();
        }
        let mut shown = 0;
        for term in glossary::GLOSSARY
            .iter()
            .filter(|t| glossary::matches_search(t, &help.search))
        {
            ui.add_space(2.0);
            ui.label(RichText::new(term.word).strong());
            ui.label(term.meaning);
            shown += 1;
        }
        if shown == 0 {
            ui.label(RichText::new("No word matches. Try fewer letters.").weak());
        }
    }

    /// The What's new tab: an update that is ready (its notes from the
    /// releases page), then the notes of every version in this build, those
    /// since TerraForge last ran open and marked, the rest folded away.
    pub fn whats_new_panel(&mut self, ui: &mut egui::Ui) {
        use crate::release_notes::{self, NEXT_FILES, RELEASED_FILES};
        use crate::updater::CURRENT_VERSION;
        if Self::heading_with_close(
            ui,
            "What's new",
            "Closes What's new. Help > What's new opens it again.",
        ) {
            self.help.whats_new_open = false;
            return;
        }
        ui.label(RichText::new(format!("This is TerraForge {CURRENT_VERSION}.")).weak());
        let accent = ui.visuals().selection.bg_fill;

        if let Some(release) = self.updater.waiting_release() {
            ui.add_space(4.0);
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.5, accent))
                .corner_radius(4.0)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "TerraForge {} is ready to install",
                            release.version
                        ))
                        .strong(),
                    );
                    ui.label(RichText::new("Install it from Settings > Updates.").weak());
                    if release.notes.iter().all(|(_, text)| text.trim().is_empty()) {
                        ui.label(
                            "Its notes are not in TerraForge yet. They are on the releases page.",
                        );
                        if ui
                            .button("Open the releases page")
                            .note("Opens the TerraForge releases page in your browser.")
                            .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&release.page));
                        }
                    }
                    for (version, text) in &release.notes {
                        if text.trim().is_empty() {
                            continue;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("TerraForge {version}")).strong());
                        notes_lines(ui, text, true);
                    }
                });
        }

        if !NEXT_FILES.is_empty() {
            ui.add_space(4.0);
            egui::CollapsingHeader::new("In this build, not released yet")
                .id_salt("whats_new_next")
                .default_open(false)
                .show(ui, |ui| {
                    for (_, text) in NEXT_FILES {
                        for (kind, words) in release_notes::read_next_file(text).unwrap_or_default()
                        {
                            ui.label(format!(
                                "\u{2022}  {}: {}",
                                kind.word(),
                                release_notes::plain(&words)
                            ));
                        }
                    }
                });
        }

        let from = self.help.updated_from.as_deref();
        let new_count = RELEASED_FILES
            .iter()
            .filter(|(v, _)| release_notes::is_new_to_you(v, from, CURRENT_VERSION))
            .count();
        let mut earlier_shown = false;
        for (version, text) in RELEASED_FILES {
            let new = release_notes::is_new_to_you(version, from, CURRENT_VERSION);
            let open = new || (new_count == 0 && *version == CURRENT_VERSION);
            if open {
                ui.add_space(6.0);
                let title = format!("TerraForge {version}");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).heading());
                    if new {
                        ui.label(
                            RichText::new("New since you last opened TerraForge").color(accent),
                        );
                    }
                });
                notes_lines(ui, text, true);
                continue;
            }
            if !earlier_shown {
                ui.add_space(6.0);
                ui.label(RichText::new("Earlier versions").strong());
                earlier_shown = true;
            }
            egui::CollapsingHeader::new(format!("TerraForge {version}"))
                .id_salt(("whats_new", *version))
                .default_open(false)
                .show(ui, |ui| notes_lines(ui, text, true));
        }
        if RELEASED_FILES.is_empty() {
            ui.label(RichText::new("This build has no release notes.").weak());
        }
    }

    /// The Keyboard shortcuts tab: keys for every mode, then this mode's.
    pub fn keys_panel(&mut self, ui: &mut egui::Ui) {
        if Self::heading_with_close(
            ui,
            "Keyboard shortcuts",
            "Closes this list. Ctrl+/ opens it again.",
        ) {
            self.help.keys_open = false;
            return;
        }
        ui.checkbox(&mut self.help.keys_every_mode, "Show keys for every mode")
            .note("Lists the keys of all nine modes, not just this one.");
        keys_grid(ui, "keys_every", "Every mode", keys::every_mode());
        if self.help.keys_every_mode {
            for mode in Mode::ALL {
                keys_grid(
                    ui,
                    mode.label(),
                    &format!("{} mode", mode.label()),
                    keys::for_mode(mode),
                );
            }
        } else {
            keys_grid(
                ui,
                "keys_this_mode",
                &format!("{} mode", self.mode.label()),
                keys::for_mode(self.mode),
            );
        }
    }
}

/// A heading and two columns: keys, and what they do.
/// Release notes as labels: headings, points and words. `skip_title` leaves
/// out the `# TerraForge X.Y.Z` line where the caller shows its own.
fn notes_lines(ui: &mut egui::Ui, text: &str, skip_title: bool) {
    use crate::release_notes::Line;
    for line in crate::release_notes::lines(text) {
        match line {
            Line::Title(t) if !skip_title => {
                ui.label(RichText::new(t).heading());
            }
            Line::Title(_) => {}
            Line::Heading(t) => {
                ui.add_space(4.0);
                ui.label(RichText::new(t).strong());
            }
            Line::Point(t) => {
                ui.label(format!("\u{2022}  {t}"));
            }
            Line::Text(t) if t.starts_with("Released ") => {
                ui.label(RichText::new(t).weak());
            }
            Line::Text(t) => {
                ui.label(t);
            }
        }
    }
}

fn keys_grid<'a>(
    ui: &mut egui::Ui,
    id: &str,
    heading: &str,
    rows: impl Iterator<Item = &'a keys::Shortcut>,
) {
    let rows: Vec<_> = rows.collect();
    if rows.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(RichText::new(heading).strong());
    for (i, row) in rows.into_iter().enumerate() {
        ui.push_id((id, i), |ui| {
            ui.horizontal_top(|ui| {
                // A fixed column for the keys, so the actions line up.
                let key_width = (ui.available_width() * 0.4).clamp(70.0, 170.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(key_width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(key_width);
                        ui.add(egui::Label::new(RichText::new(row.keys).monospace()).wrap());
                    },
                );
                ui.add(egui::Label::new(row.action).wrap());
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn without_focus_everything_the_mode_shows_is_drawn() {
        let normal = Mode::Terrain.panels();
        assert_eq!(
            visible(normal, None),
            Visible {
                panels: normal,
                inspector: true
            }
        );
    }

    #[test]
    fn focus_keeps_only_the_one_region() {
        let normal = Panels::EVERY;
        let v = visible(normal, Some(Region::LeftColumn));
        assert!(v.panels.scene_list && v.panels.library);
        assert!(!v.panels.tool_shelf && !v.panels.guide && !v.panels.timeline && !v.inspector);

        let v = visible(normal, Some(Region::Inspector));
        assert_eq!(v.panels, Panels::NONE);
        assert!(v.inspector);

        let v = visible(normal, Some(Region::Viewport));
        assert_eq!(v.panels, Panels::NONE);
        assert!(!v.inspector);
    }

    #[test]
    fn a_kept_region_the_mode_lacks_leaves_the_viewport_alone() {
        // Sky and Weather has no Tool shelf and no Timeline.
        let normal = Mode::SkyWeather.panels();
        assert_eq!(
            visible(normal, Some(Region::ToolShelf)).panels,
            Panels::NONE
        );
        assert_eq!(visible(normal, Some(Region::Timeline)).panels, Panels::NONE);
        // The Inspector can always be kept.
        assert!(visible(normal, Some(Region::Inspector)).inspector);
        // And the choice comes back in a mode that has it.
        assert!(
            visible(Mode::Animate.panels(), Some(Region::Timeline))
                .panels
                .timeline
        );
    }

    #[test]
    fn focus_overrides_show_every_panel() {
        let v = visible(Panels::EVERY, Some(Region::Timeline));
        assert!(v.panels.timeline && !v.panels.tool_shelf && !v.panels.left_column());
    }

    #[test]
    fn a_press_counts_for_the_smallest_region_under_it() {
        let drawn = [
            (Some(Region::Viewport), rect(0.0, 0.0, 800.0, 600.0)),
            (None, rect(0.0, 0.0, 800.0, 40.0)), // tool options strip
            (Some(Region::HelpSlot), rect(800.0, 0.0, 300.0, 200.0)),
            (Some(Region::Inspector), rect(800.0, 200.0, 300.0, 400.0)),
        ];
        assert_eq!(
            region_at(&drawn, egui::pos2(400.0, 300.0)),
            Some(Region::Viewport)
        );
        assert_eq!(region_at(&drawn, egui::pos2(400.0, 20.0)), None);
        assert_eq!(
            region_at(&drawn, egui::pos2(900.0, 100.0)),
            Some(Region::HelpSlot)
        );
        assert_eq!(
            region_at(&drawn, egui::pos2(900.0, 300.0)),
            Some(Region::Inspector)
        );
        assert_eq!(region_at(&drawn, egui::pos2(2000.0, 300.0)), None);
    }

    #[test]
    fn focus_status_shows_only_while_on() {
        let mut help = HelpState::default();
        assert_eq!(help.focus_status(), None);
        help.focus = Some(Region::Viewport);
        assert!(help.focus_status().unwrap().contains("F11"));
    }

    fn editor() -> EditorApp {
        let dir = std::env::temp_dir().join(format!("tf_help_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        EditorApp::start(
            dir,
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            crate::layout::LayoutState::default(),
            None,
        )
    }

    #[test]
    fn focus_mode_keeps_the_region_last_pressed_and_turns_off_again() {
        let mut app = editor();
        app.help.last_pressed = Region::Inspector;
        app.toggle_focus();
        assert_eq!(app.help.focus, Some(Region::Inspector));
        assert!(app.message.contains("Inspector"));
        app.toggle_focus();
        assert_eq!(app.help.focus, None);
    }

    #[test]
    fn the_glossary_shows_the_help_slot_in_any_mode_until_closed() {
        let mut app = editor();
        app.set_mode(Mode::Terrain);
        assert!(!app.shown_panels().guide);
        app.open_glossary(vec![0]);
        assert!(app.shown_panels().guide);
        assert_eq!(app.help.tab, HelpTab::Glossary);
        assert_eq!(app.help.pointed, vec![0]);
        app.help.glossary_open = false;
        assert!(!app.shown_panels().guide);
    }

    #[test]
    fn whats_new_shows_the_help_slot_in_any_mode_until_closed() {
        let mut app = editor();
        app.set_mode(Mode::Terrain);
        assert!(!app.shown_panels().guide);
        app.open_whats_new();
        assert!(app.shown_panels().guide);
        assert_eq!(app.help.tab, HelpTab::WhatsNew);
        assert!(app.message.contains("What's new"));
        // Its Close button.
        let ctx = egui::Context::default();
        run(&ctx, input(vec![]), |ui| app.whats_new_panel(ui));
        app.help.whats_new_open = false;
        assert!(!app.shown_panels().guide);
    }

    #[test]
    fn asking_for_help_in_focus_mode_keeps_the_help_slot() {
        let mut app = editor();
        app.set_mode(Mode::Terrain);
        app.help.last_pressed = Region::ToolShelf;
        app.toggle_focus();
        app.open_keys();
        assert_eq!(app.help.focus, Some(Region::HelpSlot));
        assert!(app.message.contains("Focus mode now keeps the help panel"));
        let v = app.visible_regions();
        assert!(v.panels.guide && !v.inspector && !v.panels.tool_shelf);
    }

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(rect(0.0, 0.0, 1200.0, 800.0)),
            events,
            ..Default::default()
        }
    }

    /// One frame, with the texture changes a real renderer would take.
    fn run(ctx: &egui::Context, input: egui::RawInput, ui: impl FnMut(&mut egui::Ui)) {
        ctx.run_ui(input, ui).textures_delta.clear();
    }

    #[test]
    fn f1_over_a_hover_note_opens_the_glossary_at_its_words() {
        let ctx = egui::Context::default();
        let mut app = editor();
        let draw = |ctx: &egui::Context, events, app: &mut EditorApp| {
            let mut button_rect = egui::Rect::NOTHING;
            run(ctx, input(events), |ui| {
                app.help.take_hovered_terms(ui.ctx());
                app.help_shortcuts(ui.ctx());
                button_rect = ui
                    .button("Sculpt")
                    .note("Raise the heightmap with the brush.")
                    .rect;
            });
            button_rect
        };
        let over = draw(&ctx, vec![], &mut app).center();
        draw(&ctx, vec![egui::Event::PointerMoved(over)], &mut app);
        draw(&ctx, vec![], &mut app);
        let f1 = egui::Event::Key {
            key: egui::Key::F1,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        draw(&ctx, vec![f1], &mut app);
        assert!(app.help.glossary_open);
        let words: Vec<&str> = app
            .help
            .pointed
            .iter()
            .map(|&i| glossary::GLOSSARY[i].word)
            .collect();
        assert_eq!(words, ["Heightmap", "Brush"]);
    }

    #[test]
    fn the_help_slot_draws_every_tab() {
        let ctx = egui::Context::default();
        let mut app = editor();
        app.open_glossary(vec![0, 1]);
        app.open_keys();
        app.help.keys_every_mode = true;
        app.open_whats_new();
        // An update waiting, one version with notes and one without, and
        // every version in this build new since the last start.
        app.help.updated_from = Some("0.0.1".into());
        app.updater.status = crate::updater::Status::Available(crate::updater::Release {
            version: "99.0.0".into(),
            page: crate::updater::RELEASES_PAGE.into(),
            file_name: "TerraForge-99.0.0-windows-x64-setup.exe".into(),
            url: "https://github.com/".into(),
            size: 1,
            notes: vec![
                ("99.0.0".into(), "## New\n\n- A **big** one".into()),
                ("98.0.0".into(), String::new()),
            ],
        });
        for tab in [HelpTab::Glossary, HelpTab::Keys, HelpTab::WhatsNew] {
            app.help.tab = tab;
            run(&ctx, input(vec![]), |ui| {
                assert_eq!(app.help_tabs(ui), tab);
                app.glossary_panel(ui);
                app.keys_panel(ui);
                app.whats_new_panel(ui);
            });
        }
        // Closing them all leaves the Guide tab, which Terrain mode does not show.
        app.help.glossary_open = false;
        app.help.keys_open = false;
        app.help.whats_new_open = false;
        run(&ctx, input(vec![]), |ui| {
            assert_eq!(app.help_tabs(ui), HelpTab::Guide);
        });
    }
}
