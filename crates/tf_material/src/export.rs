//! "Export for Unity": one folder per material with the URP shader, the
//! pictures it reads, and a small JSON file that says how to set them up.
//! The JSON lists the same settings so a Unity-side tool can build the
//! material by itself; README.txt has the steps by hand.

use crate::codegen::{self, UnitySetting};
use crate::image::linear_to_srgb;
use crate::material::{Material, SurfaceMode, file_stem};
use crate::nodes::ImageUse;
use crate::urp;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The `<name>.tfmaterial.json` file. Field names are fixed so a Unity
/// tool can read them with JsonUtility.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Manifest {
    pub format: u32,
    pub name: String,
    pub shader: String,
    pub shader_file: String,
    /// "Solid", "SeeThrough" or "CutOut".
    pub surface: String,
    pub two_sided: bool,
    pub cutout_level: f32,
    /// Shader toggle that turns on box-projected texture coordinates. Set it
    /// to 1 (and enable the keyword `_TF_BOX_UV`) on objects exported from
    /// TerraForge, which have no texture coordinates of their own.
    pub box_uv_toggle: String,
    pub textures: Vec<ManifestTexture>,
    pub numbers: Vec<ManifestNumber>,
    pub colours: Vec<ManifestColour>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ManifestTexture {
    /// Shader property, such as "_Bark".
    pub property: String,
    pub label: String,
    /// File in the Textures folder, or "" if the Image node has no picture.
    pub file: String,
    /// Import with sRGB (Color Texture) ticked.
    pub srgb: bool,
    /// Import as Texture Type "Normal map".
    pub normal_map: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ManifestNumber {
    pub property: String,
    pub label: String,
    pub value: f32,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ManifestColour {
    pub property: String,
    pub label: String,
    /// Linear RGB, what the shader receives.
    pub linear: [f32; 3],
    /// The same colour as sRGB, what Unity's colour picker shows.
    pub srgb: [f32; 3],
}

#[derive(Debug)]
pub struct ExportReport {
    pub folder: PathBuf,
    pub files: Vec<PathBuf>,
    /// Pictures that could not be copied, with the reason.
    pub problems: Vec<String>,
}

/// Build the manifest. `files` maps each image property to its file name.
pub fn manifest(material: &Material, files: &HashMap<String, String>) -> Result<Manifest, String> {
    let (images, settings) = codegen::slots(material).map_err(|e| e.message())?;
    let stem = file_stem(&material.name);
    Ok(Manifest {
        format: 1,
        name: material.name.clone(),
        shader: urp::shader_name(material),
        shader_file: format!("{stem}.shader"),
        surface: match material.surface {
            SurfaceMode::Solid => "Solid",
            SurfaceMode::SeeThrough => "SeeThrough",
            SurfaceMode::CutOut => "CutOut",
        }
        .into(),
        two_sided: material.two_sided,
        cutout_level: material.cutout_level,
        box_uv_toggle: "_TFBoxUV".into(),
        textures: images
            .iter()
            .map(|s| ManifestTexture {
                property: s.property.clone(),
                label: s.label.clone(),
                file: files.get(&s.property).cloned().unwrap_or_default(),
                srgb: s.usage == ImageUse::Colour,
                normal_map: s.usage == ImageUse::NormalMap,
            })
            .collect(),
        numbers: settings
            .iter()
            .filter_map(|s| match s {
                UnitySetting::Number {
                    property,
                    label,
                    value,
                } => Some(ManifestNumber {
                    property: property.clone(),
                    label: label.clone(),
                    value: *value,
                }),
                _ => None,
            })
            .collect(),
        colours: settings
            .iter()
            .filter_map(|s| match s {
                UnitySetting::Colour {
                    property,
                    label,
                    rgb,
                } => Some(ManifestColour {
                    property: property.clone(),
                    label: label.clone(),
                    linear: *rgb,
                    srgb: rgb.map(linear_to_srgb),
                }),
                _ => None,
            })
            .collect(),
    })
}

/// Write `<root>/<name>/` with the shader, pictures, JSON and README.
pub fn export_unity(material: &Material, root: &Path) -> Result<ExportReport, String> {
    let shader = urp::urp_shader(material).map_err(|e| e.message())?;
    let stem = file_stem(&material.name);
    let folder = root.join(&stem);
    let textures_dir = folder.join("Textures");
    std::fs::create_dir_all(&textures_dir)
        .map_err(|e| format!("Could not make {}: {e}", textures_dir.display()))?;
    let write = |path: PathBuf, bytes: &[u8]| -> Result<PathBuf, String> {
        std::fs::write(&path, bytes)
            .map_err(|e| format!("Could not save {}: {e}", path.display()))?;
        Ok(path)
    };

    let mut files = Vec::new();
    let mut problems = Vec::new();
    let (images, _) = codegen::slots(material).map_err(|e| e.message())?;
    let mut copied: HashMap<String, String> = HashMap::new(); // source path -> file name
    let mut by_property: HashMap<String, String> = HashMap::new();
    for slot in &images {
        if slot.path.is_empty() {
            problems.push(format!(
                "The image \"{}\" has no picture chosen.",
                slot.label
            ));
            continue;
        }
        if let Some(name) = copied.get(&slot.path) {
            by_property.insert(slot.property.clone(), name.clone());
            continue;
        }
        let src = Path::new(&slot.path);
        let base = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image.png")
            .to_string();
        let mut name = base.clone();
        let mut n = 2;
        while copied.values().any(|v| *v == name) {
            name = format!("{n}_{base}");
            n += 1;
        }
        let dest = textures_dir.join(&name);
        match std::fs::copy(src, &dest) {
            Ok(_) => {
                files.push(dest);
                copied.insert(slot.path.clone(), name.clone());
                by_property.insert(slot.property.clone(), name);
            }
            Err(e) => problems.push(format!("Could not copy {}: {e}", src.display())),
        }
    }

    let manifest = manifest(material, &by_property)?;
    files.push(write(
        folder.join(format!("{stem}.shader")),
        shader.as_bytes(),
    )?);
    let json = serde_json::to_string_pretty(&manifest).expect("manifest serialises");
    files.push(write(
        folder.join(format!("{stem}.tfmaterial.json")),
        json.as_bytes(),
    )?);
    files.push(write(
        folder.join("README.txt"),
        readme(&manifest).as_bytes(),
    )?);
    Ok(ExportReport {
        folder,
        files,
        problems,
    })
}

fn readme(m: &Manifest) -> String {
    let pictures: Vec<_> = m.textures.iter().filter(|t| !t.file.is_empty()).collect();
    let mut steps: Vec<String> = vec![
        "Copy this whole folder into your Unity project's Assets folder.".into(),
        "Project Settings > Player > Color Space: Linear.".into(),
    ];
    if !pictures.is_empty() {
        let mut step = String::from(
            "Set up each picture in Textures (click it, change the Inspector, press Apply):",
        );
        for t in &pictures {
            let how = if t.normal_map {
                "Texture Type: Normal map"
            } else if t.srgb {
                "Texture Type: Default, sRGB (Color Texture): ticked"
            } else {
                "Texture Type: Default, sRGB (Color Texture): NOT ticked"
            };
            step.push_str(&format!("\n   - {}: {how}", t.file));
        }
        steps.push(step);
    }
    steps.push(format!(
        "Right-click in the Project window > Create > Material. In its Inspector set Shader to \"{}\".",
        m.shader
    ));
    steps.push(
        "For objects exported from TerraForge (Export objects for Unity), tick \"Box-projected texture \
         coordinates (TerraForge objects)\" on the material, because those models have no texture \
         coordinates of their own. Leave it unticked for models that have them."
            .into(),
    );
    if !pictures.is_empty() {
        let mut step = String::from("Drag each picture onto its slot:");
        for t in &pictures {
            step.push_str(&format!("\n   - {} : {}", t.label, t.file));
        }
        steps.push(step);
    }
    if !m.numbers.is_empty() || !m.colours.is_empty() {
        let mut step =
            String::from("The material also has these settings you can change in Unity:");
        for n in &m.numbers {
            step.push_str(&format!("\n   - {} (starts at {})", n.label, n.value));
        }
        for c in &m.colours {
            step.push_str(&format!("\n   - {} (colour)", c.label));
        }
        steps.push(step);
    }
    let mut s = format!(
        "Material \"{}\" from TerraForge, for Unity's Universal Render Pipeline (URP).\n\n\
         Steps in Unity:\n",
        m.name
    );
    for (i, step) in steps.iter().enumerate() {
        s.push_str(&format!("{}. {step}\n", i + 1));
    }
    s.push_str(
        "\nThe shader file is made by TerraForge. Change the material in TerraForge and export again; \
         edits made to the .shader file are replaced on the next export.\n\n\
         The .tfmaterial.json file lists the same settings for tools that set up the material automatically.\n",
    );
    s
}
