//! The Effects Inspector: presets first, then the effect, its emitters, and
//! the chosen emitter's settings. Simple detail shows what most effects
//! need; Full shows everything.

use crate::app::EditorApp;
use crate::settings::Detail;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_fx::{
    Attract, Blend, Burst, Colour, CountRange, CurveShape, Emitter, Facing, Gradient, Look, Motion,
    ParticleMesh, Picture, Preset, Range, RippleAsk, Shape, Space, Sprite, SpriteSheet, Start,
    SubEmitter, SubWhen, Trail,
};

impl EditorApp {
    pub fn effects_inspector(&mut self, ui: &mut egui::Ui) {
        let full = self.settings.detail == Detail::Full;
        let materials: Vec<String> = self
            .materials
            .library
            .iter()
            .map(|m| m.material.name.clone())
            .collect();
        let sections = Sections::new("effects").first_open("presets");

        if let Some(p) = &self.fx.preview {
            // While a preset shows, only the presets matter.
            ui_kit::heading(ui, Kind::Start, "Start from a preset");
            ui.label(
                RichText::new(format!(
                    "Showing {} on the stage. Use the strip above the stage to keep it.",
                    p.effect.name
                ))
                .strong(),
            );
            self.preset_buttons(ui);
            return; // settings are for the open effect, not the preview
        }

        // What you need right now: play it and scrub through it.
        ui_kit::heading(ui, Kind::Play, "Preview");
        self.play_controls(ui);
        ui.add_space(6.0);

        sections.show(
            ui,
            "presets",
            Kind::Start,
            "Start from a preset",
            format!("{} ready-made effects", Preset::ALL.len()),
            |ui| {
                ui.label(
                    RichText::new(
                        "Shows it first. You can use it, add it to your effect, or cancel.",
                    )
                    .weak(),
                );
                self.preset_buttons(ui);
            },
        );

        let fx = &mut self.fx;
        let effect = &mut fx.effect;
        let summary = format!(
            "{}, {:.1} s",
            if effect.repeats {
                "Repeats"
            } else {
                "Plays once"
            },
            effect.duration
        );
        sections.show(ui, "effect", Kind::Play, "Whole effect", summary, |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(
                    egui::TextEdit::singleline(&mut effect.name)
                        .desired_width(ui.available_width()),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut effect.repeats, false, "Plays once")
                    .on_hover_text("For hits, splashes and spells that end.");
                ui.selectable_value(&mut effect.repeats, true, "Repeats")
                    .on_hover_text("For fires, auras and portals that keep going.");
            });
            crate::app::labeled(
                ui,
                "Length (seconds)",
                egui::Slider::new(&mut effect.duration, 0.1..=10.0),
            );
            if full {
                ui.label("Turn the whole effect (degrees)");
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut effect.turn.x)
                            .prefix("Tip ")
                            .speed(1.0),
                    );
                    ui.add(
                        egui::DragValue::new(&mut effect.turn.y)
                            .prefix("Turn ")
                            .speed(1.0),
                    );
                    ui.add(
                        egui::DragValue::new(&mut effect.turn.z)
                            .prefix("Roll ")
                            .speed(1.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Random seed");
                    ui.add(egui::DragValue::new(&mut effect.seed));
                })
                .response
                .on_hover_text(
                    "The same seed gives the same particles every time, here and in tests.",
                );
            }
        });

        let summary = format!(
            "{}{}",
            effect.preview.motion.label(),
            if fx.water { ", water on" } else { "" }
        );
        let wind = tf_weather::wind_word(self.weather.wind_speed);
        sections.show(ui, "stage", Kind::World, "Preview stage", summary, |ui| {
            ui.label("How the preview moves");
            ui.horizontal_wrapped(|ui| {
                for m in Motion::ALL {
                    ui.selectable_value(&mut effect.preview.motion, m, m.label())
                        .on_hover_text(m.help());
                }
            });
            ui.checkbox(&mut fx.water, "Water on the stage")
                .on_hover_text("Particles can land on it, bounce and ask for ripples.");
            ui.checkbox(
                &mut fx.weather_wind,
                format!("Wind from Sky and Weather ({wind})"),
            )
            .on_hover_text("Emitters with a Wind setting above 0 are pushed by it.");
            if full {
                crate::app::labeled(
                    ui,
                    "Height above the water (m)",
                    egui::Slider::new(&mut effect.preview.height, 0.0..=5.0),
                );
                ui.checkbox(&mut effect.preview.paper, "Show it on paper")
                    .on_hover_text(
                        "A paper backdrop, for the painted ink look. Only changes the preview.",
                    );
            }
        });

        let picked = fx.selected.min(effect.emitters.len().saturating_sub(1));
        let summary = match effect.emitters.get(picked) {
            Some(e) if effect.emitters.len() > 1 => {
                format!("{}, {} picked", effect.emitters.len(), e.name)
            }
            Some(e) => format!("1: {}", e.name),
            None => "None".to_string(),
        };
        sections.show(ui, "emitters", Kind::Parts, "Emitters", summary, |ui| {
            ui.label(RichText::new("Each emitter makes one kind of particle.").weak());
            let mut select = None;
            for (i, e) in effect.emitters.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut e.on, "")
                        .on_hover_text("Off emitters make nothing but keep their settings.");
                    let row = egui::Button::selectable(fx.selected == i, &e.name)
                        .min_size(egui::vec2(ui.available_width(), 24.0));
                    if ui.add(row).clicked() {
                        select = Some(i);
                    }
                });
            }
            if let Some(i) = select {
                fx.selected = i;
            }
            let mut remove = false;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Add emitter")
                    .on_hover_text("A plain emitter, to shape yourself.")
                    .clicked()
                {
                    let name = effect.free_name("Emitter");
                    effect.emitters.push(Emitter {
                        name,
                        ..Default::default()
                    });
                    fx.selected = effect.emitters.len() - 1;
                }
                if ui.button("Copy emitter").clicked()
                    && let Some(e) = effect.emitters.get(fx.selected)
                {
                    let mut copy = e.clone();
                    copy.name = effect.free_name(&e.name);
                    copy.sub_emitters.clear();
                    effect.emitters.push(copy);
                    fx.selected = effect.emitters.len() - 1;
                }
                remove = ui
                    .add_enabled(
                        effect.emitters.len() > 1,
                        egui::Button::new("Remove emitter"),
                    )
                    .on_hover_text("You can undo this.")
                    .clicked();
            });
            if remove {
                effect.remove_emitter(fx.selected);
                fx.selected = fx.selected.min(effect.emitters.len() - 1);
            }
        });

        let names: Vec<String> = effect.emitters.iter().map(|e| e.name.clone()).collect();
        let selected = fx.selected.min(effect.emitters.len().saturating_sub(1));
        if let Some(e) = effect.emitters.get_mut(selected) {
            ui.add_space(6.0);
            ui_kit::heading(ui, Kind::Parts, &format!("Picked emitter: {}", e.name));
            emitter_sections(ui, &sections, e, selected, &names, &materials, full);
        }

        ui.add_space(6.0);
        let summary = match &self.fx.file {
            Some(path) => short(&path.display().to_string()),
            None => "Not saved yet".to_string(),
        };
        sections.show(ui, "files", Kind::Files, "Files", summary, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save effect...").clicked() {
                    self.save_effect_dialog();
                }
                if ui
                    .button("Open effect...")
                    .on_hover_text("Shows it first. You can undo it.")
                    .clicked()
                {
                    self.open_effect_dialog();
                }
                if ui
                    .button("Export for Unity")
                    .on_hover_text(
                        "Unity Particle Systems, with pictures and shapes, for the TerraForge package.",
                    )
                    .clicked()
                {
                    self.export_effect_for_unity();
                }
            });
            if let Some(path) = &self.fx.file {
                ui.label(RichText::new(format!("File: {}", path.display())).weak());
            }
        });
    }

    fn preset_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for preset in Preset::ALL {
                if ui
                    .button(preset.label())
                    .on_hover_text(preset.help())
                    .clicked()
                {
                    self.preview_preset(preset);
                }
            }
        });
    }

    fn play_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let label = if self.fx.playing { "Pause" } else { "Play" };
            if ui.button(label).on_hover_text("Key: Space").clicked() {
                self.toggle_effect_playing();
            }
            if ui.button("Start again").clicked() {
                self.fx.restart();
            }
        });
        if self.settings.reduce_motion {
            ui.label(
                RichText::new(
                    "Reduce motion is on, so the effect only moves while you press Play.",
                )
                .weak(),
            );
        }
        let longest = (self.fx.effect.duration + self.fx.effect.longest_life()).clamp(0.5, 20.0);
        // Rounded and kept in range here, so the slider has nothing to fix
        // and only reports a change when someone moves it.
        let mut t = (self.fx.sim.time.min(longest) * 10.0).round() / 10.0;
        if crate::app::labeled(
            ui,
            "Moment (seconds)",
            egui::Slider::new(&mut t, 0.0..=longest).max_decimals(1),
        )
        .on_hover_text("Drag to see the effect at any moment, as a still picture.")
        .changed()
        {
            self.fx.playing = false;
            self.show_effect_at(t);
        }
    }
}

