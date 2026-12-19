//! Writes each screen as a Godot 4 Control scene (`.tscn`). Godot's anchors
//! and offsets work the same way as [`crate::Axis`], so a screen keeps its
//! shape at every window size. Rows, Columns and Grids become box and grid
//! containers. A small script on each screen sends button presses as a
//! signal and does the buttons' built-in actions.

use std::collections::HashSet;

use crate::layout::{Estimate, Laid, lay_out};
use crate::model::{
    Align, Arrange, Axis, Element, GroupEl, Kind, Look, Overflow, Screen, TextStyle, UiDoc,
};
use crate::{Rect, Rgba};

/// Where the screen script goes in the Godot project.
pub const SCRIPT_PATH: &str = "res://game_ui/terraforge_screen.gd";

/// The script every screen uses.
pub const SCRIPT: &str = r#"# Made by TerraForge. Sends button presses as signals and does each
# button's built-in actions (show or hide a screen, send a message, set a
# value, stop). Call set_value("Score", 10) to update fill-ins like
# "Score: {Score}", bars, sliders and toggles that show that value.
extends Control

signal button_pressed(button_name: String)
signal message_sent(message: String)
signal value_set(value_name: String, value: float)

var _values := {}

func _ready() -> void:
	for node in find_children("*", "BaseButton", true, false):
		if node is CheckBox:
			node.toggled.connect(func(on): _set_and_tell(node.get_meta("terraforge_value", ""), 1.0 if on else 0.0))
		elif node is Button:
			node.pressed.connect(_on_pressed.bind(node))
	for node in find_children("*", "HSlider", true, false):
		node.value_changed.connect(func(v): _set_and_tell(node.get_meta("terraforge_value", ""), v))
	_refresh()

func set_value(value_name: String, value: float) -> void:
	_values[value_name.strip_edges().to_lower()] = value
	_refresh()

func _set_and_tell(value_name: String, value: float) -> void:
	if value_name == "":
		return
	_values[value_name.strip_edges().to_lower()] = value
	value_set.emit(value_name, value)
	_refresh()

func _on_pressed(button: Button) -> void:
	button_pressed.emit(String(button.name))
	var actions = JSON.parse_string(button.get_meta("terraforge_actions", "[]"))
	if actions == null:
		return
	for a in actions:
		match a.get("do", ""):
			"show_screen":
				var other = get_parent().get_node_or_null(NodePath(a.get("screen", "")))
				if other:
					other.show()
			"hide_screen":
				var screen_name: String = a.get("screen", "")
				var target = self if screen_name == "" else get_parent().get_node_or_null(NodePath(screen_name))
				if target:
					target.hide()
			"send_message":
				message_sent.emit(a.get("message", ""))
			"set_value":
				_set_and_tell(a.get("value", ""), float(a.get("to", 0.0)))
			"stop_play":
				get_tree().quit()

func _value(value_name: String) -> float:
	return _values.get(value_name.strip_edges().to_lower(), 0.0)

func _fill(text: String) -> String:
	var out := ""
	var i := 0
	while i < text.length():
		var c := text[i]
		if c == "{" and i + 1 < text.length() and text[i + 1] == "{":
			out += "{"
			i += 2
		elif c == "}" and i + 1 < text.length() and text[i + 1] == "}":
			out += "}"
			i += 2
		elif c == "{" and text.find("}", i) > i + 1:
			var end := text.find("}", i)
			var v := _value(text.substr(i + 1, end - i - 1))
			out += str(int(v)) if v == floor(v) else str(snappedf(v, 0.01))
			i = end + 1
		else:
			out += c
			i += 1
	return out

func _refresh() -> void:
	for node in find_children("*", "", true, false):
		if node.has_meta("terraforge_text"):
			node.text = _fill(node.get_meta("terraforge_text"))
		if node.has_meta("terraforge_value"):
			var key: String = String(node.get_meta("terraforge_value")).strip_edges().to_lower()
			if not _values.has(key):
				continue
			if node is ProgressBar:
				node.value = _values[key]
			elif node is HSlider:
				node.set_value_no_signal(_values[key])
			elif node is CheckBox:
				node.set_pressed_no_signal(_values[key] > 0.5)
"#;

/// What to put in the Godot project settings, as a README line.
pub fn project_settings(doc: &UiDoc) -> String {
    format!(
        "In Project Settings > Display > Window set Viewport Width {} and Height {}, Stretch Mode canvas_items and Aspect expand, so the screens grow with the window as they do in TerraForge.",
        doc.scaling.reference[0] as u32, doc.scaling.reference[1] as u32
    )
}

