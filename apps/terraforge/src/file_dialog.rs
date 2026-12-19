//! Open, save and folder dialogs.
//!
//! Every file dialog goes through [`FileDialog`] instead of `rfd` directly
//! (clippy.toml warns on `rfd::FileDialog::new`). In the app it is `rfd`'s
//! dialog. In tests no window ever opens: the answer comes from the test
//! (see [`answer_from`]), so the app tester (src/monkey/) can press any
//! Save or Open button without waiting for a person.

use std::path::{Path, PathBuf};

/// A file dialog, built the same way as `rfd::FileDialog`.
#[cfg(not(test))]
pub struct FileDialog(rfd::FileDialog);

#[cfg(not(test))]
impl FileDialog {
    #[allow(clippy::disallowed_methods)] // the one place that opens rfd's dialog
    pub fn new() -> Self {
        Self(rfd::FileDialog::new())
    }

    pub fn set_title(self, title: impl Into<String>) -> Self {
        Self(self.0.set_title(title))
    }

    pub fn add_filter(self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        Self(self.0.add_filter(name, extensions))
    }

    pub fn set_directory(self, path: impl AsRef<Path>) -> Self {
        Self(self.0.set_directory(path))
    }

    pub fn set_file_name(self, file_name: impl Into<String>) -> Self {
        Self(self.0.set_file_name(file_name))
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        self.0.pick_file()
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        self.0.pick_folder()
    }

    pub fn save_file(self) -> Option<PathBuf> {
        self.0.save_file()
    }
}

/// In tests: the same calls, answered by [`answer_from`], with no window.
#[cfg(test)]
#[derive(Default)]
pub struct FileDialog {
    extensions: Vec<String>,
    file_name: Option<String>,
}

#[cfg(test)]
impl FileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.extensions
            .extend(extensions.iter().map(|e| e.to_string().to_lowercase()));
        self
    }

    pub fn set_directory(self, _path: impl AsRef<Path>) -> Self {
        self
    }

    pub fn set_file_name(mut self, file_name: impl Into<String>) -> Self {
        self.file_name = Some(file_name.into());
        self
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        test_answers::pick_file(&self.extensions)
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        test_answers::folder()
    }

    pub fn save_file(self) -> Option<PathBuf> {
        test_answers::save_file(self.file_name.as_deref(), &self.extensions)
    }
}

/// In tests, answer every dialog on this thread from `folder`: Save picks
/// a file in it, Choose folder picks it, and Open picks the newest file in
/// it with one of the dialog's file types (or nothing, as if cancelled).
/// `None` answers every dialog as if the person pressed Cancel, which is
/// also what happens on a thread that never called this.
#[cfg(test)]
pub fn answer_from(folder: Option<PathBuf>) {
    test_answers::FOLDER.with(|f| *f.borrow_mut() = folder);
}

#[cfg(test)]
mod test_answers {
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        pub static FOLDER: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    pub fn folder() -> Option<PathBuf> {
        FOLDER.with(|f| f.borrow().clone())
    }

    pub fn save_file(name: Option<&str>, extensions: &[String]) -> Option<PathBuf> {
        let dir = folder()?;
        let name = match (name, extensions.first()) {
            (Some(n), _) => n.to_owned(),
            (None, Some(ext)) => format!("saved.{ext}"),
            (None, None) => "saved".to_owned(),
        };
        Some(dir.join(name))
    }

    pub fn pick_file(extensions: &[String]) -> Option<PathBuf> {
        let dir = folder()?;
        let fits = |p: &PathBuf| {
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            extensions.is_empty() || extensions.iter().any(|e| *e == ext || e == "*")
        };
        std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .filter(fits)
            .max_by_key(|p| {
                std::fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .map(|t| (t, p.clone()))
            })
    }

    mod tests {
        use super::super::*;

        #[test]
        fn without_answers_every_dialog_is_cancelled() {
            answer_from(None);
            assert_eq!(FileDialog::new().pick_file(), None);
            assert_eq!(FileDialog::new().save_file(), None);
            assert_eq!(FileDialog::new().pick_folder(), None);
        }

        #[test]
        fn answers_come_from_the_folder() {
            let dir = std::env::temp_dir().join(format!("tf_dialog_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            answer_from(Some(dir.clone()));
            let saved = FileDialog::new()
                .add_filter("Scene", &["tfscene"])
                .set_file_name("a.tfscene")
                .save_file()
                .unwrap();
            assert_eq!(saved, dir.join("a.tfscene"));
            assert_eq!(
                FileDialog::new()
                    .add_filter("Scene", &["tfscene"])
                    .pick_file(),
                None,
                "nothing saved yet"
            );
            std::fs::write(&saved, "x").unwrap();
            assert_eq!(
                FileDialog::new()
                    .add_filter("Scene", &["tfscene"])
                    .pick_file(),
                Some(saved)
            );
            assert_eq!(
                FileDialog::new()
                    .add_filter("Pictures", &["png"])
                    .pick_file(),
                None
            );
            assert_eq!(FileDialog::new().pick_folder(), Some(dir.clone()));
            answer_from(None);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
