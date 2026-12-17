//! Calm, predictable styling. Larger controls and spacing than egui's
//! defaults, muted accent colours, and an optional high-contrast scheme.

use crate::settings::{Settings, Theme};
use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};

pub fn apply(ctx: &egui::Context, s: &Settings) {
    ctx.set_zoom_factor(s.ui_scale);

    let mut visuals = match s.theme {
        Theme::CalmDark => calm_dark(),
        Theme::CalmLight => calm_light(),
        Theme::HighContrast => high_contrast(),
    };
    visuals.window_corner_radius = 6.into();
    visuals.menu_corner_radius = 6.into();

    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.slider_width = 160.0;
    style.animation_time = if s.reduce_motion { 0.0 } else { 0.08 };
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(19.0)),
        (TextStyle::Body, FontId::proportional(15.0)),
        (TextStyle::Button, FontId::proportional(15.0)),
        (TextStyle::Small, FontId::proportional(12.5)),
        (TextStyle::Monospace, FontId::monospace(14.0)),
    ]
    .into();
    ctx.set_global_style(style);
}

fn calm_dark() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    let accent = Color32::from_rgb(86, 140, 150);
    v.panel_fill = Color32::from_rgb(34, 36, 38);
    v.window_fill = Color32::from_rgb(38, 40, 42);
    v.extreme_bg_color = Color32::from_rgb(24, 25, 27);
    v.selection.bg_fill = accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = Color32::from_rgb(140, 190, 200);
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(210, 210, 205);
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