/// A Godot node name: no `.`, `:`, `@`, `/`, `"` or `%`, unique among siblings.
fn node_name(name: &str, taken: &mut HashSet<String>) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| if ".:@/\"%".contains(c) { '_' } else { c })
        .collect();
    let base = if clean.is_empty() {
        "Element".to_string()
    } else {
        clean
    };
    let mut n = base.clone();
    let mut i = 2;
    while !taken.insert(n.clone()) {
        n = format!("{base}{i}");
        i += 1;
    }
    n
}

/// A quoted Godot string.
pub fn string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn colour(c: Rgba) -> String {
    let f = |v: u8| format!("{:.3}", v as f32 / 255.0);
    format!("Color({}, {}, {}, {})", f(c[0]), f(c[1]), f(c[2]), f(c[3]))
}

fn num(v: f32) -> String {
    let v = (v * 1000.0).round() / 1000.0;
    let v = if v == 0.0 { 0.0 } else { v };
    if v == v.trunc() {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

/// Lighter (positive) or darker (negative) by `by` of the way to white or black.
pub fn shade(c: Rgba, by: f32) -> Rgba {
    let m = |v: u8| {
        let v = v as f32;
        if by >= 0.0 {
            (v + (255.0 - v) * by).round() as u8
        } else {
            (v * (1.0 + by)).round() as u8
        }
    };
    [m(c[0]), m(c[1]), m(c[2]), c[3]]
}

fn align_word(a: Align) -> i32 {
    match a {
        Align::Start => 0,
        Align::Centre => 1,
        Align::End => 2,
    }
}

fn box_type(g: &GroupEl) -> &'static str {
    match g.arrange {
        Arrange::Row => "HBoxContainer",
        Arrange::Column => "VBoxContainer",
        Arrange::Grid { .. } => "GridContainer",
    }
}

fn box_props(n: &mut String, g: &GroupEl) {
    match g.arrange {
        Arrange::Grid { columns } => {
            n.push_str(&format!(
                "columns = {}\ntheme_override_constants/h_separation = {}\ntheme_override_constants/v_separation = {}\n",
                columns.max(1),
                g.gap.round() as i32,
                g.gap.round() as i32
            ));
        }
        Arrange::Row | Arrange::Column => {
            let main = if g.arrange == Arrange::Row { 0 } else { 1 };
            n.push_str(&format!(
                "theme_override_constants/separation = {}\nalignment = {}\n",
                g.gap.round() as i32,
                align_word(g.align[main])
            ));
        }
    }
}

fn text_props(out: &mut String, text: &str, style: &TextStyle) {
    let shown = crate::text::fill(text, &|_| Some(0.0));
    out.push_str(&format!("text = {}\n", string(&shown)));
    if !crate::text::names(text).is_empty() {
        out.push_str(&format!("metadata/terraforge_text = {}\n", string(text)));
    }
    out.push_str(&format!(
        "theme_override_font_sizes/font_size = {}\ntheme_override_colors/font_color = {}\n",
        style.size.round() as i32,
        colour(style.colour)
    ));
    if style.outline {
        out.push_str(&format!(
            "theme_override_colors/font_outline_color = Color(0, 0, 0, 0.85)\ntheme_override_constants/outline_size = {}\n",
            (style.size / 6.0).round().max(2.0) as i32
        ));
    }
    if style.shadow {
        out.push_str("theme_override_colors/font_shadow_color = Color(0, 0, 0, 0.6)\ntheme_override_constants/shadow_offset_x = 2\ntheme_override_constants/shadow_offset_y = 3\n");
    }
}

/// Anchors and offsets for an element placed by its own axes.
fn anchors(out: &mut String, e: &Element, rect: Rect, parent: Rect) {
    out.push_str("layout_mode = 1\n");
    for (a, (lo, hi)) in [("left", "right"), ("top", "bottom")]
        .into_iter()
        .enumerate()
    {
        let (start, len) = rect.axis(a);
        let (ps, pl) = parent.axis(a);
        let (from, to, off_lo, off_hi) = match *e.place.axis(a) {
            Axis::Stick { at, .. } => {
                let off = start - (ps + at * pl);
                (at, at, off, off + len)
            }
            Axis::Stretch {
                from,
                to,
                start_gap,
                end_gap,
            } => (from, to, start_gap, -end_gap),
        };
        out.push_str(&format!(
            "anchor_{lo} = {}\nanchor_{hi} = {}\noffset_{lo} = {}\noffset_{hi} = {}\n",
            num(from),
            num(to),
            num(off_lo),
            num(off_hi)
        ));
    }
}

/// Size settings for an element placed by a container.
fn in_container(out: &mut String, e: &Element, rect: Rect, align: [Align; 2]) {
    out.push_str(&format!(
        "layout_mode = 2\ncustom_minimum_size = Vector2({}, {})\n",
        num(e.place.x.size().map_or(0.0, |_| rect.w)),
        num(e.place.y.size().map_or(0.0, |_| rect.h))
    ));
    for (a, word) in ["horizontal", "vertical"].into_iter().enumerate() {
        let flags = if e.fill[a] || e.place.axis(a).size().is_none() {
            3
        } else {
            match align[a] {
                Align::Start => 0,
                Align::Centre => 4,
                Align::End => 8,
            }
        };
        out.push_str(&format!("size_flags_{word} = {flags}\n"));
    }
}

struct Writer<'a> {
    subs: Vec<String>,
    nodes: Vec<String>,
    laid: &'a Laid,
}

