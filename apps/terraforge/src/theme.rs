//! Calm, predictable styling. Larger controls and spacing than egui's
//! defaults, muted accent colours, and an optional high-contrast scheme.
//!
//! The built-in look is written in this file: [`built_in`] gives each
//! theme's colours and [`Sizes::default`] the spacing and text sizes. A theme
//! file, `theme.json` in TerraForge's folder, can change any of them without
//! rebuilding: Settings > Theme file makes one with every value in it, and
//! TerraForge shows each save of it within a second ([`ThemeWatch`]).
//! docs/engine/interface.md has the names in the file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::settings::{Settings, Theme};
use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};
use serde::{Deserialize, Serialize};

/// The theme file's name, in TerraForge's folder.
pub const THEME_FILE: &str = "theme.json";

/// How often the theme file is looked at for changes.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// Spacing, sizes and text sizes, the same for every theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    /// Space between controls, across and down, in points.
    pub item_spacing: [f32; 2],
    /// Space inside a button around its words, across and down.
    pub button_padding: [f32; 2],
    /// Height of buttons, boxes and sliders.
    pub control_height: f32,
    pub slider_width: f32,
    /// Roundness of windows and menus.
    pub corner_radius: u8,
    pub heading_text: f32,
    pub body_text: f32,
    pub button_text: f32,
    pub small_text: f32,
    /// Text in a fixed-width font, such as C# scripts.
    pub code_text: f32,
    /// How long menus and panels take to open, in seconds, when Reduce
    /// motion is off.
    pub animation_seconds: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            item_spacing: [8.0, 8.0],
            button_padding: [10.0, 6.0],
            control_height: 28.0,
            slider_width: 160.0,
            corner_radius: 6,
            heading_text: 19.0,
            body_text: 15.0,
            button_text: 15.0,
            small_text: 12.5,
            code_text: 14.0,
            animation_seconds: 0.08,
        }
    }
}

/// A colour written as `#rrggbb`, or `#rrggbbaa` when see-through. The
/// digits are egui's own bytes for the colour (see-through colours are kept
/// with red, green and blue already multiplied by how solid they are), so a
/// colour always reads back exactly as it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour(pub Color32);

impl Serialize for Colour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let [r, g, b, a] = self.0.to_array();
        let text = if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        };
        s.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        parse_colour(&text).map(Colour).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "\"{text}\" isn't a colour. Write one as # and six hex digits, like \"#262a30\""
            ))
        })
    }
}

fn parse_colour(text: &str) -> Option<Color32> {
    let hex = text.trim().strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) || !(hex.len() == 6 || hex.len() == 8) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let a = if hex.len() == 8 { byte(6)? } else { 255 };
    Some(Color32::from_rgba_premultiplied(
        byte(0)?,
        byte(2)?,
        byte(4)?,
        a,
    ))
}

/// Every colour the theme file can set, by its name in the file, and the
/// part of egui's look it is.
fn colour_slots(v: &mut egui::Visuals) -> [(&'static str, &mut Color32); 16] {
    [
        ("background", &mut v.extreme_bg_color),
        ("panel", &mut v.panel_fill),
        ("window", &mut v.window_fill),
        ("raised", &mut v.faint_bg_color),
        ("window_border", &mut v.window_stroke.color),
        ("lines", &mut v.widgets.noninteractive.bg_stroke.color),
        ("text", &mut v.widgets.noninteractive.fg_stroke.color),
        ("button", &mut v.widgets.inactive.weak_bg_fill),
        ("button_hovered", &mut v.widgets.hovered.weak_bg_fill),
        ("button_text", &mut v.widgets.inactive.fg_stroke.color),
        ("slider_rail", &mut v.widgets.inactive.bg_fill),
        ("accent", &mut v.selection.bg_fill),
        ("on_accent", &mut v.selection.stroke.color),
        ("link", &mut v.hyperlink_color),
        ("warning", &mut v.warn_fg_color),
        ("error", &mut v.error_fg_color),
    ]
}

/// The names of the colours a theme file can set.
pub fn colour_names() -> Vec<&'static str> {
    let mut v = egui::Visuals::dark();
    colour_slots(&mut v).into_iter().map(|(n, _)| n).collect()
}

/// What the theme file holds. Anything left out keeps the built-in value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeFile {
    /// A note for whoever opens the file.
    pub about: String,
    pub calm_dark: BTreeMap<String, Colour>,
    pub calm_light: BTreeMap<String, Colour>,
    pub high_contrast: BTreeMap<String, Colour>,
    pub sizes: Sizes,
}

const ABOUT: &str = "TerraForge's look. Change a colour (#rrggbb) or a size and save: TerraForge shows it within a second. Delete a line to go back to the built-in value, or delete the file for the whole built-in look. docs/engine/interface.md explains every name.";