/// From and to numbers on one row.
fn range_row(
    ui: &mut egui::Ui,
    label: &str,
    r: &mut Range,
    limits: std::ops::RangeInclusive<f32>,
    speed: f32,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(&mut r.min)
                .range(limits.clone())
                .speed(speed)
                .prefix("from "),
        );
        ui.add(
            egui::DragValue::new(&mut r.max)
                .range(limits)
                .speed(speed)
                .prefix("to "),
        );
    });
    if r.min > r.max {
        std::mem::swap(&mut r.min, &mut r.max);
    }
}

fn colour_button(ui: &mut egui::Ui, c: &mut Colour) -> egui::Response {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut rgba = [byte(c[0]), byte(c[1]), byte(c[2]), byte(c[3])];
    let r = ui.color_edit_button_srgba_unmultiplied(&mut rgba);
    if r.changed() {
        *c = rgba.map(|v| v as f32 / 255.0);
    }
    r
}

fn gradient_editor(ui: &mut egui::Ui, id: &str, g: &mut Gradient, full: bool) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Fade out").clicked() {
            *g = Gradient::fade_out();
        }
        if ui.button("Fade in and out").clicked() {
            *g = Gradient::fade_in_out();
        }
        if ui.button("No change").clicked() {
            *g = Gradient::solid([1.0; 4]);
        }
    });
    if !full {
        // A row of colour swatches, birth to death.
        ui.horizontal_wrapped(|ui| {
            for k in g.keys.iter_mut() {
                colour_button(ui, &mut k.1);
            }
        });
        return;
    }
    let mut remove = None;
    egui::Grid::new(id).num_columns(3).show(ui, |ui| {
        let n = g.keys.len();
        for (i, k) in g.keys.iter_mut().enumerate() {
            ui.add(
                egui::DragValue::new(&mut k.0)
                    .range(0.0..=1.0)
                    .speed(0.01)
                    .prefix("at "),
            );
            colour_button(ui, &mut k.1);
            if n > 1 && ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        g.keys.remove(i);
    }
    if g.keys.len() < Gradient::MAX_KEYS && ui.small_button("Add a colour").clicked() {
        let c = g.eval(0.5);
        g.keys.push((0.5, c));
    }
    g.tidy();
}

/// The picked emitter's settings, one section for each sort of setting.
fn emitter_sections(
    ui: &mut egui::Ui,
    sections: &Sections,
    e: &mut Emitter,
    me: usize,
    names: &[String],
    materials: &[String],
    full: bool,
) {
    let mut parts = Vec::new();
    if e.when != Start::Always {
        parts.push(e.when.label().to_string());
    }
    if e.when == Start::Always && e.spawn.rate > 0.0 {
        parts.push(format!("{:.0} a second", e.spawn.rate));
    }
    match e.spawn.bursts.len() {
        0 => {}
        1 => parts.push("1 burst".into()),
        n => parts.push(format!("{n} bursts")),
    }
    let summary = if parts.is_empty() {
        "Makes nothing yet".to_string()
    } else {
        parts.join(", ")
    };
    sections.show(
        ui,
        "when",
        Kind::Amount,
        "When and how many",
        summary,
        |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(ui.available_width()));
            });
            ui.label("Starts");
            egui::ComboBox::from_id_salt(("fx_start", me))
                .selected_text(e.when.label())
                .show_ui(ui, |ui| {
                    for s in Start::ALL {
                        ui.selectable_value(&mut e.when, s, s.label())
                            .on_hover_text(s.help());
                    }
                });
            if e.when == Start::Always {
                crate::app::labeled(
                    ui,
                    "Particles each second",
                    egui::Slider::new(&mut e.spawn.rate, 0.0..=500.0)
                        .logarithmic(true)
                        .max_decimals(1),
                );
                if full {
                    crate::app::labeled(
                        ui,
                        "Particles for each metre it moves",
                        egui::Slider::new(&mut e.spawn.per_metre, 0.0..=100.0),
                    )
                    .on_hover_text("Good for trails behind something moving.");
                }
            }
            bursts(ui, &mut e.spawn.bursts, full);
            range_row(ui, "Life (s)", &mut e.start.lifetime, 0.02..=30.0, 0.02);
        },
    );

    let summary = Shape::NAMES[e.shape.index()];
    sections.show(
        ui,
        "where",
        Kind::Shape,
        "Where they start",
        summary,
        |ui| {
            ui.label("Shape they come from");
            let mut kind = e.shape.index();
            egui::ComboBox::from_id_salt(("fx_shape", me))
                .selected_text(Shape::NAMES[kind])
                .show_ui(ui, |ui| {
                    for (i, name) in Shape::NAMES.iter().enumerate() {
                        ui.selectable_value(&mut kind, i, *name);
                    }
                });
            if kind != e.shape.index() {
                e.shape = e.shape.with_index(kind);
            }
            ui.label(RichText::new(e.shape.help()).weak());
            shape_size(ui, &mut e.shape, full);
        },
    );

    let summary = format!(
        "{:.1} to {:.1} m/s, gravity {:.1}",
        e.start.speed.min, e.start.speed.max, e.forces.gravity
    );
    sections.show(ui, "move", Kind::Motion, "How they move", summary, |ui| {
        range_row(ui, "Speed (m/s)", &mut e.start.speed, 0.0..=60.0, 0.05);
        range_row(ui, "Size (m)", &mut e.start.size, 0.001..=20.0, 0.01);
        if full {
            range_row(
                ui,
                "Start turn (degrees)",
                &mut e.start.rotation,
                -360.0..=360.0,
                1.0,
            );
            range_row(
                ui,
                "Spin (degrees/s)",
                &mut e.start.spin,
                -2000.0..=2000.0,
                2.0,
            );
        }
        crate::app::labeled(
            ui,
            "Gravity",
            egui::Slider::new(&mut e.forces.gravity, -2.0..=3.0),
        )
        .on_hover_text("1 is normal falling. Below 0 floats up, like smoke.");
        if full {
            ui.separator();
            forces(ui, e);
        }
    });

    let summary = format!(
        "{}{}",
        match &e.look.kind {
            Look::Sprite(sheet) => match &sheet.picture {
                Picture::Builtin(s) => s.label().to_string(),
                Picture::File(p) => short(p),
            },
            Look::Mesh(m) => m.label().to_string(),
        },
        if e.look.blend == Blend::Glow {
            ", glows"
        } else {
            ""
        }
    );
    sections.show(ui, "look", Kind::Look, "How they look", summary, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Colour, picked between");
            colour_button(ui, &mut e.start.colour[0]);
            colour_button(ui, &mut e.start.colour[1]);
        });
        ui.label("Colour over life");
        gradient_editor(
            ui,
            &format!("fx_colour_{me}"),
            &mut e.over_life.colour,
            full,
        );
        ui.label("Size over life");
        let current = CurveShape::matching(&e.over_life.size);
        ui.horizontal_wrapped(|ui| {
            for s in CurveShape::ALL {
                if ui.selectable_label(current == Some(s), s.label()).clicked() {
                    e.over_life.size = s.curve();
                }
            }
        });
        if current.is_none() {
            ui.label(RichText::new("Its own shape (from a preset or file).").weak());
        }
        look(ui, e, me, materials, full);
    });

    let summary = if e.trail.is_some() { "On" } else { "Off" };
    sections.show(ui, "trail", Kind::Look, "Trail", summary, |ui| {
        trail(ui, e, &format!("fx_trail_colour_{me}"))
    });

    let summary = match (e.water.notice, e.water.vanish) {
        (false, _) => "Pass through water",
        (true, true) => "Vanish on water",
        (true, false) => "Bounce on water",
    };
    sections.show(ui, "water", Kind::World, "Water", summary, |ui| {
        water(ui, e)
    });

    let summary = match e.sub_emitters.len() {
        0 => "None".to_string(),
        1 => "Starts 1 other emitter".to_string(),
        n => format!("Starts {n} other emitters"),
    };
    sections.show(
        ui,
        "links",
        Kind::Links,
        "Start other emitters",
        summary,
        |ui| sub_emitters(ui, e, me, names),
    );

    let summary = format!(
        "{}, up to {}",
        if e.space == Space::World {
            "Stays where made"
        } else {
            "Moves with the effect"
        },
        e.max_particles
    );
    sections.show(ui, "more", Kind::More, "More", summary, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut e.space, Space::World, "Stay where made")
                .on_hover_text("Smoke stays behind a moving torch.");
            ui.selectable_value(&mut e.space, Space::Follow, "Move with the effect")
                .on_hover_text("An aura moves with its character.");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Most particles at once");
            ui.add(
                egui::DragValue::new(&mut e.max_particles)
                    .range(1..=tf_fx::MAX_PARTICLES_PER_EMITTER),
            );
        });
    });
}

