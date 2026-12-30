//! Model mode's keyboard shortcuts. They follow Blender where it has one.

use super::OpKind;
use crate::app::{EditorApp, Tool};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use tf_model::MeshSelection;
use tf_model::ops;

/// One shortcut that was pressed this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Copy,
    Paste,
    Apply,
    Cancel,
    EditShape,
    Tool(Tool),
    All,
    None,
    Invert,
    Linked,
    Delete,
    Duplicate,
    Join,
    Op(OpKind),
    Merge,
    Connect,
    Triangulate,
    PointOutside,
    /// X: handles follow the world or the picked thing.
    Space,
    /// Z: handles on the middle or the origin of the thing picked last.
    Place,
    /// G used to pick Move. Say where Move went.
    OldMove,
    /// Ctrl+G: put the picked things in a new group.
    Group,
    /// Ctrl+Shift+G: take the picked group's folder away.
    Ungroup,
    /// H: hide the picked things in the 3D view while editing.
    Hide,
    /// Alt+H: show every hidden thing and group again.
    ShowAll,
}

/// In Model mode Tab switches between whole models and editing the shape,
/// as in Blender. egui would use it to move keyboard focus, which then
/// blocks every other shortcut, so take it out of the input first. Text
/// fields still get it.
pub fn take_tab(ctx: &egui::Context, raw: &mut egui::RawInput) -> bool {
    let typing = ctx
        .memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    if typing {
        return false;
    }
    let mut pressed = false;
    raw.events.retain(|e| match e {
        egui::Event::Key {
            key: Key::Tab,
            pressed: down,
            modifiers,
            ..
        } => {
            pressed |= *down && modifiers.is_none();
            false
        }
        _ => true,
    });
    pressed
}

impl EditorApp {
    /// Shortcuts in Model mode. Ctrl+Z and Ctrl+Y are handled for every mode.
    pub fn model_shortcuts(&mut self, ctx: &egui::Context) {
        let tab = std::mem::take(&mut self.models.tab_pressed);
        if ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.secondary_down()) {
            return; // typing in a field, or flying with W A S D
        }
        if self.models.drag.is_some() {
            return; // Esc, X, Y and Z belong to the drag
        }
        let editing = self.models.doc.editing;
        let actions = ctx.input_mut(|i| {
            let mut out = Vec::new();
            for e in &i.events {
                match e {
                    egui::Event::Copy => out.push(Action::Copy),
                    egui::Event::Paste(_) => out.push(Action::Paste),
                    egui::Event::Key {
                        key: Key::V,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.command => out.push(Action::Paste),
                    _ => {}
                }
            }
            let mut shortcut = |m: Modifiers, k: Key, a: Action| {
                if i.consume_shortcut(&KeyboardShortcut::new(m, k)) {
                    out.push(a);
                }
            };
            // Longer shortcuts first, so Ctrl+B is not also read as B.
            shortcut(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::G,
                Action::Ungroup,
            );
            shortcut(Modifiers::COMMAND, Key::G, Action::Group);
            // Ctrl+D duplicates everywhere else in TerraForge (boxes,
            // screens, keys), so it does here too, beside Blender's Shift+D.
            shortcut(Modifiers::COMMAND, Key::D, Action::Duplicate);
            shortcut(Modifiers::COMMAND, Key::B, Action::Op(OpKind::Bevel));
            shortcut(Modifiers::COMMAND, Key::R, Action::Op(OpKind::LoopCut));
            shortcut(Modifiers::COMMAND, Key::J, Action::Join);
            shortcut(Modifiers::COMMAND, Key::I, Action::Invert);
            shortcut(Modifiers::COMMAND, Key::L, Action::Linked);
            shortcut(Modifiers::COMMAND, Key::T, Action::Triangulate);
            shortcut(Modifiers::COMMAND, Key::E, Action::Op(OpKind::Extrude));
            shortcut(Modifiers::ALT, Key::A, Action::None);
            shortcut(Modifiers::ALT, Key::H, Action::ShowAll);
            shortcut(Modifiers::SHIFT, Key::D, Action::Duplicate);
            shortcut(Modifiers::SHIFT, Key::N, Action::PointOutside);
            let plain = [
                (Key::Enter, Action::Apply),
                (Key::Escape, Action::Cancel),
                // Tools as in Unity: Q W E R T.
                (Key::Q, Action::Tool(Tool::Select)),
                (Key::W, Action::Tool(Tool::Move)),
                (Key::E, Action::Tool(Tool::Turn)),
                (Key::R, Action::Tool(Tool::Resize)),
                (Key::T, Action::Tool(Tool::Transform)),
                (Key::G, Action::OldMove),
                (Key::X, Action::Space),
                (Key::Z, Action::Place),
                (Key::K, Action::Tool(Tool::Knife)),
                (Key::A, Action::All),
                (Key::Delete, Action::Delete),
                (Key::I, Action::Op(OpKind::Inset)),
                (Key::M, Action::Merge),
                (Key::J, Action::Connect),
                (Key::H, Action::Hide),
            ];
            for (k, a) in plain {
                if i.consume_key(Modifiers::NONE, k) {
                    out.push(a);
                }
            }
            if tab {
                out.push(Action::EditShape);
            }
            out
        });
        for a in actions {
            self.model_action(ctx, a, editing);
        }
    }