impl Default for ThemeFile {
    /// Nothing changed: the built-in look.
    fn default() -> Self {
        Self {
            about: ABOUT.into(),
            calm_dark: BTreeMap::new(),
            calm_light: BTreeMap::new(),
            high_contrast: BTreeMap::new(),
            sizes: Sizes::default(),
        }
    }
}

impl ThemeFile {
    /// Every built-in colour and size written out, ready to change.
    pub fn every_value() -> Self {
        let read = |theme| {
            let mut v = built_in(theme);
            colour_slots(&mut v)
                .into_iter()
                .map(|(name, c)| (name.to_string(), Colour(*c)))
                .collect()
        };
        Self {
            calm_dark: read(Theme::CalmDark),
            calm_light: read(Theme::CalmLight),
            high_contrast: read(Theme::HighContrast),
            ..Self::default()
        }
    }

    /// Read a theme file's text, or say in plain words what is wrong with it.
    pub fn read(text: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(text).map_err(|e| {
            format!(
                "The theme file has a mistake on line {}: {e}. TerraForge keeps the last look that worked.",
                e.line()
            )
        })?;
        let names = colour_names();
        for (theme, colours) in [
            ("calm_dark", &file.calm_dark),
            ("calm_light", &file.calm_light),
            ("high_contrast", &file.high_contrast),
        ] {
            if let Some(bad) = colours.keys().find(|k| !names.contains(&k.as_str())) {
                return Err(format!(
                    "The theme file's {theme} has no colour called \"{bad}\". The colours are: {}.",
                    names.join(", ")
                ));
            }
        }
        Ok(file)
    }

    fn colours(&self, theme: Theme) -> &BTreeMap<String, Colour> {
        match theme {
            Theme::CalmDark => &self.calm_dark,
            Theme::CalmLight => &self.calm_light,
            Theme::HighContrast => &self.high_contrast,
        }
    }
}

/// A theme's built-in colours with the theme file's colours on top.
pub fn visuals(theme: Theme, file: &ThemeFile) -> egui::Visuals {
    let mut v = built_in(theme);
    let colours = file.colours(theme);
    for (name, slot) in colour_slots(&mut v) {
        if let Some(c) = colours.get(name) {
            *slot = c.0;
        }
    }
    v
}

pub fn apply(ctx: &egui::Context, s: &Settings, file: &ThemeFile) {
    ctx.set_zoom_factor(s.ui_scale);
    let z = &file.sizes;

    let mut visuals = visuals(s.theme, file);
    visuals.window_corner_radius = z.corner_radius.into();
    visuals.menu_corner_radius = z.corner_radius.into();

    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(z.item_spacing[0], z.item_spacing[1]);
    style.spacing.button_padding = egui::vec2(z.button_padding[0], z.button_padding[1]);
    style.spacing.interact_size.y = z.control_height;
    style.spacing.slider_width = z.slider_width;
    style.animation_time = if s.reduce_motion {
        0.0
    } else {
        z.animation_seconds
    };
    style.interaction.tooltip_delay = s.hover_speed.delay();
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(z.heading_text)),
        (TextStyle::Body, FontId::proportional(z.body_text)),
        (TextStyle::Button, FontId::proportional(z.button_text)),
        (TextStyle::Small, FontId::proportional(z.small_text)),
        (TextStyle::Monospace, FontId::monospace(z.code_text)),
    ]
    .into();
    ctx.set_global_style(style);
    ctx.add_widget_theme::<egui::widget_style::ButtonStyle>(Boxes);
}

/// Buttons that egui draws with no box until you hover them (tabs, chips,
/// choices such as Soft, Linear, Hard) get a filled box with an edge, so
/// every choice reads as something to press and the picked one stands out
/// by its colour, not by being the only one with a box (docs/UI-RULES.md).
struct Boxes;

impl egui::theme::StyleProvider<egui::widget_style::ButtonStyle> for Boxes {
    fn style(
        &mut self,
        args: &egui::widget_style::StyleArgs<'_>,
    ) -> egui::widget_style::ButtonStyle {
        let mut s: egui::widget_style::ButtonStyle = egui::theme::DefaultStyle.style(args);
        let hidden = args.has_class(&egui::Button::CLASS_HIDE_FRAME_WHEN_INACTIVE);
        let frame = &mut s.atom_layout.frame;
        let inactive = args.state == egui::widget_style::WidgetState::Inactive;
        // A button with no frame at all (frame(false)) has no margin: left alone.
        let w = &args.style.visuals.widgets;
        if hidden && inactive && frame.inner_margin != egui::Margin::ZERO {
            *frame = frame
                .fill(w.inactive.weak_bg_fill)
                .apply_stroke_and_expansion_without_layout_shift(w.noninteractive.bg_stroke, 0.0);
        } else if inactive && frame.fill != Color32::TRANSPARENT && frame.stroke.width == 0.0 {
            // Plain buttons get the same edge, so they don't melt into the panel.
            *frame = frame
                .apply_stroke_and_expansion_without_layout_shift(w.noninteractive.bg_stroke, 0.0);
        }
        s
    }
}

