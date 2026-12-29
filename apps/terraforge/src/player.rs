//! The player as a thing in the scene: where it starts, how it plays and
//! every value it plays with, saved with the scene and shown in the
//! Inspector when Player is picked in In the scene. Its place is the
//! character's place (the character is the player's body), so moving one
//! moves the other. Play reads all of it (play.rs).

use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::things::UndoPart;
use crate::ui_kit::{Kind, Sections};
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use tf_core::glam::Vec3;
use tf_logic::{PLAYER, Value, player_code};
use tf_play::{PlayerKind, PlayerSettings};

/// How the player plays, saved in the scene as `player/player.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerDoc {
    pub kind: PlayerKind,
    pub settings: PlayerSettings,
    /// First-person play starts where the editing camera is, as every
    /// scene did before the player had a start spot. Scenes saved before
    /// keep it, so they play as they did.
    pub from_camera: bool,
}

/// The Player movement fields shown under Movement, with their words.
/// `pick` reads the same value from `PlayerSettings` for a scene whose
/// player has no rules as boxes.
struct MoveRow {
    field: &'static str,
    label: &'static str,
    unit: &'static str,
    note: &'static str,
    speed: f64,
    pick: fn(&mut PlayerSettings) -> &mut f32,
}

const MOVE_ROWS: [MoveRow; 7] = [
    MoveRow {
        field: "walkSpeed",
        label: "Walk speed",
        unit: " m/s",
        note: "How fast it walks, in metres a second.",
        speed: 0.05,
        pick: |s| &mut s.walker.speed,
    },
    MoveRow {
        field: "runTimes",
        label: "Run times",
        unit: " ×",
        note: "Holding Shift runs this many times as fast as walking.",
        speed: 0.01,
        pick: |s| &mut s.run_times,
    },
    MoveRow {
        field: "acceleration",
        label: "Speeds up by",
        unit: " m/s²",
        note: "How quickly it gets up to speed and slows down. Higher feels snappier.",
        speed: 0.5,
        pick: |s| &mut s.acceleration,
    },
    MoveRow {
        field: "airControl",
        label: "Control in the air",
        unit: "",
        note: "How much it can steer while in the air: 0 is none, 1 is as much as on the ground.",
        speed: 0.01,
        pick: |s| &mut s.air_control,
    },
    MoveRow {
        field: "coyoteSeconds",
        label: "Jump after a ledge",
        unit: " s",
        note: "A jump still works this long after walking off a ledge, so a late press isn't lost.",
        speed: 0.005,
        pick: |s| &mut s.coyote_seconds,
    },
    MoveRow {
        field: "jumpBufferSeconds",
        label: "Jump pressed early",
        unit: " s",
        note: "A jump pressed this long before landing happens when it lands.",
        speed: 0.005,
        pick: |s| &mut s.jump_buffer_seconds,
    },
    MoveRow {
        field: "turnDegrees",
        label: "Turns",
        unit: " °/s",
        note: "Third-person: how fast the character turns to face where it walks, in degrees a second.",
        speed: 5.0,
        pick: |s| &mut s.turn_degrees,
    },
];

/// The field names Movement shows, so the Logic part doesn't show them twice.
pub fn movement_fields() -> Vec<&'static str> {
    MOVE_ROWS.iter().map(|r| r.field).collect()
}

/// A label on the left and a drag box on the right, as the Inspector's
/// other number rows.
fn number_row(
    ui: &mut egui::Ui,
    label: &str,
    note: &str,
    value: &mut f32,
    unit: &str,
    speed: f64,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(label).note(note);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::DragValue::new(value)
                    .speed(speed)
                    .max_decimals(3)
                    .suffix(unit),
            )
            .note(format!("{label}\n{note}"))
        })
        .inner
    })
    .inner
}