impl Writer<'_> {
    fn style(&mut self, look: &Look, pad: f32) -> String {
        let id = format!("StyleBoxFlat_{}", self.subs.len() + 1);
        let r = look.corner.round() as i32;
        let b = look.border.round() as i32;
        let mut s = format!(
            "[sub_resource type=\"StyleBoxFlat\" id=\"{id}\"]\nbg_color = {}\n",
            colour(look.fill)
        );
        for c in ["top_left", "top_right", "bottom_right", "bottom_left"] {
            s += &format!("corner_radius_{c} = {r}\n");
        }
        if b > 0 {
            for side in ["left", "top", "right", "bottom"] {
                s += &format!("border_width_{side} = {b}\n");
            }
            s += &format!("border_color = {}\n", colour(look.border_colour));
        }
        if pad > 0.0 {
            for side in ["left", "top", "right", "bottom"] {
                s += &format!("content_margin_{side} = {}\n", num(pad));
            }
        }
        self.subs.push(s);
        id
    }

    fn element(
        &mut self,
        e: &Element,
        parent_path: &str,
        parent_rect: Rect,
        group: Option<[Align; 2]>,
        taken: &mut HashSet<String>,
    ) {
        let Some(rect) = self.laid.rect(e.id) else {
            return;
        };
        let name = node_name(&e.name, taken);
        let wrapped = matches!(&e.kind, Kind::Group(g) if g.padding > 0.0 || g.look.fill[3] > 0);
        let ty = match &e.kind {
            Kind::Panel(_) => "Panel",
            Kind::Text(_) => "Label",
            Kind::Button(_) => "Button",
            Kind::Bar(_) => "ProgressBar",
            Kind::Slider(_) => "HSlider",
            Kind::Toggle(_) => "CheckBox",
            Kind::Group(_) if wrapped => "PanelContainer",
            Kind::Group(g) => box_type(g),
        };
        let mut n = format!(
            "[node name={} type=\"{ty}\" parent={}]\n",
            string(&name),
            string(parent_path)
        );
        match group {
            Some(align) => in_container(&mut n, e, rect, align),
            None => anchors(&mut n, e, rect, parent_rect),
        }
        if !e.kind.interactive() {
            n.push_str("mouse_filter = 2\n");
        }
        match &e.kind {
            Kind::Panel(look) => {
                let s = self.style(look, 0.0);
                n.push_str(&format!(
                    "theme_override_styles/panel = SubResource(\"{s}\")\n"
                ));
            }
            Kind::Text(t) => {
                text_props(&mut n, &t.text, &t.style);
                n.push_str(&format!(
                    "horizontal_alignment = {}\nvertical_alignment = {}\n",
                    align_word(t.style.align[0]),
                    align_word(t.style.align[1])
                ));
                match t.style.overflow {
                    Overflow::Wrap | Overflow::Shrink { .. } => n.push_str("autowrap_mode = 3\n"),
                    Overflow::CutOff => n.push_str("clip_text = true\ntext_overrun_behavior = 3\n"),
                }
            }
            Kind::Button(b) => {
                text_props(&mut n, &b.text, &b.style);
                for (state, by) in [
                    ("normal", 0.0),
                    ("hover", 0.15),
                    ("pressed", -0.2),
                    ("focus", 0.15),
                ] {
                    let look = Look {
                        fill: shade(b.look.fill, by),
                        ..b.look
                    };
                    let s = self.style(&look, 0.0);
                    n.push_str(&format!(
                        "theme_override_styles/{state} = SubResource(\"{s}\")\n"
                    ));
                }
                let actions = serde_json::to_string(&b.actions).unwrap_or_else(|_| "[]".into());
                n.push_str(&format!(
                    "metadata/terraforge_actions = {}\n",
                    string(&actions)
                ));
            }
            Kind::Bar(b) => {
                n.push_str(&format!(
                    "max_value = {}\nvalue = 0.0\nshow_percentage = false\n",
                    num(b.max)
                ));
                let back = self.style(&b.back, 0.0);
                let fill = self.style(
                    &Look {
                        fill: b.fill,
                        ..b.back
                    },
                    0.0,
                );
                n.push_str(&format!(
                    "theme_override_styles/background = SubResource(\"{back}\")\ntheme_override_styles/fill = SubResource(\"{fill}\")\nmetadata/terraforge_value = {}\n",
                    string(b.value.trim())
                ));
            }
            Kind::Slider(s) => {
                n.push_str(&format!(
                    "min_value = {}\nmax_value = {}\nstep = {}\nvalue = {}\nmetadata/terraforge_value = {}\n",
                    num(s.min),
                    num(s.max),
                    num(if s.step > 0.0 { s.step } else { 0.001 }),
                    num(s.start),
                    string(s.value.trim())
                ));
            }
            Kind::Toggle(t) => {
                text_props(&mut n, &t.text, &t.style);
                if t.start_on {
                    n.push_str("button_pressed = true\n");
                }
                n.push_str(&format!(
                    "metadata/terraforge_value = {}\n",
                    string(t.value.trim())
                ));
            }
            Kind::Group(g) => {
                if wrapped {
                    let s = self.style(&g.look, g.padding);
                    n.push_str(&format!(
                        "theme_override_styles/panel = SubResource(\"{s}\")\n"
                    ));
                } else {
                    box_props(&mut n, g);
                }
            }
        }
        self.nodes.push(n);
        let me = if parent_path == "." {
            name.clone()
        } else {
            format!("{parent_path}/{name}")
        };
        let mut inner = HashSet::new();
        let (kids_path, kids_group) = match &e.kind {
            Kind::Group(g) if wrapped => {
                let box_name = format!("{name} items");
                let mut b = format!(
                    "[node name={} type=\"{}\" parent={}]\nlayout_mode = 2\nmouse_filter = 2\n",
                    string(&box_name),
                    box_type(g),
                    string(&me)
                );
                box_props(&mut b, g);
                self.nodes.push(b);
                (format!("{me}/{box_name}"), Some(g.align))
            }
            Kind::Group(g) => (me, Some(g.align)),
            _ => (me, None),
        };
        for c in e.children.iter().filter(|c| c.shown) {
            self.element(c, &kids_path, rect, kids_group, &mut inner);
        }
    }
}

