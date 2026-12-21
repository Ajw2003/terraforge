//! Layers in the Inspector: the game's 32 layers by name, and which pass
//! through each other, as Unity's Tags and Layers and its layer collision
//! matrix. Things pick their layer in their Physics section.

use eframe::egui::{self, RichText};
use tf_physics::{LAYERS, Layers};

use crate::app::EditorApp;
use crate::help::Note;

impl EditorApp {
    /// One layer, as the Inspector shows it: its name and what it touches.
    pub(super) fn logic_layer(&mut self, ui: &mut egui::Ui, layer: u8) {
        let mut layers = self.logic.layers.clone();
        let mut label = None;
        ui.label(
            RichText::new("Things pick their layer in their Physics section; Ray and Things near can look at some layers only.")
                .weak(),
        );
        ui.horizontal(|ui| {
            ui.label("Name");
            if Layers::built_in(layer) {
                ui.label(RichText::new(layers.name(layer)).monospace())
                    .note("Name\nOne of Unity's built-in layers, which keep their names.");
            } else {
                let mut name = layers.name(layer).to_owned();
                let (r, done) = crate::ui_kit::commit_text(ui, ("logic_layer_name", layer), &mut name, 120.0);
                r.note("Name\nWhat boxes and C# call this layer: LayerMask.NameToLayer(\"Enemy\"). Enter keeps it, Esc puts back the old one.");
                if done && !name.trim().is_empty() {
                    layers.names[layer as usize] = name.trim().to_owned();
                    label = Some("Renamed a layer".to_owned());
                }
                if ui
                    .small_button("Delete")
                    .note("Delete\nTakes the name off this layer. Things on it stay on it. You can undo this.")
                    .clicked()
                {
                    layers.names[layer as usize].clear();
                    label = Some(format!("Deleted the layer {}", self.logic.layers.name(layer)));
                }
            }
        });
        ui.label(RichText::new(format!("Layer {layer}")).weak());
        ui.add_space(4.0);
        ui.label("Bumps into");
        for other in named(&layers) {
            let mut touch = layers.touch(layer, other);
            let text = format!("{other}: {}", layers.name(other));
            if ui
                .checkbox(&mut touch, text)
                .note("Bumps into\nOff: things on the two layers pass through each other, as unticking a box in Unity's layer collision matrix.")
                .changed()
            {
                layers.set_ignore(layer, other, !touch);
                label = Some("Changed which layers bump into each other".to_owned());
            }
        }
        let name = layers.name(layer).to_owned();
        ui.label(
            RichText::new(format!(
                "LayerMask.NameToLayer(\"{name}\") is {layer}\nLayerMask.GetMask(\"{name}\")"
            ))
            .monospace()
            .weak(),
        )
        .note("In C#\nHow a script finds this layer.");
        if let Some(label) = label {
            self.logic.layers = layers;
            self.logic.label(label);
        }
    }

    /// Name the first unused layer, Unity's user layers 3 and 6 to 31.
    /// Returns it, or None when all 32 have names.
    pub(super) fn add_layer(&mut self) -> Option<u8> {
        let layer = (0..LAYERS).find(|&l| self.logic.layers.name(l).is_empty())?;
        let mut n = layer;
        let mut name = format!("Layer {n}");
        while self.logic.layers.layer(&name).is_some() {
            n += 1;
            name = format!("Layer {n}");
        }
        self.logic.label(format!("Added the layer {name}"));
        self.logic.layers.names[layer as usize] = name;
        Some(layer)
    }
}

/// The layers that have names, in order.
pub(super) fn named(layers: &Layers) -> Vec<u8> {
    (0..LAYERS)
        .filter(|&l| !layers.name(l).is_empty())
        .collect()
}