impl EditorApp {
    /// Change how the player plays, as one History line.
    pub fn set_player_kind(&mut self, kind: PlayerKind) {
        if self.play.player.kind == kind {
            return;
        }
        let before = self.play.player;
        self.play.player.kind = kind;
        let label = format!("Set the player to {}", kind.word());
        self.history.push(label.clone(), Snapshot::player(before));
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    fn set_player_from_camera(&mut self, from_camera: bool) {
        if self.play.player.from_camera == from_camera {
            return;
        }
        let before = self.play.player;
        self.play.player.from_camera = from_camera;
        let label = if from_camera {
            "First-person play starts where the camera is"
        } else {
            "First-person play starts at the player"
        };
        self.history.push(label, Snapshot::player(before));
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// The player's own rules for walking, when it has them as boxes.
    fn movement_rules(&self) -> Option<usize> {
        self.logic
            .behaviours
            .get(PLAYER)?
            .iter()
            .position(|b| b.name == player_code::MOVEMENT && b.script.is_none())
    }

    /// Everything about the player under its Place rows in the Inspector:
    /// how it plays, its body, how it moves, its camera and its Logic.
    pub(crate) fn player_sections(&mut self, ui: &mut egui::Ui) {
        ui.label("Plays as");
        ui.horizontal_wrapped(|ui| {
            for k in PlayerKind::ALL {
                let note = match k {
                    PlayerKind::FirstPerson => {
                        "Walk on the ground, seeing through the player's eyes."
                    }
                    PlayerKind::ThirdPerson => "Walk as the character, with the camera behind it.",
                    PlayerKind::FreeCamera => {
                        "Fly anywhere, through hills and walls, from where the camera is."
                    }
                };
                if ui
                    .add(egui::Button::selectable(
                        self.play.player.kind == k,
                        k.word(),
                    ))
                    .note(format!(
                        "{}\n{note} The same choice as next to Play.",
                        k.word()
                    ))
                    .clicked()
                {
                    self.set_player_kind(k);
                }
            }
        });
        if self.play.player.kind == PlayerKind::FirstPerson {
            ui.horizontal_wrapped(|ui| {
                ui.label("Starts");
                let from_camera = self.play.player.from_camera;
                if ui
                    .add(egui::Button::selectable(!from_camera, "At the player"))
                    .note("First-person play starts here, turned the way the player is turned.")
                    .clicked()
                {
                    self.set_player_from_camera(false);
                }
                if ui
                    .add(egui::Button::selectable(from_camera, "Where the camera is"))
                    .note("First-person play starts below the editing camera, looking where it looks, as older scenes did.")
                    .clicked()
                {
                    self.set_player_from_camera(true);
                }
            });
        }

        let sections = Sections::new("player").first_open("movement");
        let mut doc = self.play.player;
        let mut rows = Vec::new();
        sections.show(
            ui,
            "body",
            Kind::Shape,
            "Body",
            format!(
                "{:.2} m tall, jumps {:.2} m",
                doc.settings.walker.height, doc.settings.walker.jump_height
            ),
            |ui| {
                if self.chars.doc.character.is_some() {
                    ui.label(
                        RichText::new(
                            "Third-person makes the body as tall as the character and sizes the rest to match.",
                        )
                        .weak(),
                    );
                }
                let w = &mut doc.settings.walker;
                for (label, note, value, unit, speed) in [
                    ("Height", "How tall the body is, feet to head.", &mut w.height, " m", 0.01),
                    ("Width (radius)", "Half how wide the body is. Wider bumps into more.", &mut w.radius, " m", 0.005),
                    ("Steps up", "The highest ledge it walks up without jumping.", &mut w.step_height, " m", 0.01),
                    ("Steepest slope", "The steepest ground it walks up. Steeper ground slides it back.", &mut w.max_climb_degrees, "°", 0.5),
                    ("Jump height", "How high a jump rises.", &mut w.jump_height, " m", 0.01),
                    ("Gravity", "How fast it falls: 9.81 is the Earth's.", &mut w.gravity, " m/s²", 0.05),
                    ("Weight", "How hard it pushes things it walks into.", &mut w.weight_kg, " kg", 0.5),
                ] {
                    rows.push((number_row(ui, label, note, value, unit, speed), label));
                }
            },
        );
        let rules = self.movement_rules();
        let mut fields_changed = Vec::new();
        sections.show(
            ui,
            "movement",
            Kind::Motion,
            "Movement",
            match rules {
                Some(_) => "Public values of its Player movement rules",
                None => "Built-in walking",
            },
            |ui| {
                for row in &MOVE_ROWS {
                    let value = match rules {
                        Some(i) => self.logic.behaviours[PLAYER][i]
                            .fields
                            .iter()
                            .find(|f| f.name == row.field)
                            .and_then(|f| match f.start {
                                Value::Number(n) => Some(n),
                                _ => None,
                            }),
                        None => Some(*(row.pick)(&mut doc.settings)),
                    };
                    let Some(mut value) = value else {
                        continue;
                    };
                    let note = match rules {
                        Some(_) => format!(
                            "{} It is the field {} of Player movement.",
                            row.note, row.field
                        ),
                        None => row.note.to_owned(),
                    };
                    let r = number_row(ui, row.label, &note, &mut value, row.unit, row.speed);
                    if r.changed() {
                        match rules {
                            Some(_) => fields_changed.push((row.field, row.label, value)),
                            None => *(row.pick)(&mut doc.settings) = value,
                        }
                    }
                    if rules.is_none() {
                        rows.push((r, row.label));
                    }
                }
            },
        );
        sections.show(
            ui,
            "camera",
            Kind::Look,
            "Camera",
            format!("Eyes at {:.2} m", doc.settings.eye_height),
            |ui| {
                let s = &mut doc.settings;
                for (label, note, value, unit, speed) in [
                    ("Eye height", "First-person: how high the eyes are above the feet.", &mut s.eye_height, " m", 0.01),
                    ("Distance behind", "Third-person: how far the camera stays behind. The mouse wheel changes it while playing.", &mut s.camera_distance, " m", 0.05),
                    ("Looks at", "Third-person: the camera looks at this share of the body's height.", &mut s.camera_height, "", 0.01),
                    ("Fly speed", "Free camera: how fast it flies.", &mut s.fly_speed, " m/s", 0.1),
                ] {
                    rows.push((number_row(ui, label, note, value, unit, speed), label));
                }
            },
        );
        for (r, label) in &rows {
            self.thing_row_drag(
                r,
                &format!("Changed the player's {}", label.to_lowercase()),
                UndoPart::Player,
            );
        }
        if doc != self.play.player {
            self.play.player = doc;
        }
        if let Some(i) = rules {
            for (field, label, value) in fields_changed {
                if let Some(f) = self
                    .logic
                    .behaviours
                    .get_mut(PLAYER)
                    .and_then(|l| l.get_mut(i))
                    .and_then(|b| b.fields.iter_mut().find(|f| f.name == field))
                {
                    f.start = Value::Number(value);
                    self.logic
                        .label(format!("Changed the player's {}", label.to_lowercase()));
                }
            }
        }
        self.logic_part(ui, &sections, PLAYER, "the player", &movement_fields());
        if ui
            .button("Save as prefab")
            .note("Save as prefab\nSaves the player, every value above, its rules and its body to the Prefabs tab, to use in another scene.")
            .clicked()
        {
            self.save_as_prefab(None);
        }
    }

    /// The Logic part of an Inspector: the rules on `owner`, each with its
    /// public values to change right here and Open to see its boxes.
    /// Values named in `skip` are shown elsewhere in the Inspector.
    pub(crate) fn logic_part(
        &mut self,
        ui: &mut egui::Ui,
        sections: &Sections,
        owner: &str,
        what: &str,
        skip: &[&str],
    ) {
        let count = self.logic.behaviours.get(owner).map_or(0, Vec::len);
        let summary = match count {
            0 => "No rules yet".to_owned(),
            1 => "1 set of rules".to_owned(),
            n => format!("{n} sets of rules"),
        };
        let mut open = None;
        let mut add = false;
        let mut changed: Vec<(usize, usize, Value)> = Vec::new();
        sections.show(ui, "logic", Kind::Links, "Logic", summary, |ui| {
            let list = self.logic.behaviours.get(owner).cloned().unwrap_or_default();
            if list.is_empty() {
                ui.label(RichText::new(format!("No rules on {what} yet.")).weak());
            }
            for (bi, b) in list.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&b.name).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button("Open")
                            .note(format!("Open\nShows the boxes of {} in Logic mode.", b.name))
                            .clicked()
                        {
                            open = Some(bi);
                        }
                    });
                });
                for (fi, f) in b.fields.iter().enumerate() {
                    if !f.public || f.constant || skip.contains(&f.name.as_str()) {
                        continue;
                    }
                    let note = format!(
                        "{}\nA public value of {}: what it starts at when play starts. Logic can change it while playing.",
                        f.name, b.name
                    );
                    let mut v = f.start.clone();
                    let r = ui.horizontal(|ui| {
                        ui.label(&f.name).note(&note);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match &mut v {
                                Value::Number(n) => ui.add(egui::DragValue::new(n).speed(0.05).max_decimals(3)),
                                Value::Double(n) => ui.add(egui::DragValue::new(n).speed(0.05).max_decimals(4)),
                                Value::Int(n) => ui.add(egui::DragValue::new(n)),
                                Value::YesNo(on) => ui.checkbox(on, ""),
                                Value::Text(t) => ui.text_edit_singleline(t),
                                _ => ui.label(RichText::new("change it in Logic").weak()),
                            }
                            .note(&note)
                        })
                        .inner
                    });
                    if r.inner.changed() {
                        changed.push((bi, fi, v));
                    }
                }
            }
            if ui
                .button("Add rules")
                .note(format!("Add rules\nStarts a new set of rules on {what} and opens it in Logic mode."))
                .clicked()
            {
                add = true;
            }
        });
        for (bi, fi, v) in changed {
            if let Some(f) = self
                .logic
                .behaviours
                .get_mut(owner)
                .and_then(|l| l.get_mut(bi))
                .and_then(|b| b.fields.get_mut(fi))
            {
                let label = format!("Changed {} on {what}", f.name);
                f.start = v;
                self.logic.label(label);
            }
        }
        if add {
            self.set_mode(crate::layout::Mode::Logic);
            self.add_behaviour(owner);
        } else if let Some(i) = open {
            self.set_mode(crate::layout::Mode::Logic);
            self.logic.owner = Some(owner.to_owned());
            self.logic.open = i;
            self.logic.view = crate::graph_view::GraphView::default();
        }
    }
}