fn bursts(ui: &mut egui::Ui, list: &mut Vec<Burst>, full: bool) {
    let mut remove = None;
    for (i, b) in list.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Burst of");
            ui.add(egui::DragValue::new(&mut b.count.min).range(0..=2000));
            ui.label("to");
            ui.add(egui::DragValue::new(&mut b.count.max).range(0..=2000));
            if full {
                ui.add(
                    egui::DragValue::new(&mut b.time)
                        .range(0.0..=30.0)
                        .speed(0.02)
                        .prefix("at ")
                        .suffix(" s"),
                );
            }
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
        if b.count.min > b.count.max {
            std::mem::swap(&mut b.count.min, &mut b.count.max);
        }
        if full {
            ui.horizontal_wrapped(|ui| {
                ui.label("Fires");
                ui.add(egui::DragValue::new(&mut b.repeat).range(0..=100))
                    .on_hover_text("0 keeps firing for as long as the effect plays.");
                ui.label("times, every");
                ui.add(
                    egui::DragValue::new(&mut b.every)
                        .range(0.01..=10.0)
                        .speed(0.01)
                        .suffix(" s"),
                );
            });
        }
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if ui
        .small_button("Add a burst")
        .on_hover_text("Many particles at once.")
        .clicked()
    {
        list.push(Burst {
            time: 0.0,
            count: CountRange::new(10, 20),
            repeat: 1,
            every: 0.5,
        });
    }
}

