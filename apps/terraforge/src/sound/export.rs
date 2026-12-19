//! Sound in exports: the Godot scene's sound players, Unity's sound.json
//! with its sounds folder, and the files a Timeline export needs.

use serde_json::{Value, json};
use tf_sound::ambience::{self, Layer};
use tf_sound::{Channels, wav_bytes};
use tf_weather::WeatherState;

use crate::app::EditorApp;

/// File name and bytes for an export. FLAC becomes WAV, since Unity and
/// Godot don't read FLAC.
fn export_file(name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let is_flac = name.to_ascii_lowercase().ends_with(".flac");
    if !is_flac {
        return (name.to_string(), bytes.to_vec());
    }
    match tf_sound::decode(bytes, Some("flac")) {
        Ok(d) => {
            let stem = &name[..name.len() - 5];
            (
                format!("{stem}.wav"),
                wav_bytes(&d.frames, Channels::Stereo),
            )
        }
        Err(_) => (name.to_string(), bytes.to_vec()),
    }
}

impl EditorApp {
    /// A scene sound as an export file: its name in the export and bytes.
    pub fn sound_export_file(&self, name: &str) -> Option<(String, Vec<u8>)> {
        self.sound.store.bytes(name).map(|b| export_file(name, b))
    }

    /// A weather layer's loop as an export file.
    fn layer_export_file(&mut self, layer: Layer) -> (String, Vec<u8>) {
        if let Some(name) = self.sound.doc.ambience.layer(layer).own_sound.clone()
            && let Some(f) = self.sound_export_file(&name)
        {
            return f;
        }
        let data = self.sound.made_loop(layer);
        (
            layer.file_name().to_string(),
            wav_bytes(&data.frames, Channels::Stereo),
        )
    }

    /// Placed sounds and weather layers (at the weather now, heard from the
    /// camera) for the Godot export.
    pub fn engine_sounds(
        &mut self,
    ) -> (Vec<tf_engines::SceneSound>, Vec<tf_engines::AmbienceLayer>) {
        let mut sounds = Vec::new();
        for s in self.sound.doc.sources.clone() {
            let Some((file, bytes)) = self.sound_export_file(&s.sound) else {
                continue;
            };
            sounds.push(tf_engines::SceneSound {
                id: s.id,
                name: s.name.clone(),
                file,
                bytes,
                position: s.position,
                volume: s.volume,
                near: s.falloff.near,
                far: s.falloff.far,
                looping: s.looping,
            });
        }
        let mut layers = Vec::new();
        if self.sound.doc.ambience.on {
            let weather = WeatherState::compute(&self.weather, 0.0);
            let levels = ambience::levels(&weather, self.water_nearness(self.camera.position));
            let gains = self.sound.doc.ambience.gains(&levels);
            for layer in Layer::ALL {
                let volume = gains.get(layer);
                if volume <= 0.001 {
                    continue;
                }
                let (file, bytes) = self.layer_export_file(layer);
                layers.push(tf_engines::AmbienceLayer {
                    name: layer.label().replace(' ', "_"),
                    file,
                    bytes,
                    volume,
                });
            }
        }
        (sounds, layers)
    }

    /// Where water can be heard from, for Unity's weather sound.
    fn water_spots(&self) -> Vec<Value> {
        let mut spots = Vec::new();
        let step = self.terrain.spacing();
        for body in &self.water.doc.bodies {
            if let tf_water::WaterShape::River(r) = &body.shape {
                for p in &r.points {
                    spots.push(json!({
                        "kind": "river",
                        "position": [p.position.x, p.surface, p.position.y],
                    }));
                }
            }
        }
        for (_, level, shape) in self.water.lake_shapes() {
            let (x0, z0, x1, z1) = shape.bounds;
            // Corners and the middle, so a big lake is heard from its edge.
            let xs = [x0, (x0 + x1) / 2, x1];
            let zs = [z0, (z0 + z1) / 2, z1];
            for &x in &xs {
                for &z in &zs {
                    spots.push(json!({
                        "kind": "lake",
                        "position": [x as f32 * step, *level, z as f32 * step],
                    }));
                }
            }
        }
        spots
    }

    /// `sound.json` and the files it names, for the TerraForge package in
    /// Unity. Returns the text and the files (name in `sounds/`, bytes).
    pub fn unity_sound(&mut self) -> (String, Vec<(String, Vec<u8>)>) {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sounds = Vec::new();
        for s in self.sound.doc.sources.clone() {
            let Some((file, bytes)) = self.sound_export_file(&s.sound) else {
                continue;
            };
            let curve: Vec<[f32; 2]> = s
                .falloff
                .curve(16)
                .into_iter()
                .map(|(d, g)| [d, g])
                .collect();
            sounds.push(json!({
                "id": s.id,
                "name": s.name,
                "file": format!("sounds/{file}"),
                "position": [s.position.x, s.position.y, s.position.z],
                "volume": s.volume,
                "near": s.falloff.near,
                "far": s.falloff.far,
                "loop": s.looping,
                "curve": curve,
            }));
            if !files.iter().any(|(n, _)| *n == file) {
                files.push((file, bytes));
            }
        }
        let mut layers = Vec::new();
        for layer in Layer::ALL {
            let (file, bytes) = self.layer_export_file(layer);
            let key = match layer {
                Layer::Rain => "rain",
                Layer::Wind => "wind",
                Layer::Water => "water",
                Layer::Birds => "birds",
                Layer::Insects => "insects",
            };
            layers.push(json!({
                "layer": key,
                "file": format!("sounds/{file}"),
                "volume": self.sound.doc.ambience.layer(layer).volume,
            }));
            if !files.iter().any(|(n, _)| *n == file) {
                files.push((file, bytes));
            }
        }
        let value = json!({
            "format": "terraforge-sound",
            "version": 1,
            "sounds": sounds,
            "ambience": {
                "on": self.sound.doc.ambience.on,
                "layers": layers,
                "water_spots": self.water_spots(),
            },
        });
        let text = serde_json::to_string_pretty(&value).unwrap_or_default();
        (text, files)
    }

    /// File > Export sound for Unity: exports/sound/sound.json and sounds/.
    pub fn export_sound_for_unity(&mut self) {
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("exports")
            .join("sound");
        let (text, files) = self.unity_sound();
        let count = self.sound.doc.sources.len();
        let result = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(dir.join("sounds"))?;
            for (name, bytes) in &files {
                std::fs::write(dir.join("sounds").join(name), bytes)?;
            }
            std::fs::write(dir.join("sound.json"), text)
        })();
        self.message = match result {
            Ok(()) => format!(
                "Saved {count} placed {} and the weather sound to {}. In Unity, the Sound page of the TerraForge window brings them in.",
                if count == 1 { "sound" } else { "sounds" },
                dir.display()
            ),
            Err(e) => {
                let t = format!("Could not save {}: {e}", dir.display());
                self.notices.push(t.clone());
                t
            }
        };
    }
}
