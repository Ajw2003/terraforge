//! Bringing models in from files.
//!
//! | Format | Shape | Skeleton and skin | Animations |
//! |---|---|---|---|
//! | glTF 2.0 (`.gltf`, `.glb`) | yes | yes | yes |
//! | FBX, binary (`.fbx`) | yes | not yet: use auto-rig | not yet |
//! | Wavefront OBJ (`.obj`) | yes | no (format has none) | no |

mod fbx;
mod gltf_file;
mod obj;

use crate::character::Character;
use std::fmt;
use std::path::Path;

pub use fbx::parse as parse_fbx;
pub use obj::parse as parse_obj;

/// File types the editor offers in its file picker.
pub const EXTENSIONS: &[&str] = &["glb", "gltf", "fbx", "obj"];

#[derive(Debug)]
pub enum ImportError {
    Read(std::io::Error),
    UnknownType(String),
    Broken(String),
    Empty,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the file ({e})"),
            Self::UnknownType(ext) => write!(
                f,
                "\"{ext}\" files are not supported. Use .glb, .gltf, .fbx or .obj"
            ),
            Self::Broken(why) => write!(f, "the file could not be understood: {why}"),
            Self::Empty => write!(f, "the file has no triangles in it"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<std::io::Error> for ImportError {
    fn from(e: std::io::Error) -> Self {
        Self::Read(e)
    }
}

/// What came in, plus notes for the user about anything left out.
pub struct Imported {
    pub character: Character,
    /// Plain sentences, for example "Textures are not shown yet."
    pub notes: Vec<String>,
}

/// Read a self-contained glTF or GLB from memory (no outside files).
pub fn from_gltf_bytes(bytes: &[u8], name: &str) -> Result<Imported, ImportError> {
    gltf_file::parse(bytes, name, |uri| {
        Err(std::io::Error::other(format!("{uri} is outside the file")))
    })
}

/// Load a model file. The type is picked from the file extension.
pub fn load(path: &Path) -> Result<Imported, ImportError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Model")
        .to_string();
    let mut imported = match ext.as_str() {
        "glb" | "gltf" => gltf_file::load(path, &name)?,
        "fbx" => {
            let (mesh, notes) = fbx::parse(&std::fs::read(path)?)?;
            Imported {
                character: Character::from_mesh(&name, mesh),
                notes,
            }
        }
        "obj" => {
            let text = std::fs::read_to_string(path)?;
            let mtl = obj::find_material_file(&text)
                .and_then(|f| std::fs::read_to_string(path.with_file_name(f)).ok());
            let mesh = obj::parse(&text, mtl.as_deref())?;
            Imported {
                character: Character::from_mesh(&name, mesh),
                notes: Vec::new(),
            }
        }
        other => return Err(ImportError::UnknownType(other.to_string())),
    };
    if imported.character.mesh.triangle_count() == 0 {
        return Err(ImportError::Empty);
    }
    imported.character.source = path.display().to_string();
    Ok(imported)
}