fn shape_size(ui: &mut egui::Ui, shape: &mut Shape, full: bool) {
    match shape {
        Shape::Point => {}
        Shape::Sphere { radius, surface } => {
            crate::app::labeled(ui, "Radius (m)", egui::Slider::new(radius, 0.0..=10.0));
            if full {
                ui.checkbox(surface, "Only from its skin");
            }
        }
        Shape::Hemisphere { radius } => {
            crate::app::labeled(ui, "Radius (m)", egui::Slider::new(radius, 0.0..=10.0));
        }
        Shape::Cone { angle, radius } => {
            crate::app::labeled(
                ui,
                "Spread (degrees from straight up)",
                egui::Slider::new(angle, 0.0..=90.0),
            );
            crate::app::labeled(
                ui,
                "Radius at the bottom (m)",
                egui::Slider::new(radius, 0.0..=10.0),
            );
        }
        Shape::Box { size } => {
            ui.horizontal_wrapped(|ui| {
                ui.label("Size (m)");
                for v in [&mut size.x, &mut size.y, &mut size.z] {
                    ui.add(egui::DragValue::new(v).range(0.0..=50.0).speed(0.02));
                }
            });
        }
        Shape::Ring { radius, edge } => {
            crate::app::labeled(ui, "Radius (m)", egui::Slider::new(radius, 0.0..=10.0));
            if full {
                ui.checkbox(edge, "Only from its edge");
            }
        }
        Shape::Line { length } => {
            crate::app::labeled(ui, "Length (m)", egui::Slider::new(length, 0.0..=20.0));
        }
    }
}