/// The theme file, read again whenever it is saved.
pub struct ThemeWatch {
    pub path: PathBuf,
    /// What is shown now: the file as last read without mistakes.
    pub file: ThemeFile,
    /// The mistake in the file, until it is fixed.
    pub problem: Option<String>,
    /// When the file was last changed, as last seen; `None` while there is no file.
    seen: Option<SystemTime>,
    looked: Option<Instant>,
}

impl ThemeWatch {
    pub fn new(work_dir: &Path) -> Self {
        Self {
            path: work_dir.join(THEME_FILE),
            file: ThemeFile::default(),
            problem: None,
            seen: None,
            looked: None,
        }
    }

    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    /// Look at the file, at most once a second. `Some(Ok)` when the look
    /// changed, `Some(Err)` with a new mistake to tell the person about.
    pub fn poll(&mut self) -> Option<Result<(), String>> {
        if self.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
            return None;
        }
        self.check_now()
    }

    /// Look at the file now.
    pub fn check_now(&mut self) -> Option<Result<(), String>> {
        self.looked = Some(Instant::now());
        let changed = std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok();
        if changed == self.seen {
            return None;
        }
        self.seen = changed;
        if changed.is_none() {
            // The file was deleted: back to the built-in look.
            self.problem = None;
            if self.file == ThemeFile::default() {
                return None;
            }
            self.file = ThemeFile::default();
            return Some(Ok(()));
        }
        let read = std::fs::read_to_string(&self.path)
            .map_err(|e| format!("TerraForge couldn't read the theme file: {e}."))
            .and_then(|text| ThemeFile::read(&text));
        match read {
            Ok(file) => {
                self.problem = None;
                let changed = file != self.file;
                self.file = file;
                changed.then_some(Ok(()))
            }
            Err(e) => {
                self.problem = Some(e.clone());
                Some(Err(e))
            }
        }
    }

    /// Write a theme file with every built-in value, if there isn't one.
    pub fn make(&mut self) -> Result<(), String> {
        if self.exists() {
            return Ok(());
        }
        let text =
            serde_json::to_string_pretty(&ThemeFile::every_value()).map_err(|e| e.to_string())?;
        std::fs::write(&self.path, text + "\n")
            .map_err(|e| format!("TerraForge couldn't write the theme file: {e}."))?;
        self.looked = None;
        Ok(())
    }
}

/// A theme's built-in colours, before the theme file.
pub fn built_in(theme: Theme) -> egui::Visuals {
    match theme {
        Theme::CalmDark => calm_dark(),
        Theme::CalmLight => calm_light(),
        Theme::HighContrast => high_contrast(),
    }
}

/// Colours from the interface spec (docs/UI-RULES.md): one calm grey for
/// every panel, one soft blue accent, text at well over 4.5:1 contrast.
fn calm_dark() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    let background = Color32::from_rgb(0x1E, 0x21, 0x26);
    let panel = Color32::from_rgb(0x26, 0x2A, 0x30);
    let raised = Color32::from_rgb(0x2E, 0x33, 0x3A);
    let border = Color32::from_rgb(0x3A, 0x40, 0x48);
    let text = Color32::from_rgb(0xE6, 0xE8, 0xEB);
    let accent = Color32::from_rgb(0x6F, 0xA8, 0xDC);
    v.panel_fill = panel;
    v.window_fill = panel;
    v.extreme_bg_color = background;
    v.faint_bg_color = raised;
    v.selection.bg_fill = accent;
    // Dark words on the accent, so selected buttons stay easy to read.
    v.selection.stroke = Stroke::new(1.0, background);
    v.hyperlink_color = accent;
    v.window_stroke = Stroke::new(1.0, border);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    v.widgets.noninteractive.fg_stroke.color = text;
    // Slider rails and checkbox boxes, a step lighter than buttons so they show.
    v.widgets.inactive.bg_fill = border;
    v.widgets.inactive.weak_bg_fill = raised;
    v.widgets.inactive.fg_stroke.color = text;
    v
}

fn calm_light() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    let accent = Color32::from_rgb(150, 196, 204);
    v.panel_fill = Color32::from_rgb(238, 236, 231);
    v.window_fill = Color32::from_rgb(244, 242, 238);
    v.selection.bg_fill = accent;
    v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(20, 40, 45));
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(40, 40, 40);
    v
}

