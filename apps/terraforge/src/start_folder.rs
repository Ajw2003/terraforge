//! Where TerraForge keeps its work when it runs from a package.
//!
//! TerraForge keeps materials, textures, models, exports and autosaves in
//! the folder it starts in. On Windows the Start menu shortcut starts it in
//! `Documents\TerraForge`. A Mac app opened from Finder starts in `/`, and
//! an AppImage starts wherever it was opened from, so on those two the app
//! moves itself to `Documents/TerraForge` before the window opens.
//! `cargo run` keeps the folder it was started in.

use std::path::{Path, PathBuf};

/// The `TerraForge.app` folder around `exe`, when `exe` is the program
/// inside a Mac app bundle (`TerraForge.app/Contents/MacOS/terraforge`).
pub fn mac_app_bundle(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app";
    is_bundle.then(|| bundle.to_path_buf())
}

/// The user's Documents folder on Linux: `XDG_DOCUMENTS_DIR` from
/// `~/.config/user-dirs.dirs` when it is set there, otherwise `~/Documents`.
pub fn linux_documents(home: &Path, user_dirs: Option<&str>) -> PathBuf {
    let from_file = user_dirs.and_then(|text| {
        text.lines().find_map(|line| {
            let value = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=")?;
            let value = value.trim().trim_matches('"');
            let path = match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(value),
            };
            // A Documents folder set to the home folder itself would put
            // TerraForge's work straight into home; use the usual name.
            (path.is_absolute() && path != home).then_some(path)
        })
    });
    from_file.unwrap_or_else(|| home.join("Documents"))
}

/// The work folder for a packaged TerraForge, or `None` when it was not
/// started from a package (and so keeps the folder it started in).
pub fn packaged_work_dir(
    exe: &Path,
    appimage: Option<&str>,
    home: Option<&Path>,
    user_dirs: Option<&str>,
) -> Option<PathBuf> {
    let home = home?;
    if cfg!(target_os = "macos") && mac_app_bundle(exe).is_some() {
        return Some(home.join("Documents").join("TerraForge"));
    }
    if cfg!(target_os = "linux") && appimage.is_some_and(|a| !a.is_empty()) {
        return Some(linux_documents(home, user_dirs).join("TerraForge"));
    }
    None
}

/// Moves into `Documents/TerraForge` (making it if needed) when TerraForge
/// runs from a Mac app bundle or an AppImage. Does nothing otherwise, or if
/// the folder cannot be made.
pub fn use_documents_when_packaged() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let appimage = std::env::var("APPIMAGE").ok();
    let user_dirs = home
        .as_ref()
        .and_then(|h| std::fs::read_to_string(h.join(".config/user-dirs.dirs")).ok());
    let Some(dir) = packaged_work_dir(
        &exe,
        appimage.as_deref(),
        home.as_deref(),
        user_dirs.as_deref(),
    ) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_ok() {
        std::env::set_current_dir(&dir).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_inside_a_mac_app_bundle_is_found() {
        assert_eq!(
            mac_app_bundle(Path::new(
                "/Applications/TerraForge.app/Contents/MacOS/terraforge"
            )),
            Some(PathBuf::from("/Applications/TerraForge.app"))
        );
        assert_eq!(
            mac_app_bundle(Path::new("/Users/aj/terraforge/target/release/terraforge")),
            None
        );
        assert_eq!(mac_app_bundle(Path::new("terraforge")), None);
    }

    #[test]
    fn the_linux_documents_folder_comes_from_user_dirs() {
        let home = Path::new("/home/aj");
        assert_eq!(linux_documents(home, None), home.join("Documents"));
        let dirs = "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\n";
        assert_eq!(linux_documents(home, Some(dirs)), home.join("Dokumente"));
        let absolute = "XDG_DOCUMENTS_DIR=\"/data/docs\"";
        assert_eq!(
            linux_documents(home, Some(absolute)),
            PathBuf::from("/data/docs")
        );
        assert_eq!(
            linux_documents(home, Some("XDG_DOCUMENTS_DIR=\"$HOME/\"")),
            home.join("Documents")
        );
    }

    #[test]
    fn only_a_packaged_app_moves() {
        let home = Path::new("/home/aj");
        let plain = Path::new("/home/aj/terraforge/target/release/terraforge");
        assert_eq!(packaged_work_dir(plain, None, Some(home), None), None);
        assert_eq!(packaged_work_dir(plain, Some(""), Some(home), None), None);
        if cfg!(target_os = "linux") {
            assert_eq!(
                packaged_work_dir(
                    Path::new("/tmp/.mount_TerraF/usr/bin/terraforge"),
                    Some("/home/aj/Apps/TerraForge.AppImage"),
                    Some(home),
                    None
                ),
                Some(home.join("Documents/TerraForge"))
            );
        }
        if cfg!(target_os = "macos") {
            assert_eq!(
                packaged_work_dir(
                    Path::new("/Applications/TerraForge.app/Contents/MacOS/terraforge"),
                    None,
                    Some(home),
                    None
                ),
                Some(home.join("Documents/TerraForge"))
            );
        }
    }
}