fn forces(ui: &mut egui::Ui, e: &mut Emitter) {
    let f = &mut e.forces;
    crate::app::labeled(ui, "Wind", egui::Slider::new(&mut f.wind, 0.0..=2.0))
        .on_hover_text("How much the Sky and Weather wind pushes these particles. In Unity, a Wind Zone does this.");
    crate::app::labeled(ui, "Air drag", egui::Slider::new(&mut f.drag, 0.0..=10.0))
        .on_hover_text("Slows particles down, like light things in air.");
    crate::app::labeled(
        ui,
        "Swirl (degrees/s)",
        egui::Slider::new(&mut f.swirl, -720.0..=720.0),
    )
    .on_hover_text("Turns particles around the effect's centre, like a portal.");
    crate::app::labeled(ui, "Wander", egui::Slider::new(&mut f.wander, 0.0..=20.0))
        .on_hover_text("Smooth random pushes, like smoke drifting.");
    if f.wander > 0.0 {
        crate::app::labeled(
            ui,
            "Wander size (m)",
            egui::Slider::new(&mut f.wander_size, 0.05..=10.0),
        );
    }
    let mut pulls = f.attract.is_some();
    if ui.checkbox(&mut pulls, "Pull toward a point").changed() {
        f.attract = pulls.then(|| Attract {
            point: Default::default(),
            strength: 5.0,
            reach: 0.0,
            vanish_at_point: false,
        });
    }
    if let Some(a) = &mut f.attract {
        ui.horizontal_wrapped(|ui| {
            ui.label("Point (m from the centre)");
            ui.add(
                egui::DragValue::new(&mut a.point.x)
                    .speed(0.02)
                    .prefix("x "),
            );
            ui.add(
                egui::DragValue::new(&mut a.point.y)
                    .speed(0.02)
                    .prefix("y "),
            );
            ui.add(
                egui::DragValue::new(&mut a.point.z)
                    .speed(0.02)
                    .prefix("z "),
            );
        });
        crate::app::labeled(
            ui,
            "Pull strength",
            egui::Slider::new(&mut a.strength, -50.0..=50.0),
        )
        .on_hover_text("Below 0 pushes away.");
        crate::app::labeled(
            ui,
            "Reach (m, 0 = everywhere)",
            egui::Slider::new(&mut a.reach, 0.0..=20.0),
        );
        ui.checkbox(&mut a.vanish_at_point, "Vanish when they reach the point");
    }
}