fn high_contrast() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::BLACK;
    v.window_fill = Color32::BLACK;
    v.extreme_bg_color = Color32::BLACK;
    v.selection.bg_fill = Color32::from_rgb(255, 210, 0);
    v.selection.stroke = Stroke::new(2.0, Color32::BLACK);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke = Stroke::new(1.5, Color32::WHITE);
        w.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_gray(20);
    v.widgets.inactive.bg_fill = Color32::from_gray(20);
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(60);
    v.widgets.hovered.bg_fill = Color32::from_gray(60);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_every_value_changes_nothing() {
        let file = ThemeFile::every_value();
        for theme in Theme::ALL {
            assert_eq!(visuals(theme, &file), built_in(theme), "{theme:?}");
        }
        assert_eq!(file.sizes, Sizes::default());
    }

    #[test]
    fn the_written_file_reads_back_the_same() {
        let file = ThemeFile::every_value();
        let text = serde_json::to_string_pretty(&file).unwrap();
        assert!(text.contains("\"panel\": \"#262a30\""), "{text}");
        assert_eq!(ThemeFile::read(&text).unwrap(), file);
    }

    #[test]
    fn a_short_file_changes_only_what_it_names() {
        let file = ThemeFile::read(
            r##"{"calm_dark": {"accent": "#ff8800"}, "sizes": {"body_text": 18}}"##,
        )
        .unwrap();
        let v = visuals(Theme::CalmDark, &file);
        assert_eq!(v.selection.bg_fill, Color32::from_rgb(0xff, 0x88, 0x00));
        assert_eq!(v.panel_fill, built_in(Theme::CalmDark).panel_fill);
        assert_eq!(visuals(Theme::CalmLight, &file), built_in(Theme::CalmLight));
        assert_eq!(file.sizes.body_text, 18.0);
        assert_eq!(file.sizes.heading_text, Sizes::default().heading_text);
        assert_eq!(ThemeFile::read("{}").unwrap(), ThemeFile::default());
    }

    #[test]
    fn mistakes_say_what_is_wrong_and_where() {
        let e = ThemeFile::read("{\n  \"calm_dark\": {\"panel\": \"blue\"}\n}").unwrap_err();
        assert!(e.contains("line 2") && e.contains("isn't a colour"), "{e}");
        let e = ThemeFile::read(r##"{"calm_dark": {"pannel": "#000000"}}"##).unwrap_err();
        assert!(
            e.contains("\"pannel\"") && e.contains("panel, window"),
            "{e}"
        );
        let e = ThemeFile::read(r#"{"sizes": {"body": 3}}"#).unwrap_err();
        assert!(e.contains("body_text"), "{e}");
        assert!(ThemeFile::read("{").is_err());
    }

    #[test]
    fn colours_read_with_and_without_see_through() {
        assert_eq!(
            parse_colour("#262A30"),
            Some(Color32::from_rgb(0x26, 0x2a, 0x30))
        );
        assert_eq!(
            parse_colour("#00000080"),
            Some(Color32::from_rgba_premultiplied(0, 0, 0, 0x80))
        );
        assert_eq!(parse_colour("262a30"), None);
        assert_eq!(parse_colour("#26a"), None);
        assert_eq!(parse_colour("#zzzzzz"), None);
    }

    #[test]
    fn the_watch_follows_saves_mistakes_and_deletes() {
        let dir = std::env::temp_dir().join(format!("tf-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut w = ThemeWatch::new(&dir);
        assert_eq!(w.check_now(), None, "no file, nothing to change");

        w.make().unwrap();
        assert!(w.exists());
        assert_eq!(w.check_now(), Some(Ok(())));
        assert_eq!(w.file, ThemeFile::every_value());

        // A mistake keeps the last look and says so once.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&w.path, "{ oops").unwrap();
        bump(&w.path);
        assert!(matches!(w.check_now(), Some(Err(_))));
        assert!(w.problem.is_some());
        assert_eq!(w.file, ThemeFile::every_value());
        assert_eq!(w.check_now(), None);

        // Fixing it shows the new look.
        std::fs::write(&w.path, r##"{"calm_dark": {"accent": "#ff8800"}}"##).unwrap();
        bump(&w.path);
        assert_eq!(w.check_now(), Some(Ok(())));
        assert!(w.problem.is_none());
        assert_eq!(
            w.file.calm_dark["accent"],
            Colour(Color32::from_rgb(0xff, 0x88, 0))
        );

        // Deleting it goes back to the built-in look.
        std::fs::remove_file(&w.path).unwrap();
        assert_eq!(w.check_now(), Some(Ok(())));
        assert_eq!(w.file, ThemeFile::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Move the file's changed time on, as a later save would, on file
    /// systems that only keep whole seconds.
    fn bump(path: &Path) {
        let f = std::fs::File::options().write(true).open(path).unwrap();
        let later = SystemTime::now() + Duration::from_secs(5 + bumps());
        f.set_modified(later).unwrap();
    }

    fn bumps() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    }
}
