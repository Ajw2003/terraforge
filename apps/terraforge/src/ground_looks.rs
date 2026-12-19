//! Painting the ground with textures: a ground paint layer can be drawn
//! with a texture from the Textures page, or with a picture file, as well
//! as with its flat colour or a material from Materials mode.
//!
//! Both end as a material in the Materials library (one that reads the
//! texture's baked pictures, or the picture file), so the 3D view, the
//! Unity export and undo work the same way they do for any material on a
//! ground layer (docs/TERRAIN.md, "Layers that use a node material").
//! Layers are found by their fixed id, so a layer moved or renamed while a
//! texture bakes still gets it.

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::material_uses::{ground_key, material_key};
use crate::materials::MaterialEntry;
use std::path::Path;
use tf_material::{ImageUse, Material, Op};
use tf_texture::export::{Channel, WrittenMap};

/// The material a ground layer gets.
enum Pick {
    /// One already in the library, by its key.
    Existing(String),
    /// A new one to add to the library.
    New(Material),
}

impl EditorApp {
    /// Start baking texture `index` for the chosen ground layer. The layer
    /// changes look when the bake ends.
    pub(crate) fn paint_layer_with_texture(&mut self, index: usize, layer: u32) {
        let Some(texture) = self.textures.library.get(index).map(|t| t.doc.name.clone()) else {
            return;
        };
        let Some(i) = self.paint.index_of(layer) else {
            return;
        };
        let name = self.paint.layers()[i].name.clone();
        self.message = if self.textures.bake_for_ground(index, layer) {
            format!("Baking {texture} for {name}. The layer changes look when it is done.")
        } else {
            "Another texture is still baking. Try again when it is done.".into()
        };
    }

    /// A texture bake for a ground layer ended: use the material that
    /// already reads its pictures, or make one, and draw the layer with it.
    pub(crate) fn ground_layer_from_texture(
        &mut self,
        texture: &str,
        folder: &Path,
        files: &[WrittenMap],
        layer: u32,
    ) {
        self.materials.images.reload();
        let pick = match crate::textures::material_reading(&self.materials.library, folder) {
            Some(i) => Pick::Existing(material_key(&self.materials.library[i])),
            None => {
                let name = self.materials.unused_name(texture);
                Pick::New(crate::textures::material_from_files(&name, files))
            }
        };
        self.give_layer_material(layer, pick, texture);
    }

    /// Draw ground layer `layer` (by id) with a picture file, repeating
    /// every 2 metres like any ground material.
    pub(crate) fn ground_layer_from_picture(&mut self, layer: u32, file: &Path) {
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Picture".into());
        let name = self.materials.unused_name(&stem);
        let material = picture_material(&name, file);
        self.give_layer_material(layer, Pick::New(material), &stem);
    }

    /// One History step: the new material (if any) and the layer's look.
    fn give_layer_material(&mut self, layer: u32, pick: Pick, from: &str) {
        let Some(i) = self.paint.index_of(layer) else {
            self.message = format!("The layer {from} was meant for is gone, so nothing changed.");
            return;
        };
        let layer_name = self.paint.layers()[i].name.clone();
        // Earlier material edits keep their own History line.
        self.flush_material_edits();
        let mut snapshot = Snapshot {
            material_uses: Some(self.materials.uses.map.clone()),
            ..Default::default()
        };
        let key = match pick {
            Pick::Existing(key) => key,
            Pick::New(material) => {
                let file = self.materials.unused_file(&material.name);
                let entry = MaterialEntry { file, material };
                let key = material_key(&entry);
                let (before, problems) = self.materials.add_recorded(entry);
                for p in problems {
                    self.notices.push(p);
                }
                snapshot.materials = Some(before);
                key
            }
        };
        if let Err(e) = self
            .materials
            .uses
            .set_use(ground_key(&layer_name), Some(key))
        {
            self.notices.push(e);
        }
        let label = format!("Painted {layer_name} with {from}");
        self.history.push(&label, snapshot);
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }
}

/// A material whose base colour is one picture file.
fn picture_material(name: &str, file: &Path) -> Material {
    crate::textures::material_with_maps(
        name,
        &[(
            Channel::BaseColor,
            Op::Image {
                path: file.to_string_lossy().into_owned(),
                usage: ImageUse::Colour,
                strength: 1.0,
                unity_name: Channel::BaseColor.suffix().into(),
            },
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_material_reads_the_file_as_base_colour() {
        let m = picture_material("Moss", Path::new("/pictures/moss.png"));
        assert_eq!(m.name, "Moss");
        let image = m
            .graph
            .nodes()
            .iter()
            .find_map(|n| match &n.kind.op {
                Op::Image { path, usage, .. } => Some((path.clone(), *usage)),
                _ => None,
            })
            .expect("an Image node");
        assert_eq!(image.0, "/pictures/moss.png");
        assert_eq!(image.1, ImageUse::Colour);
    }
}