fn look(ui: &mut egui::Ui, e: &mut Emitter, me: usize, materials: &[String], full: bool) {
    ui.label("Looks like");
    let current = match &e.look.kind {
        Look::Sprite(sheet) => match &sheet.picture {
            Picture::Builtin(s) => s.label().to_string(),
            Picture::File(p) => format!("Picture: {}", short(p)),
        },
        Look::Mesh(m) => format!("Shape: {}", m.label()),
    };
    egui::ComboBox::from_id_salt(("fx_look", me))
        .selected_text(current)
        .show_ui(ui, |ui| {
            for s in Sprite::ALL {
                if ui.selectable_label(false, s.label()).clicked() {
                    e.look.kind = Look::Sprite(SpriteSheet::single(s));
                }
            }
            ui.separator();
            for m in ParticleMesh::ALL {
                if ui
                    .selectable_label(false, format!("Shape: {}", m.label()))
                    .clicked()
                {
                    e.look.kind = Look::Mesh(m);
                }
            }
            ui.separator();
            if ui
                .selectable_label(false, "A picture file (.png)...")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Picture", &["png"])
                    .pick_file()
            {
                e.look.kind = Look::Sprite(SpriteSheet {
                    picture: Picture::File(path.display().to_string()),
                    ..SpriteSheet::single(Sprite::SoftDot)
                });
            }
        });
    let mut glow = e.look.blend == Blend::Glow;
    if ui
        .checkbox(&mut glow, "Glow")
        .on_hover_text(
            "Adds light, for fire, sparks and magic. Off covers what is behind, for smoke and ink.",
        )
        .changed()
    {
        e.look.blend = if glow { Blend::Glow } else { Blend::Normal };
    }
    if let Look::Sprite(_) = e.look.kind {
        ui.horizontal_wrapped(|ui| {
            for f in Facing::ALL {
                ui.selectable_value(&mut e.look.facing, f, f.label());
            }
        });
        if e.look.facing == Facing::AlongMotion && full {
            crate::app::labeled(
                ui,
                "Stretch with speed",
                egui::Slider::new(&mut e.look.stretch, 0.0..=0.5),
            );
        }
    }
    if !full {
        return;
    }
    if let Look::Sprite(sheet) = &mut e.look.kind {
        ui.horizontal_wrapped(|ui| {
            ui.label("Flip book grid");
            ui.add(
                egui::DragValue::new(&mut sheet.columns)
                    .range(1..=16)
                    .suffix(" across"),
            );
            ui.add(
                egui::DragValue::new(&mut sheet.rows)
                    .range(1..=16)
                    .suffix(" down"),
            );
        });
        if sheet.frames() > 1 {
            crate::app::labeled(
                ui,
                "Times it plays through in a life",
                egui::Slider::new(&mut sheet.cycles, 0.0..=10.0),
            );
            ui.checkbox(
                &mut sheet.random_start,
                "Each particle starts on a random picture",
            );
        }
    }
    let shown = if e.look.material.is_empty() {
        "Plain".to_string()
    } else {
        e.look.material.clone()
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Material");
        egui::ComboBox::from_id_salt(("fx_material", me))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut e.look.material, String::new(), "Plain");
                for name in materials {
                    ui.selectable_value(&mut e.look.material, name.clone(), name);
                }
                // A name from a file whose material is not in this library.
                if !e.look.material.is_empty() && !materials.contains(&e.look.material) {
                    let missing = format!("{} (not in Materials)", e.look.material);
                    ui.label(RichText::new(missing).weak());
                }
            });
    })
    .response
    .on_hover_text("A material from Materials mode, by name. Unity uses it; the preview here shows the plain look.");
}