impl EditorApp {
    /// Move the camera to show the whole player, from its front.
    pub fn frame_player(&mut self) {
        if self.chars.doc.character.is_some() {
            return self.frame_character();
        }
        let home = self.character_home();
        let w = self.play.player.settings.walker;
        // Room around the body, so the ground it stands on shows too.
        let r = Vec3::new(1.5, 0.3, 1.5);
        // The camera's yaw 0 looks along -Z; the player faces +Z turned by its turn.
        self.camera.yaw = home.turn.to_radians();
        self.camera.pitch = -0.15;
        self.camera
            .frame(home.position - r, home.position + r + Vec3::Y * w.height);
        self.message = "Moved the camera to show the player.".into();
    }

    /// Where a ray (`o` plus `d` times the answer) first meets the
    /// player's body, an upright cylinder as tall and wide as its walker.
    pub(crate) fn player_body_hit(&self, o: Vec3, d: Vec3) -> Option<f32> {
        let w = self.play.player.settings.walker;
        let feet = self.character_home().position;
        let (bottom, top) = (feet.y, feet.y + w.height);
        let r = w.radius.max(0.05);
        let (ox, oz) = (o.x - feet.x, o.z - feet.z);
        let a = d.x * d.x + d.z * d.z;
        let b = 2.0 * (ox * d.x + oz * d.z);
        let c = ox * ox + oz * oz - r * r;
        let mut hits = Vec::new();
        if a > 1e-12 {
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                return None;
            }
            let s = disc.sqrt();
            hits.push((-b - s) / (2.0 * a));
        }
        // The top and bottom: a ray from above or below meets these first.
        if d.y.abs() > 1e-9 {
            for y in [bottom, top] {
                let t = (y - o.y) / d.y;
                let (x, z) = (ox + d.x * t, oz + d.z * t);
                if x * x + z * z <= r * r {
                    hits.push(t);
                }
            }
        }
        hits.into_iter()
            .filter(|&t| t > 0.0 && (bottom - 1e-3..=top + 1e-3).contains(&(o.y + d.y * t)))
            .min_by(f32::total_cmp)
    }

    /// The player in the 3D view when nothing else shows it: an outline of
    /// its body where it starts, its eyes and the way it faces. With a
    /// character, the character is its body and only the facing arrow shows
    /// while it is picked.
    pub fn draw_player_overlay(&self, ui: &egui::Ui, rect: egui::Rect, aspect: f32) {
        use crate::layout::Mode;
        if self.playing() || !matches!(self.mode, Mode::Scene | Mode::Model) {
            return;
        }
        let picked = self.models.doc.picked_character && self.models.doc.picked_bone.is_none();
        let has_body = self.chars.doc.character.is_some();
        if has_body && !picked {
            return;
        }
        let screen = self.model_screen(rect, aspect);
        let painter = ui.painter_at(rect);
        let colour = if picked {
            crate::gizmo::HOT
        } else {
            egui::Color32::from_rgb(124, 196, 127)
        };
        let stroke = egui::Stroke::new(if picked { 2.0 } else { 1.5 }, colour);
        let home = self.character_home();
        let feet = home.position;
        let w = self.play.player.settings.walker;
        let line = |a: Vec3, b: Vec3| {
            if let (Some(a), Some(b)) = (screen.project(a), screen.project(b)) {
                painter.line_segment([a, b], stroke);
            }
        };
        if !has_body {
            let ring = |y: f32| -> Vec<Vec3> {
                (0..=24)
                    .map(|i| {
                        let a = i as f32 / 24.0 * std::f32::consts::TAU;
                        feet + Vec3::new(a.cos() * w.radius, y, a.sin() * w.radius)
                    })
                    .collect()
            };
            for y in [0.0, w.height] {
                for pair in ring(y).windows(2) {
                    line(pair[0], pair[1]);
                }
            }
            for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let side = Vec3::new(x * w.radius, 0.0, z * w.radius);
                line(feet + side, feet + side + Vec3::Y * w.height);
            }
            if let Some(eye) = screen.project(feet + Vec3::Y * self.play.player.settings.eye_height)
            {
                painter.circle_filled(eye, 3.5, egui::Color32::from_rgb(226, 184, 103));
            }
        }
        // Facing: +Z turned by the player's turn, as the character faces.
        let turn = home.turn.to_radians();
        let ahead = Vec3::new(turn.sin(), 0.0, turn.cos());
        let from = feet + Vec3::Y * 0.05;
        let to = from + ahead * (w.radius + 0.8);
        line(from, to);
        let side = Vec3::new(ahead.z, 0.0, -ahead.x) * 0.15;
        line(to, to - ahead * 0.25 + side);
        line(to, to - ahead * 0.25 - side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use crate::things::{Thing, ThingPlace};
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_core::glam::Quat;

    fn editor() -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_player_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.set_mode(Mode::Model);
        a
    }

    #[test]
    fn movement_rows_are_the_player_movement_rules_public_fields() {
        let rules = player_code::movement();
        let mut defaults = PlayerSettings::default();
        for row in &MOVE_ROWS {
            let f = rules
                .fields
                .iter()
                .find(|f| f.name == row.field)
                .unwrap_or_else(|| panic!("Player movement has no field {}", row.field));
            assert!(
                f.public,
                "{} is public, as the Inspector shows it",
                row.field
            );
            assert_eq!(
                f.start,
                Value::Number(*(row.pick)(&mut defaults)),
                "{} starts as the built-in walking does",
                row.field
            );
        }
    }

    #[test]
    fn the_player_is_there_without_a_character_and_moves_like_other_things() {
        let mut a = editor();
        assert!(a.chars.doc.character.is_none());
        let home = a.character_home();
        let size = a.terrain.size();
        assert!(
            (home.position.x - size.x * 0.5).abs() < 1e-3,
            "it starts mid-terrain"
        );
        a.pick_thing(Some(Thing::Character), false, false);
        assert_eq!(a.active_thing(), Some(Thing::Character));
        assert_eq!(a.thing_name(Thing::Character), "the player");
        let to = Vec3::new(40.0, 7.0, 50.0);
        a.set_thing_place(
            Thing::Character,
            ThingPlace {
                position: to,
                turn: Quat::from_rotation_y(1.0),
                size: Vec3::ONE,
            },
        );
        assert_eq!(a.character_home().position, to);
        assert!((a.character_home().turn - 1.0f32.to_degrees()).abs() < 1e-3);
    }

    #[test]
    fn play_starts_at_the_player_facing_its_way_unless_told_otherwise() {
        let mut a = editor();
        a.chars.doc.place = Some(crate::characters::CharacterPlace {
            position: Vec3::new(30.0, 5.0, 40.0),
            turn: 90.0,
            size: 1.0,
        });
        a.camera.position = Vec3::new(1.0, 50.0, 2.0);
        a.camera.yaw = 0.3;
        let (start, yaw, _) = a.play_start();
        assert_eq!(start, Vec3::new(30.0, 5.0, 40.0));
        // Turned 90°, the player faces +X; so does a camera with this yaw.
        let look = tf_core::FlyCamera {
            yaw,
            pitch: 0.0,
            ..a.camera
        }
        .forward();
        assert!((look - Vec3::X).length() < 1e-4, "{look}");
        a.play.player.from_camera = true;
        assert_eq!(a.play_start().0, a.camera.position);
        a.play.player.from_camera = false;
        a.play.player.kind = PlayerKind::FreeCamera;
        assert_eq!(a.play_start(), (a.camera.position, 0.3, a.camera.pitch));
        a.play.player.kind = PlayerKind::ThirdPerson;
        a.play.player.from_camera = true;
        assert_eq!(
            a.play_start().0,
            Vec3::new(30.0, 5.0, 40.0),
            "third-person always walks from the player"
        );
    }

    #[test]
    fn play_uses_the_players_values() {
        let mut a = editor();
        a.play.player.settings.walker.jump_height = 2.75;
        a.play.player.settings.eye_height = 1.2;
        a.start_play();
        let s = a.play.session.as_ref().expect("playing");
        let got = s.game.world.player_settings();
        assert_eq!(got.walker.jump_height, 2.75);
        assert_eq!(got.eye_height, 1.2);
        a.stop_play(None);
    }

    #[test]
    fn how_it_plays_is_one_undo_step() {
        let mut a = editor();
        assert_eq!(a.play.player.kind, PlayerKind::FirstPerson);
        a.set_player_kind(PlayerKind::ThirdPerson);
        a.set_player_kind(PlayerKind::ThirdPerson);
        assert_eq!(a.play.player.kind, PlayerKind::ThirdPerson);
        a.undo();
        assert_eq!(a.play.player.kind, PlayerKind::FirstPerson);
        a.redo();
        assert_eq!(a.play.player.kind, PlayerKind::ThirdPerson);
    }

    #[test]
    fn frame_shows_the_player_from_its_front() {
        let mut a = editor();
        a.chars.doc.place = Some(crate::characters::CharacterPlace {
            position: Vec3::new(30.0, 5.0, 40.0),
            turn: 90.0,
            size: 1.0,
        });
        a.frame_player();
        let to_player = Vec3::new(30.0, 5.9, 40.0) - a.camera.position;
        assert!(to_player.length() < 20.0, "close: {}", to_player.length());
        // The player faces +X, so the camera stands on its +X side looking back.
        assert!(a.camera.forward().x < -0.9, "{}", a.camera.forward());
    }

    #[test]
    fn a_click_on_the_body_picks_the_player() {
        let a = editor();
        let feet = a.character_home().position;
        let w = a.play.player.settings.walker;
        let down = a.player_body_hit(feet + Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y);
        assert!((down.unwrap() - (10.0 - w.height)).abs() < 1e-3, "{down:?}");
        let side = a.player_body_hit(feet + Vec3::new(-5.0, 1.0, 0.0), Vec3::X);
        assert!((side.unwrap() - (5.0 - w.radius)).abs() < 1e-3, "{side:?}");
        let past = a.player_body_hit(feet + Vec3::new(-5.0, 1.0, 1.0), Vec3::X);
        assert_eq!(past, None, "a ray a metre to the side misses");
        let over = a.player_body_hit(feet + Vec3::new(-5.0, w.height + 1.0, 0.0), Vec3::X);
        assert_eq!(over, None, "a ray over its head misses");
    }
}
