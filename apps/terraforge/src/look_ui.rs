//! The Look panel: ready-made looks first, a before/after switch, up to six
//! sliders, the rest under Advanced. Hovering a look shows it in the view
//! before anything changes. Changes are recorded in the one undo list by
//! `EditorApp::commit_look_change` once the mouse is let go.

use crate::help::Note;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_look::{LookPreset, LookSettings};

/// What the panel asks the app to do this frame.
#[derive(Default)]
pub struct LookPanelOut {
    /// A ready-made look under the mouse, to show in the view without applying it.
    pub hovered: Option<LookPreset>,
}

pub fn look_panel(
    ui: &mut egui::Ui,
    look: &mut LookSettings,
    show_before: &mut bool,
) -> LookPanelOut {
    let mut out = LookPanelOut::default();
    ui.label(
        RichText::new(
            "A painted or drawn style for the whole scene: ground, plants, objects and characters. Point at a look to preview it, click to use it. Ctrl+Z undoes any change.",
        )
        .weak(),
    );
    ui.add_space(6.0);

    // What you need right now: pick a look and compare it.
    ui_kit::heading(ui, Kind::Start, "Looks");
    let current = LookPreset::matching(look);
    egui::Grid::new("look_presets")
        .num_columns(2)
        .show(ui, |ui| {
            for (i, p) in LookPreset::ALL.into_iter().enumerate() {
                let button = egui::Button::selectable(current == Some(p), p.label())
                    .min_size(egui::vec2(120.0, 28.0));
                let r = ui.add(button).note(card(p.label(), p.help()));
                if r.hovered() && current != Some(p) {
                    out.hovered = Some(p);
                }
                if r.clicked() {
                    *look = p.settings();
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    ui.label(
        RichText::new(match current {
            Some(p) => format!("Now: {}.", p.label()),
            None => "Now: your own look.".to_string(),
        })
        .weak(),
    );
    ui.add_space(4.0);

    // Before and after: only changes the view, so it is not in the History.
    ui.horizontal(|ui| {
        ui.label("Show");
        ui.selectable_value(show_before, true, "Before").note(card(
            "Before",
            "Shows the scene without the look, so you can compare. Nothing is changed.",
        ));
        ui.selectable_value(show_before, false, "After")
            .note(card("After", "Shows the scene with the look."));
    });
    if *show_before {
        ui.label(RichText::new("Showing the scene without the look.").italics());
    }
    let before = look.clone();
    ui.checkbox(&mut look.enabled, "Look on").note(card(
        "Look on",
        "Off shows the scene as it is lit, but keeps these settings.",
    ));
    ui.add_space(6.0);

    let sections = Sections::new("look").first_open("main");
    let bands_word = if look.light_steps == 0 {
        "Smooth light".to_string()
    } else {
        format!("{} light bands", look.light_steps)
    };
    let summary = format!("{bands_word}, lines {:.1} px", look.outline_width);
    sections.show(
        ui,
        "main",
        Kind::Look,
        "Bands, lines and paper",
        summary,
        |ui| {
            let mut bands = look.light_steps as f32;
            if slider(
                ui,
                "Light bands",
                egui::Slider::new(&mut bands, 0.0..=6.0)
                    .step_by(1.0)
                    .custom_formatter(|v, _| {
                        if v < 0.5 {
                            "Smooth".into()
                        } else {
                            format!("{v:.0}")
                        }
                    }),
                "Smooth light, or light in flat bands like a cartoon. 2 or 3 bands is typical.",
            )
            .changed()
            {
                // One band means "all lit", which is no use, so skip it.
                look.light_steps = match bands.round() as u32 {
                    1 => 2,
                    n => n,
                };
            }
            slider(
                ui,
                "Outline width",
                egui::Slider::new(&mut look.outline_width, 0.0..=6.0)
                    .suffix(" px")
                    .fixed_decimals(1),
                "Ink lines around shapes, in pixels of a 1080-high picture. 0 means no outlines.",
            );
            percent_slider(
                ui,
                "Hatching",
                &mut look.hatching,
                "Pen lines in the darker parts of the picture.",
            );
            percent_slider(
                ui,
                "Paper wash",
                &mut look.paper_tint,
                "How much colour gives way to the paper, keeping light and dark.",
            );
            percent_slider(
                ui,
                "Paper grain",
                &mut look.grain,
                "The texture of rough paper over the picture.",
            );
            let mut strength = look.saturation * 100.0;
            if slider(
                ui,
                "Colour strength",
                egui::Slider::new(&mut strength, 0.0..=150.0)
                    .suffix(" %")
                    .fixed_decimals(0),
                "0 % is grey, 100 % is the scene's own colour, above that is stronger.",
            )
            .changed()
            {
                look.saturation = strength / 100.0;
            }
        },
    );

    let summary = format!("Painted colour {:.0} %", look.tint_amount * 100.0);
    sections.show(
        ui,
        "light",
        Kind::Look,
        "Light and shadow colour",
        summary,
        |ui| {
            percent_slider(
                ui,
                "Band edges",
                &mut look.step_softness,
                "How soft the edge between two light bands is. 0 % is a hard line.",
            );
            colour(
                ui,
                "Shadow colour",
                &mut look.shadow_tint,
                "Colour painted into the shaded side. A cool blue is classic.",
            );
            colour(
                ui,
                "Light colour",
                &mut look.light_tint,
                "Colour painted into the lit side. A warm yellow is classic.",
            );
            percent_slider(
                ui,
                "Painted colour",
                &mut look.tint_amount,
                "How strongly the shadow and light colours paint the scene.",
            );
        },
    );
    let summary = format!(
        "Outlines {:.0} %, folds {:.0} %",
        look.outline_amount * 100.0,
        look.crease_lines * 100.0
    );
    sections.show(ui, "ink", Kind::Look, "Ink", summary, |ui| {
        colour(
            ui,
            "Ink colour",
            &mut look.ink,
            "Colour of outlines and hatching.",
        );
        percent_slider(
            ui,
            "Outline strength",
            &mut look.outline_amount,
            "How dark the outlines are.",
        );
        percent_slider(
            ui,
            "Lines on folds",
            &mut look.crease_lines,
            "Also draw lines where a surface folds or creases, not only around shapes.",
        );
    });
    let summary = format!(
        "Gap {:.1} px at {:.0}°",
        look.hatch_spacing, look.hatch_angle
    );
    sections.show(ui, "hatching", Kind::Shape, "Hatching", summary, |ui| {
        slider(
            ui,
            "Hatch gap",
            egui::Slider::new(&mut look.hatch_spacing, 3.0..=24.0)
                .suffix(" px")
                .fixed_decimals(1),
            "Space between hatch lines, in pixels of a 1080-high picture.",
        );
        percent_slider(
            ui,
            "Hatch line width",
            &mut look.hatch_width,
            "How thick each hatch line is, as a share of the gap.",
        );
        slider(
            ui,
            "Hatch angle",
            egui::Slider::new(&mut look.hatch_angle, 0.0..=180.0).suffix("°"),
            "Direction of the first hatch lines. Darker parts add crossing lines.",
        );
        percent_slider(
            ui,
            "Hatch starts below",
            &mut look.hatch_light,
            "Brightness under which hatch lines start. Higher hatches more of the picture.",
        );
    });
    let summary = format!(
        "Grain {:.1} px, sky as paper {:.0} %",
        look.grain_size,
        look.sky_wash * 100.0
    );
    sections.show(ui, "paper", Kind::More, "Paper", summary, |ui| {
        colour(ui, "Paper colour", &mut look.paper, "Colour of the paper.");
        slider(
            ui,
            "Grain size",
            egui::Slider::new(&mut look.grain_size, 1.0..=12.0)
                .suffix(" px")
                .fixed_decimals(1),
            "Size of the paper texture, in pixels of a 1080-high picture.",
        );
        percent_slider(
            ui,
            "Sky as paper",
            &mut look.sky_wash,
            "The sky fades to plain paper.",
        );
    });

    // Any change to a setting turns the look on.
    if !before.enabled && !look.enabled && !look.same_as(&before) {
        look.enabled = true;
    }
    out
}

/// Hover card text: the name, then one sentence.
fn card(name: &str, sentence: &str) -> String {
    format!("{name}\n{sentence}")
}

/// Name on its own line, then the slider, so long names never get cut off.
fn slider(ui: &mut egui::Ui, name: &str, s: egui::Slider<'_>, sentence: &str) -> egui::Response {
    let label = ui.label(name);
    // Screen readers name the slider by the label above it.
    ui.add(s).labelled_by(label.id).note(card(name, sentence))
}

/// A 0 to 1 amount shown as 0 to 100 %.
fn percent_slider(ui: &mut egui::Ui, name: &str, value: &mut f32, sentence: &str) {
    let mut pct = *value * 100.0;
    if slider(
        ui,
        name,
        egui::Slider::new(&mut pct, 0.0..=100.0)
            .suffix(" %")
            .fixed_decimals(0),
        sentence,
    )
    .changed()
    {
        *value = pct / 100.0;
    }
}

/// A colour well. Colours are kept as linear light, as the shaders use them.
fn colour(ui: &mut egui::Ui, name: &str, value: &mut [f32; 3], sentence: &str) {
    ui.horizontal(|ui| {
        ui.color_edit_button_rgb(value).note(card(name, sentence));
        ui.label(name);
    });
}