fn trail(ui: &mut egui::Ui, e: &mut Emitter, id: &str) {
    let mut on = e.trail.is_some();
    if ui
        .checkbox(&mut on, "Leave a ribbon behind each particle")
        .changed()
    {
        e.trail = on.then(Trail::default);
    }
    if let Some(t) = &mut e.trail {
        crate::app::labeled(
            ui,
            "Ribbon lasts (s)",
            egui::Slider::new(&mut t.lasts, 0.02..=5.0),
        );
        crate::app::labeled(
            ui,
            "Width (share of particle size)",
            egui::Slider::new(&mut t.width, 0.05..=4.0),
        );
        ui.label("Ribbon colour, head to tail");
        gradient_editor(ui, id, &mut t.colour, true);
    }
}

fn water(ui: &mut egui::Ui, e: &mut Emitter) {
    let w = &mut e.water;
    ui.checkbox(&mut w.notice, "Particles land on the water");
    if !w.notice {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut w.vanish, true, "Vanish");
        ui.selectable_value(&mut w.vanish, false, "Bounce");
    });
    if !w.vanish {
        crate::app::labeled(ui, "Bounce", egui::Slider::new(&mut w.bounce, 0.0..=1.0));
    }
    let mut ripples = w.ripple.is_some();
    if ui
        .checkbox(&mut ripples, "Make ripples where they land")
        .on_hover_text("Asks the water for a ripple. The stage shows a ring; real water answers in the scene and in Unity.")
        .changed()
    {
        w.ripple = ripples.then_some(RippleAsk {
            strength: 0.4,
            radius: 0.4,
        });
    }
    if let Some(r) = &mut w.ripple {
        crate::app::labeled(
            ui,
            "Ripple strength",
            egui::Slider::new(&mut r.strength, 0.0..=1.0),
        );
        crate::app::labeled(
            ui,
            "Ripple size (m)",
            egui::Slider::new(&mut r.radius, 0.05..=5.0),
        );
    }
}

