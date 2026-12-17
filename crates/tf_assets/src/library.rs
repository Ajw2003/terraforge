use crate::{MeshData, builtin, import_gltf};
use std::path::{Path, PathBuf};

/// Stands for one object in the [`Library`] for as long as the editor runs.
/// Use [`Asset::key`] to refer to it in saved files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetId(pub u32);

/// Drawer sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Trees,
    Plants,
    Rocks,
    /// Models you imported.
    MyModels,
}

impl Category {
    pub const ALL: [Category; 4] = [Self::Trees, Self::Plants, Self::Rocks, Self::MyModels];

    pub fn label(self) -> &'static str {
        match self {
            Self::Trees => "Trees",
            Self::Plants => "Plants",
            Self::Rocks => "Rocks",
            Self::MyModels => "My models",
        }
    }
}

/// Where an object came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    File(PathBuf),
}

pub struct Asset {
    pub id: AssetId,
    /// Stable name for saving: `builtin:pine_tree` or `file:C:/models/oak.glb`.
    pub key: String,
    pub name: String,
    /// One sentence for the hover card.
    pub description: String,
    pub category: Category,
    pub source: Source,
    pub mesh: MeshData,
}

/// Every object the drawer shows.
pub struct Library {
    assets: Vec<Asset>,
}

impl Default for Library {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl Library {
    pub fn empty() -> Self {
        Self { assets: Vec::new() }
    }

    /// The objects that ship with the editor.
    pub fn with_builtins() -> Self {
        let mut lib = Self::empty();
        for b in builtin::all() {
            lib.add(
                format!("builtin:{}", b.key),
                b.name,
                b.description,
                b.category,
                Source::BuiltIn,
                b.mesh,
            );
        }
        lib
    }

    /// Add an object. If one with the same key is already here, its mesh and
    /// details are replaced and it keeps its id.
    pub fn add(
        &mut self,
        key: String,
        name: impl Into<String>,
        description: impl Into<String>,
        category: Category,
        source: Source,
        mesh: MeshData,
    ) -> AssetId {
        if let Some(existing) = self.assets.iter_mut().find(|a| a.key == key) {
            existing.name = name.into();
            existing.description = description.into();
            existing.category = category;
            existing.source = source;
            existing.mesh = mesh;
            return existing.id;
        }
        let id = AssetId(self.assets.len() as u32);
        self.assets.push(Asset {
            id,
            key,
            name: name.into(),
            description: description.into(),
            category,
            source,
            mesh,
        });
        id
    }

    /// Load a `.glb` or `.gltf` file into "My models". Loading the same file
    /// again refreshes it in place.
    pub fn import_file(&mut self, path: &Path) -> Result<AssetId, crate::ImportError> {
        let mesh = import_gltf(path)?;
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().replace(['_', '-'], " "))
            .unwrap_or_else(|| "Model".into());
        let size = mesh.bounds();
        let description = format!(
            "Imported from {}. About {:.1} m high, {} triangles.",
            path.file_name().unwrap_or_default().to_string_lossy(),
            size.1.y - size.0.y,
            mesh.triangle_count()
        );
        Ok(self.add(
            format!("file:{}", path.display()),
            name,
            description,
            Category::MyModels,
            Source::File(path.to_path_buf()),
            mesh,
        ))
    }

    pub fn get(&self, id: AssetId) -> Option<&Asset> {
        self.assets.get(id.0 as usize)
    }

    pub fn by_key(&self, key: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.key == key)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Asset> {
        self.assets.iter()
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Name for messages and history lines, or "missing object".
    pub fn name(&self, id: AssetId) -> &str {
        self.get(id).map_or("missing object", |a| a.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_index_the_library() {
        let lib = Library::with_builtins();
        for a in lib.iter() {
            assert_eq!(lib.get(a.id).unwrap().key, a.key);
        }
        assert_eq!(lib.by_key("builtin:pine_tree").unwrap().name, "Pine tree");
    }

    #[test]
    fn same_key_replaces_and_keeps_id() {
        let mut lib = Library::empty();
        let a = lib.add(
            "k".into(),
            "A",
            "",
            Category::Rocks,
            Source::BuiltIn,
            MeshData::default(),
        );
        let b = lib.add(
            "k".into(),
            "B",
            "",
            Category::Rocks,
            Source::BuiltIn,
            MeshData::default(),
        );
        assert_eq!(a, b);
        assert_eq!(lib.len(), 1);
        assert_eq!(lib.name(a), "B");
    }
}
