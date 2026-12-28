//! Pictures of every mode, drawn by the real interface code with no window
//! (see scene_groups/picture.rs), for reviewing how the panels look:
//!
//! ```text
//! TF_TOUR=/some/folder cargo test -p terraforge ui_tour -- --ignored
//! ```

use crate::app::EditorApp;
use crate::layout::{LayoutState, Mode, RightTab};
use crate::left_off::LeftOff;
use crate::scene_groups::picture::draw;
use crate::settings::Settings;

fn coin_hunt(dir: &std::path::Path) -> EditorApp {
    let mut a = EditorApp::start(
        dir.to_path_buf(),
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    );
    a.terrain = tf_terrain::Heightmap::flat(129, 129, 1.0);
    crate::sample_game::coin_hunt(&mut a, false);
    a
}

#[test]
#[ignore = "writes pictures; run by hand"]
fn tour() {
    let out = std::path::PathBuf::from(
        std::env::var_os("TF_TOUR").unwrap_or_else(|| "../../target/tour".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    let dir = std::env::temp_dir().join(format!("tf_tour_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("TF_TOUR_ONLY").unwrap_or_default();
    for (i, mode) in Mode::ALL.into_iter().enumerate() {
        let name = format!("{:02}-{}", i + 1, mode.short_label().replace(' ', "-"));
        if !only.is_empty() && !name.contains(&only) {
            continue;
        }
        let mut a = coin_hunt(&dir);
        a.set_mode(mode);
        draw(&mut a, &out.join(format!("{name}.png")));
    }
    if only.is_empty() || "phones".contains(&only) {
        let mut a = coin_hunt(&dir);
        a.set_mode(Mode::Logic);
        a.open_right_tab(RightTab::Phones);
        draw(&mut a, &out.join("13-phones.png"));
    }
    if only.is_empty() || "boxes".contains(&only) {
        let mut a = coin_hunt(&dir);
        a.set_mode(Mode::Logic);
        a.logic.left_tab = crate::logic_ui::LeftTab::Boxes;
        draw(&mut a, &out.join("14-logic-boxes.png"));
    }
    if only.is_empty() || "history".contains(&only) {
        let mut a = coin_hunt(&dir);
        a.set_mode(Mode::Scene);
        a.layout_state.history_tab = true;
        a.open_right_tab(RightTab::History);
        draw(&mut a, &out.join("15-history.png"));
    }
    if only.is_empty() || "settings".contains(&only) {
        let mut a = coin_hunt(&dir);
        a.settings_open = true;
        draw(&mut a, &out.join("16-settings.png"));
    }
}