/// One screen as a `.tscn` file. Sizes come from laying the screen out at
/// the reference size, so groups that fit their contents keep their size.
pub fn screen_tscn(doc: &UiDoc, screen: &Screen) -> String {
    let [rw, rh] = doc.scaling.reference;
    let view = Rect::new(0.0, 0.0, rw, rh);
    let laid = lay_out(screen, view, 1.0, &Estimate);
    let mut w = Writer {
        subs: Vec::new(),
        nodes: Vec::new(),
        laid: &laid,
    };
    let mut taken = HashSet::new();
    if screen.dim_behind {
        taken.insert("Dim".to_string());
    }
    for e in screen.elements.iter().filter(|e| e.shown) {
        w.element(e, ".", view, None, &mut taken);
    }
    let mut out = format!(
        "[gd_scene load_steps={} format=3]\n\n[ext_resource type=\"Script\" path=\"{SCRIPT_PATH}\" id=\"1_tf\"]\n\n",
        w.subs.len() + 2
    );
    for s in &w.subs {
        out.push_str(s);
        out.push('\n');
    }
    out.push_str(&format!(
        "[node name={} type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ngrow_horizontal = 2\ngrow_vertical = 2\nmouse_filter = 2\nscript = ExtResource(\"1_tf\")\n",
        string(&node_name(&screen.name, &mut HashSet::new()))
    ));
    if !screen.shown_at_start {
        out.push_str("visible = false\n");
    }
    if screen.pauses_game {
        // Keeps working while the game tree is paused.
        out.push_str("process_mode = 3\n");
    }
    if screen.dim_behind {
        out.push_str("\n[node name=\"Dim\" type=\"ColorRect\" parent=\".\"]\nlayout_mode = 1\nanchor_right = 1.0\nanchor_bottom = 1.0\ncolor = Color(0, 0, 0, 0.5)\n");
    }
    for n in &w.nodes {
        out.push('\n');
        out.push_str(n);
    }
    out
}

