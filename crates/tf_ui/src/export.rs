//! Writes every screen for Godot and Unity into one folder:
//!
//! - `screens.json`: the screens as TerraForge saves them, which the Unity
//!   companion package turns into a Canvas with TextMeshPro.
//! - `godot/`: a `.tscn` per screen and the script they share.
//! - `unity_ui_toolkit/`: a `.uxml` per screen and `screens.uss`.
//! - `README.txt`: how to use them.

use std::io;
use std::path::{Path, PathBuf};

use crate::model::UiDoc;
use crate::{godot, unity};

/// The folder under `exports/` that File > Export game UI writes to.
pub const FOLDER: &str = "game_ui";

/// What was written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub files: Vec<PathBuf>,
    pub screens: usize,
}

/// The README that goes with the files.
pub fn readme(doc: &UiDoc) -> String {
    let mut s = String::from(
        "Game UI made with TerraForge's Menus and HUD mode.\n\n\
         GODOT 4\n\
         1. Copy the godot folder into your project as res://game_ui (keep terraforge_screen.gd there).\n\
         2. Put a CanvasLayer in your main scene and drag each screen's .tscn under it.\n\
         3. ",
    );
    s.push_str(&godot::project_settings(doc));
    s.push_str(
        "\n4. Each screen sends button_pressed(button_name) when a button is pressed, and does the\n   button's own actions. Call set_value(\"Score\", 10) on a screen to update its fill-ins and bars.\n\n\
         UNITY (Canvas with TextMeshPro)\n\
         1. Install the TerraForge companion package (unity/com.terraforge.companion).\n\
         2. TerraForge > Build game UI from screens.json, and pick screens.json.\n\
         3. Each screen becomes a Canvas with a Canvas Scaler set to the same reference size, and a\n   TerraForgeUiEvents component whose On Button Pressed event names the button.\n\n\
         UNITY (UI Toolkit)\n\
         1. Copy the unity_ui_toolkit folder into Assets.\n\
         2. Make a UI Document with one of the .uxml files and a Panel Settings asset.\n",
    );
    let (mode, follow) = match doc.scaling.fit {
        crate::Fit::GrowWithScreen { follow } => ("Scale With Screen Size", follow),
        crate::Fit::SameSize => ("Constant Pixel Size", 0.5),
    };
    s.push_str(&format!(
        "3. In Panel Settings set Scale Mode to {mode}, Reference Resolution {} x {} and Match {follow}.\n",
        doc.scaling.reference[0] as u32, doc.scaling.reference[1] as u32
    ));
    s
}

/// Writes everything into `dir`, making the folders it needs. Files from an
/// earlier export with the same names are written over.
pub fn write_all(doc: &UiDoc, dir: &Path) -> io::Result<Written> {
    let gd = dir.join("godot");
    let tk = dir.join("unity_ui_toolkit");
    std::fs::create_dir_all(&gd)?;
    std::fs::create_dir_all(&tk)?;
    let mut files = Vec::new();
    let mut put = |path: PathBuf, text: String| -> io::Result<()> {
        std::fs::write(&path, text)?;
        files.push(path);
        Ok(())
    };
    let json = serde_json::to_string_pretty(doc).map_err(io::Error::other)?;
    put(dir.join("screens.json"), json)?;
    put(dir.join("README.txt"), readme(doc))?;
    put(gd.join("terraforge_screen.gd"), godot::SCRIPT.to_owned())?;
    let mut stems = std::collections::HashSet::new();
    for s in &doc.screens {
        let base = godot::file_stem(&s.name);
        let mut stem = base.clone();
        let mut i = 2;
        while !stems.insert(stem.to_lowercase()) {
            stem = format!("{base}_{i}");
            i += 1;
        }
        put(gd.join(format!("{stem}.tscn")), godot::screen_tscn(doc, s))?;
        put(tk.join(format!("{stem}.uxml")), unity::uxml(s))?;
    }
    put(tk.join("screens.uss"), unity::uss(doc))?;
    Ok(Written {
        files,
        screens: doc.screens.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ready;

    #[test]
    fn writes_every_screen_for_both_engines() {
        let dir = std::env::temp_dir().join(format!("tf_ui_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut doc = UiDoc::default();
        for n in ready::NAMES {
            doc.add_screen(ready::by_name(n).unwrap());
        }
        let w = write_all(&doc, &dir).unwrap();
        assert_eq!(w.screens, ready::NAMES.len());
        for f in [
            "screens.json",
            "README.txt",
            "godot/terraforge_screen.gd",
            "godot/Main_menu.tscn",
            "godot/HUD.tscn",
            "unity_ui_toolkit/Pause.uxml",
            "unity_ui_toolkit/screens.uss",
        ] {
            assert!(dir.join(f).is_file(), "{f}");
        }
        let back: UiDoc =
            serde_json::from_str(&std::fs::read_to_string(dir.join("screens.json")).unwrap())
                .unwrap();
        assert_eq!(back, doc);
        assert!(readme(&doc).contains("Reference Resolution 1920 x 1080 and Match 0.5"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
