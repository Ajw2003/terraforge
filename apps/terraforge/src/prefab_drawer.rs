//! The Prefabs tab beside the Library: find a prefab, drag it onto the
//! ground for a copy, or right-click it. Saving a prefab is in the right-
//! click menu of In the scene's rows and in the Inspector (prefabs.rs).

use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;
use eframe::egui::{self, RichText, Sense, vec2};
use tf_core::glam::Vec2;

/// A prefab being dragged from the drawer, by its id.
#[derive(Clone, Copy, Debug)]
pub struct PrefabDrag(pub u64);

const TILE: egui::Vec2 = egui::vec2(132.0, 92.0);

/// Paint the prefab mark: a cube drawn in lines.
pub fn prefab_mark(painter: &egui::Painter, c: egui::Pos2, r: f32, colour: egui::Color32) {
    let s = egui::Stroke::new(2.0, colour);
    let p = |x: f32, y: f32| c + vec2(x * r, y * r);
    let outline = vec![
        p(0.0, -1.0),
        p(0.9, -0.5),
        p(0.9, 0.5),
        p(0.0, 1.0),
        p(-0.9, 0.5),
        p(-0.9, -0.5),
    ];
    painter.add(egui::Shape::closed_line(outline, s));
    painter.line_segment([p(-0.9, -0.5), p(0.0, 0.0)], s);
    painter.line_segment([p(0.9, -0.5), p(0.0, 0.0)], s);
    painter.line_segment([p(0.0, 0.0), p(0.0, 1.0)], s);
}

/// The blue that marks prefabs and their copies: the shared Start blue
/// (ui_kit.rs), as Unity marks prefab rows blue.
pub const PREFAB_BLUE: egui::Color32 = egui::Color32::from_rgb(0x6F, 0xA8, 0xDC);

