//! TerraForge editor entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds

mod app;
mod biomes_ui;
mod build_game;
mod characters;
#[cfg(test)]
mod copy_paste_tests;
mod csharp_ui;
mod effects;
mod engine_exports;
mod export_objects;
mod export_scene;
mod file_dialog;
mod game_mode;
mod game_ui;
mod gizmo;
mod graph_view;
mod ground_looks;
mod guide;
mod help;
mod hierarchy;
mod history;
mod layout;
mod left_off;
mod levels;
mod library_ui;
mod logic_ui;
mod look_ui;
mod material_uses;
mod materials;
mod mcp;
mod mode_panels;
mod modeling;
#[cfg(test)]
mod monkey;
mod performance_ui;
mod phones_ui;
mod physics_export;
mod physics_ui;
mod pick_list;
mod plants_ui;
mod play;
mod player;
mod prefab_drawer;
mod prefab_links;
mod prefabs;
mod project;
#[cfg(test)]
mod promises;
mod release_notes;
mod render_art;
mod sample_game;
mod scatter;
mod scene_groups;
mod select_tool;
mod settings;
mod sound;
mod start_folder;
mod terrain_graph_ui;
mod terrain_tools;
mod terrain_view;
mod texture_paint;
mod textures;
mod theme;
mod things;
mod timeline;
mod ui_kit;
#[cfg(test)]
mod ui_tour;
mod updater;
mod viewport;
mod water_ui;
mod weather_ui;

fn main() -> eframe::Result {
    // `terraforge --version` prints the version and stops; the release
    // checks use it to see which version a package holds.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("TerraForge {}", updater::CURRENT_VERSION);
        return Ok(());
    }
    // `terraforge --check-game <folder or game.tfgame>` plays a built game
    // for ten seconds with no window and says how it went (release checks).
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--check-game") {
        let path = args
            .get(2)
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        std::process::exit(game_mode::check_game(&path));
    }
    // `terraforge --build-sample-game <folder>` builds Coin hunt with this
    // program, for the release checks.
    if args.get(1).is_some_and(|a| a == "--build-sample-game") {
        let path = args
            .get(2)
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        std::process::exit(sample_game::build_sample(&path));
    }
    // `terraforge --mcp [scene.tfscene]` is the MCP connector: an AI app
    // talks to it on stdin and stdout, with no window (docs/MCP.md).
    if args.get(1).is_some_and(|a| a == "--mcp") {
        let scene = args.get(2).map(std::path::PathBuf::from);
        std::process::exit(mcp::run(scene.as_deref()));
    }
    // A built game: a game file beside this program (docs/BUILD-GAME.md).
    if let Some(game) = build_game::find_game() {
        return game_mode::run_game(&game);
    }
    start_folder::use_documents_when_packaged();
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("TerraForge")
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([1024.0, 640.0]),
        wgpu_options: performance_ui::wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "TerraForge",
        options,
        Box::new(|cc| Ok(Box::new(app::EditorApp::new(cc)))),
    )
}
