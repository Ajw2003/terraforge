//! TerraForge editor entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds

mod app;
mod biomes_ui;
mod characters;
#[cfg(test)]
mod copy_paste_tests;
mod csharp_ui;
mod effects;
mod engine_exports;
mod export_objects;
mod export_scene;
mod file_dialog;
mod game_ui;
mod gizmo;
mod graph_view;
mod ground_looks;
mod guide;
mod help;
mod history;
mod layout;
mod left_off;
mod library_ui;
mod logic_ui;
mod look_ui;
mod material_uses;
mod materials;
mod mode_panels;
mod modeling;
#[cfg(test)]
mod monkey;
mod performance_ui;
mod phones_ui;
mod physics_export;
mod physics_ui;
mod plants_ui;
mod play;
mod project;
mod release_notes;
mod render_art;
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