impl EditorApp {
    /// The Library | Prefabs switch above the drawer.
    pub fn drawer_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::selectable(!self.prefabs.open, "Library"))
                .note("Library\nObjects to scatter or drag onto the ground.")
                .clicked()
            {
                self.prefabs.open = false;
            }
            if ui
                .add(egui::Button::selectable(self.prefabs.open, "Prefabs"))
                .note("Prefabs\nThings you saved to reuse, down to their Logic. Drag one onto the ground for a copy.")
                .clicked()
            {
                self.prefabs.open = true;
            }
        });
    }

    /// The prefab drawer.
    pub fn prefab_drawer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Prefabs").strong()).note(
                "Prefabs\nSaved in the prefabs folder, so every scene sees them. Right-click a row in In the scene and pick Save as prefab to add one.",
            );
            ui.label(RichText::new(format!("{} saved", self.prefabs.list.len())).weak());
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.prefabs.search)
                .hint_text("Search prefabs")
                .desired_width(ui.available_width()),
        )
        .note("Search prefabs\nShows prefabs whose name or folder has what you type.");
        let folders = self.prefabs.folders();
        if !folders.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(egui::Button::selectable(self.prefabs.folder.is_none(), "All").small())
                    .clicked()
                {
                    self.prefabs.folder = None;
                }
                for f in folders {
                    let on = self.prefabs.folder.as_deref() == Some(f.as_str());
                    if ui
                        .add(egui::Button::selectable(on, &f).small())
                        .note(format!("Show only prefabs in {f}."))
                        .clicked()
                    {
                        self.prefabs.folder = Some(f);
                    }
                }
            });
        }
        ui.separator();
        let search = self.prefabs.search.trim().to_lowercase();
        let shown: Vec<u64> = self
            .prefabs
            .list
            .iter()
            .filter(|p| self.prefabs.folder.as_ref().is_none_or(|f| *f == p.folder))
            .filter(|p| {
                search.is_empty()
                    || p.name.to_lowercase().contains(&search)
                    || p.folder.to_lowercase().contains(&search)
            })
            .map(|p| p.id)
            .collect();
        if ui
            .small_button("Import...")
            .note("Import a prefab\nAdds a .tfprefab file to the drawer. You can also drop the file on the window.")
            .clicked()
            && let Some(path) = crate::file_dialog::FileDialog::new()
                .set_title("Import a prefab")
                .add_filter("Prefab", &["tfprefab"])
                .pick_file()
        {
            self.import_prefab(&path);
        }
        egui::ScrollArea::vertical()
            .id_salt("prefab_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for id in &shown {
                        self.prefab_tile(ui, *id);
                    }
                });
                if self.prefabs.list.is_empty() {
                    ui.label(
                        RichText::new(
                            "No prefabs yet. Right-click a model, object, sound, group or the Player in In the scene and pick Save as prefab.",
                        )
                        .weak(),
                    );
                } else if shown.is_empty() {
                    ui.label(RichText::new("Nothing matches.").weak());
                }
            });
    }

    fn prefab_tile(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(p) = self.prefabs.get(id) else {
            return;
        };
        let (name, what, folder) = (p.name.clone(), p.describe(), p.folder.clone());
        let copies = self.copies_of(id).len();
        let (rect, r) = ui.allocate_exact_size(TILE, Sense::click_and_drag());
        r.dnd_set_drag_payload(PrefabDrag(id));
        if r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let v = ui.visuals();
        let fill = if r.hovered() {
            v.widgets.hovered.weak_bg_fill
        } else {
            v.widgets.inactive.weak_bg_fill
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            4.0,
            fill,
            v.widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        prefab_mark(
            painter,
            rect.center_top() + vec2(0.0, 26.0),
            15.0,
            PREFAB_BLUE,
        );
        let text = v.text_color();
        let weak = v.weak_text_color();
        painter.text(
            rect.left_top() + vec2(8.0, 50.0),
            egui::Align2::LEFT_TOP,
            &name,
            egui::FontId::proportional(13.0),
            text,
        );
        let sub = match (copies, folder.is_empty()) {
            (0, true) => what.clone(),
            (0, false) => folder.clone(),
            (n, _) => format!("{n} in this scene"),
        };
        painter.text(
            rect.left_top() + vec2(8.0, 68.0),
            egui::Align2::LEFT_TOP,
            sub,
            egui::FontId::proportional(11.0),
            weak,
        );
        let r = r.note(format!(
            "{name}\n{what}. Drag it onto the ground for a copy, or double-click to put one in the middle of the view. Right-click for more."
        ));
        if r.double_clicked() {
            let at = self.view_middle_on_ground();
            self.place_prefab(id, at);
        }
        r.context_menu(|ui| {
            if ui.button("Place in the middle of the view").clicked() {
                let at = self.view_middle_on_ground();
                self.place_prefab(id, at);
                ui.close();
            }
            if copies > 0 && ui.button("Pick its copies").clicked() {
                let mut first = true;
                for g in self.copies_of(id) {
                    self.pick_group(g, !first);
                    first = false;
                }
                ui.close();
            }
            if ui
                .button("Export...")
                .note("Saves it as a .tfprefab file to take to another computer. Drop the file on TerraForge there, or use Import, to add it.")
                .clicked()
            {
                ui.close();
                if let Some(path) = crate::file_dialog::FileDialog::new()
                    .set_title("Export a prefab")
                    .add_filter("Prefab", &["tfprefab"])
                    .set_file_name(format!("{}.tfprefab", crate::prefabs::file_stem(&name)))
                    .save_file()
                {
                    self.export_prefab(id, &path);
                }
            }
            ui.separator();
            if ui
                .button("Delete")
                .note("Takes it out of the drawer. Its file moves to the prefabs folder's deleted folder, and its copies stay as plain groups.")
                .clicked()
            {
                self.delete_prefab(id);
                ui.close();
            }
        });
    }

    /// Take a prefab out of the drawer; its copies become plain groups.
    pub fn delete_prefab(&mut self, id: u64) {
        let Some(p) = self.prefabs.remove(id) else {
            return;
        };
        for g in self.copies_of(id) {
            if let Some(grp) = self.models.doc.groups.get_mut(g) {
                grp.prefab = None;
            }
        }
        self.models.committed = self.models.doc.clone();
        self.message = format!(
            "Took {} out of the drawer. Its file is in {}.",
            p.name,
            self.prefabs.dir.join("deleted").display()
        );
    }

    /// A prefab dropped on the 3D view: a copy where it lands on the ground.
    pub fn prefab_drop_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        let Some(drag) = response.dnd_release_payload::<PrefabDrag>() else {
            return;
        };
        if !matches!(self.mode, Mode::Scene | Mode::Model) {
            self.message = "Copies of prefabs go in Scene or Model mode.".into();
            return;
        }
        let rect = response.rect;
        let hit = ui.input(|i| i.pointer.hover_pos()).and_then(|p| {
            let uv = Vec2::new(
                (p.x - rect.min.x) / rect.width(),
                (p.y - rect.min.y) / rect.height(),
            );
            let ray = self.camera.screen_ray(uv, aspect);
            self.terrain.raycast(&ray, self.camera.far)
        });
        match hit {
            Some(at) => {
                self.place_prefab(drag.0, at);
            }
            None => self.message = "Nothing placed: drop the prefab onto the ground.".into(),
        }
    }
}