fn sub_emitters(ui: &mut egui::Ui, e: &mut Emitter, me: usize, names: &[String]) {
    ui.label(
        RichText::new(
            "Another emitter set to \"Only from another emitter\" starts at these particles.",
        )
        .weak(),
    );
    let mut remove = None;
    for (i, s) in e.sub_emitters.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt(("fx_sub_when", me, i))
                .selected_text(s.when.label())
                .show_ui(ui, |ui| {
                    for w in SubWhen::ALL {
                        ui.selectable_value(&mut s.when, w, w.label());
                    }
                });
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("start");
            egui::ComboBox::from_id_salt(("fx_sub_which", me, i))
                .selected_text(names.get(s.emitter).map_or("(missing)", |n| n.as_str()))
                .show_ui(ui, |ui| {
                    for (k, n) in names.iter().enumerate() {
                        if k != me {
                            ui.selectable_value(&mut s.emitter, k, n);
                        }
                    }
                });
        });
        crate::app::labeled(ui, "Chance", egui::Slider::new(&mut s.chance, 0.0..=1.0));
        crate::app::labeled(
            ui,
            "Keep the particle's speed",
            egui::Slider::new(&mut s.keep_speed, 0.0..=1.0),
        );
    }
    if let Some(i) = remove {
        e.sub_emitters.remove(i);
    }
    let other = (0..names.len()).find(|&k| k != me);
    if let Some(k) = other
        && ui.small_button("Start another emitter").clicked()
    {
        e.sub_emitters.push(SubEmitter {
            when: SubWhen::Death,
            emitter: k,
            chance: 1.0,
            keep_speed: 0.0,
        });
    }
    if other.is_none() {
        ui.label(RichText::new("Add a second emitter first.").weak());
    }
}

fn short(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}