    fn model_action(&mut self, ctx: &egui::Context, a: Action, editing: bool) {
        let needs_edit = matches!(
            a,
            Action::Op(_)
                | Action::Merge
                | Action::Connect
                | Action::Triangulate
                | Action::Invert
                | Action::Linked
        );
        if needs_edit && !editing {
            if matches!(
                a,
                Action::Op(_) | Action::Merge | Action::Connect | Action::Triangulate
            ) {
                self.message =
                    "That key works on parts of a model. Press Tab to edit the shape first.".into();
            }
            return;
        }
        match a {
            // With the Paint texture tool, copy and paste are for layers.
            Action::Copy if self.tool == Tool::PaintTexture => self.copy_paint_layer(ctx),
            Action::Paste if self.tool == Tool::PaintTexture => self.paste_paint_layer(),
            Action::Copy => self.model_copy(ctx),
            Action::Paste => self.model_paste(),
            Action::Apply => {
                if self.models.pending.is_some() {
                    self.apply_model_op();
                } else if self.tool == Tool::Knife {
                    self.finish_knife();
                }
            }
            Action::Cancel => {
                if self.models.pending.is_some() {
                    self.cancel_model_op();
                } else if !self.models.knife.is_empty() {
                    self.models.knife.clear();
                    self.message = "Dropped the knife cut. Nothing changed.".into();
                } else if editing {
                    self.model_select(|_, _, _| MeshSelection::default());
                } else {
                    // Models, objects, the character, a bone and the ground (P8).
                    self.pick_nothing();
                }
            }
            Action::EditShape => self.toggle_edit_shape(),
            Action::Tool(t) => {
                if t == Tool::Knife && !editing {
                    self.message =
                        "The knife cuts a model's faces. Press Tab to edit the shape first.".into();
                } else {
                    self.tool = t;
                }
            }
            Action::All if editing => self.model_select(|m, _, _| MeshSelection::all(m)),
            Action::All => self.model_step("Picked all models", |doc| {
                doc.picked = doc.list.models.iter().map(|m| m.id).collect();
                if doc.active.is_none() {
                    doc.active = doc.list.models.last().map(|m| m.id);
                }
                Ok(())
            }),
            Action::None if editing => self.model_select(|_, _, _| MeshSelection::default()),
            Action::None => self.pick_nothing(),
            Action::Invert => self.model_select(|m, s, mode| s.inverted(m, mode)),
            Action::Linked => self.model_select(|m, s, mode| s.linked(m, mode)),
            Action::Delete if editing => self.delete_parts(),
            Action::Delete => self.delete_models(),
            Action::Duplicate if editing => {
                self.model_edit("Duplicated parts", ops::duplicate);
                self.tool = Tool::Move;
            }
            Action::Duplicate => self.duplicate_models(),
            Action::Join if !editing => self.join_models(),
            Action::Join => {}
            Action::Op(kind) => self.start_model_op(kind),
            Action::Merge => self.model_edit("Merged points", |m, s| {
                ops::merge(m, &s.vert_list(), ops::MergeAt::Centre)
            }),
            Action::Connect => {
                self.model_edit("Connected points", |m, s| ops::connect(m, &s.vert_list()))
            }
            Action::Triangulate => self.model_edit("Cut into triangles", |m, s| {
                ops::triangulate(m, Some(&s.faces))
            }),
            Action::PointOutside => self.model_edit("Made faces point outside", |m, s| {
                let only = (!s.faces.is_empty()).then_some(&s.faces);
                ops::recalculate_outside(m, only);
                Ok(s.clone())
            }),
            Action::Space => self.toggle_handle_space(),
            Action::Place => self.toggle_handle_place(),
            Action::OldMove => self.message = crate::things::OLD_MOVE_KEY.into(),
            Action::Group if !editing => self.group_picked(),
            Action::Ungroup if !editing => self.ungroup_picked(),
            Action::Group | Action::Ungroup => {
                self.message =
                    "Groups are for whole models. Press Tab to go back to Whole models first."
                        .into();
            }
            Action::Hide if !editing => self.hide_picked(),
            Action::ShowAll if !editing => self.show_everything(),
            Action::Hide | Action::ShowAll => {
                self.message =
                    "H hides whole models. Press Tab to go back to Whole models first.".into();
            }
        }
    }

    /// Status bar hint in Model mode.
    pub fn model_hint(&self) -> &'static str {
        if self.models.pending.is_some() {
            return "Change the amounts in the Inspector   Enter: apply   Esc: cancel";
        }
        match (self.tool, self.models.doc.editing) {
            (Tool::Look, _) => {
                "Left drag: turn around the models   Right mouse + W A S D: fly   F: show picked"
            }
            (Tool::Select, false) => {
                "Click: pick a model   Shift: add, or its whole group   Drag: box   Ctrl+G: group   Tab: edit shape   Ctrl+C / Ctrl+V: copy, paste"
            }
            (Tool::Select, true) => {
                "Click or drag: pick   Shift: add   Ctrl: take away   A: all   Ctrl+E: extrude   Tab: whole models"
            }
            (Tool::Move | Tool::Turn | Tool::Resize | Tool::Transform, _) => {
                "Drag a handle or anywhere   Ctrl: steps   Shift: fine   X / Y / Z while dragging: keep to an axis   Esc: put back   W E R T: tools"
            }
            (Tool::Knife, _) => "Click: add a cut point   Enter: cut   Esc: drop the cut",
            (Tool::PaintTexture, _) => {
                "Left drag: paint   [ ]: brush size   Ctrl+drag: move the picture   Alt+click: clone from   Right mouse + W A S D: fly"
            }
            (Tool::Sculpt, _) => {
                "Left mouse: sculpt the ground   Right mouse + W A S D: fly   [ ]: brush size   1: Look around to add shapes"
            }
            _ => "Right mouse + W A S D: fly",
        }
    }
}