/// A file name for a screen, safe on every system.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "screen".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ready;

    fn doc() -> UiDoc {
        let mut d = UiDoc::default();
        for n in ready::NAMES {
            d.add_screen(ready::by_name(n).unwrap());
        }
        d
    }

    fn tscn(d: &UiDoc, name: &str) -> String {
        screen_tscn(d, &d.screens[d.screen_index(name).unwrap()])
    }

    #[test]
    fn hud_anchors_match_terraforge() {
        let d = doc();
        let t = tscn(&d, "HUD");
        assert!(t.starts_with("[gd_scene load_steps="));
        let score = t.split("[node name=\"Score\"").nth(1).unwrap();
        assert!(score.contains(
            "anchor_left = 0.0\nanchor_right = 0.0\noffset_left = 40.0\noffset_right = 460.0"
        ));
        assert!(score.contains("metadata/terraforge_text = \"Score: {Score}\""));
        assert!(score.contains("text = \"Score: 0\""));
        assert!(score.contains("outline_size"));
        // The health bar's right edge sits 40 px in from the right.
        let bar = t.split("[node name=\"Health bar\"").nth(1).unwrap();
        assert!(bar.starts_with(" type=\"ProgressBar\""));
        assert!(bar.contains(
            "anchor_left = 1.0\nanchor_right = 1.0\noffset_left = -400.0\noffset_right = -40.0"
        ));
    }

    #[test]
    fn groups_become_containers_with_their_children() {
        let d = doc();
        let t = tscn(&d, "Main menu");
        assert!(t.contains("[node name=\"Menu\" type=\"PanelContainer\" parent=\".\"]"));
        assert!(t.contains("[node name=\"Menu items\" type=\"VBoxContainer\" parent=\"Menu\"]"));
        assert!(t.contains("[node name=\"Play\" type=\"Button\" parent=\"Menu/Menu items\"]"));
        assert!(t.contains(
            "metadata/terraforge_actions = \"[{\\\"do\\\":\\\"hide_screen\\\",\\\"screen\\\":\\\"\\\"}]\""
        ));
        assert!(t.contains("process_mode = 3"));
        let count = t.matches("[sub_resource").count();
        assert!(t.contains(&format!("load_steps={}", count + 2)));
        // Each sub resource id is used.
        for i in 1..=count {
            assert!(t.contains(&format!("SubResource(\"StyleBoxFlat_{i}\")")));
        }
    }

    #[test]
    fn stretch_and_hidden_screens() {
        let d = doc();
        let t = tscn(&d, "Pause");
        assert!(t.contains("visible = false"));
        assert!(t.contains("[node name=\"Dim\" type=\"ColorRect\""));
        let menu = tscn(&d, "Main menu");
        let backdrop = menu.split("[node name=\"Backdrop\"").nth(1).unwrap();
        assert!(backdrop.contains(
            "anchor_left = 0.0\nanchor_right = 1.0\noffset_left = 0.0\noffset_right = 0.0"
        ));
        let settings = tscn(&d, "Settings");
        assert!(settings.contains("type=\"HSlider\""));
        assert!(settings.contains("metadata/terraforge_value = \"UiScale\""));
        assert!(settings.contains("parent=\"Menu/Menu items/Size row\""));
    }

    #[test]
    fn names_are_safe_and_unique() {
        let mut taken = HashSet::new();
        assert_eq!(node_name("a.b/c", &mut taken), "a_b_c");
        assert_eq!(node_name("a.b/c", &mut taken), "a_b_c2");
        assert_eq!(node_name("  ", &mut taken), "Element");
        assert_eq!(string("say \"hi\"\n"), "\"say \\\"hi\\\"\\n\"");
        assert_eq!(file_stem("Main menu!"), "Main_menu_");
        assert_eq!(shade([100, 100, 100, 255], 0.5), [178, 178, 178, 255]);
        assert_eq!(shade([100, 100, 100, 255], -0.5), [50, 50, 50, 255]);
        assert_eq!(num(-0.0), "0.0");
    }
}
