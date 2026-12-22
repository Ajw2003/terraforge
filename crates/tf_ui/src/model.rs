//! What a game's UI is made of: screens, and on each screen a tree of
//! elements. Everything here is saved in the scene file (`ui/screens.json`).
//!
//! Where an element sits is said one axis at a time, and the numbers always
//! mean what their names say: an axis either *sticks to* a point of its
//! parent (left, centre, right or any fraction) with a position and a size,
//! or *stretches* between two points with a gap at each end. Sizes and gaps
//! are in reference pixels (see [`crate::Scaling`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Rgba;

pub type ElementId = u64;

/// A screen's fixed id. Logic boxes and button actions keep it, so they
/// still point at the screen after it is renamed. Screens and elements take
/// ids from the same count, so no id means both.
pub type ScreenId = u64;

/// A game's whole UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiDoc {
    pub scaling: crate::Scaling,
    pub screens: Vec<Screen>,
    /// The next element id to hand out. Ids are never reused within a doc.
    pub next_id: ElementId,
}

impl Default for UiDoc {
    fn default() -> Self {
        Self {
            scaling: Default::default(),
            screens: Vec::new(),
            next_id: 1,
        }
    }
}

/// One screen: a menu, a HUD, a settings page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    /// Fixed for the screen's life; 0 in files from 0.9.0 and before, which
    /// [`UiDoc::repair`] numbers.
    pub id: ScreenId,
    pub name: String,
    /// Shown when play starts.
    pub shown_at_start: bool,
    /// The game waits while this screen is up, and keys move between its
    /// buttons. Screens that pause the game draw on top of the others.
    pub pauses_game: bool,
    /// Darkens the game behind the screen.
    pub dim_behind: bool,
    pub elements: Vec<Element>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Screen".into(),
            shown_at_start: false,
            pauses_game: false,
            dim_behind: false,
            elements: Vec::new(),
        }
    }
}

/// One thing on a screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub id: ElementId,
    pub name: String,
    pub shown: bool,
    pub place: Place,
    /// Inside a Row, Column or Grid: takes the spare room across and down.
    pub fill: [bool; 2],
    pub kind: Kind,
    /// Only panels and groups hold other elements.
    pub children: Vec<Element>,
}

impl Default for Element {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Element".into(),
            shown: true,
            place: Place::default(),
            fill: [false; 2],
            kind: Kind::Panel(Look::default()),
            children: Vec::new(),
        }
    }
}

/// Where an element sits in its parent, one axis at a time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// Across.
    pub x: Axis,
    /// Down.
    pub y: Axis,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            x: Axis::stick(0.5, 0.0, 200.0),
            y: Axis::stick(0.5, 0.0, 60.0),
        }
    }
}

impl Place {
    pub fn axis(&self, a: usize) -> &Axis {
        if a == 0 { &self.x } else { &self.y }
    }

    pub fn axis_mut(&mut self, a: usize) -> &mut Axis {
        if a == 0 { &mut self.x } else { &mut self.y }
    }

    /// Sticks to a point on both axes, centred on it, with this size.
    pub fn at(at: [f32; 2], pos: [f32; 2], size: [f32; 2]) -> Self {
        Self {
            x: Axis::stick(at[0], pos[0], size[0]),
            y: Axis::stick(at[1], pos[1], size[1]),
        }
    }

    /// Fills the whole parent, less a gap on every side.
    pub fn fill_parent(gap: f32) -> Self {
        Self {
            x: Axis::stretch(gap, gap),
            y: Axis::stretch(gap, gap),
        }
    }
}

/// One axis of a [`Place`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum Axis {
    /// Sticks to the point `at` of the parent (0 left or top, 0.5 the
    /// middle, 1 right or bottom). The element's own point `pivot` (same
    /// scale) sits `pos` pixels from there, and it is `size` pixels long.
    Stick {
        at: f32,
        pivot: f32,
        pos: f32,
        size: f32,
    },
    /// Stretches from the point `from` to the point `to` of the parent,
    /// with `start_gap` and `end_gap` pixels left at each end.
    Stretch {
        from: f32,
        to: f32,
        start_gap: f32,
        end_gap: f32,
    },
}

impl Default for Axis {
    fn default() -> Self {
        Self::stick(0.5, 0.0, 100.0)
    }
}

impl Axis {
    /// Sticks to `at`, with the element's matching point on it (a thing
    /// stuck to the right edge is measured from its own right edge).
    pub const fn stick(at: f32, pos: f32, size: f32) -> Self {
        Self::Stick {
            at,
            pivot: at,
            pos,
            size,
        }
    }

    /// Stretches across the whole parent with these gaps.
    pub const fn stretch(start_gap: f32, end_gap: f32) -> Self {
        Self::Stretch {
            from: 0.0,
            to: 1.0,
            start_gap,
            end_gap,
        }
    }

    pub fn is_stretch(&self) -> bool {
        matches!(self, Self::Stretch { .. })
    }

    /// The start and length in screen pixels, given the parent's.
    pub fn resolve(&self, parent: (f32, f32), scale: f32) -> (f32, f32) {
        let (ps, pl) = parent;
        match *self {
            Self::Stick {
                at,
                pivot,
                pos,
                size,
            } => {
                let len = (size * scale).max(0.0);
                (ps + at * pl + pos * scale - pivot * len, len)
            }
            Self::Stretch {
                from,
                to,
                start_gap,
                end_gap,
            } => {
                let a = ps + from * pl + start_gap * scale;
                let b = ps + to * pl - end_gap * scale;
                (a, (b - a).max(0.0))
            }
        }
    }

    /// Its own size in reference pixels, when it has one.
    pub fn size(&self) -> Option<f32> {
        match *self {
            Self::Stick { size, .. } => Some(size),
            Self::Stretch { .. } => None,
        }
    }

    /// The same kind of axis, changed so it lands on `rect` (screen pixels)
    /// in `parent`. Used after dragging, and when a preset is picked, so the
    /// element stays where it is on the screen being looked at.
    pub fn land_on(&self, rect: (f32, f32), parent: (f32, f32), scale: f32) -> Self {
        let s = scale.max(1e-4);
        let (ps, pl) = parent;
        let (start, len) = rect;
        match *self {
            Self::Stick { at, pivot, .. } => Self::Stick {
                at,
                pivot,
                pos: round((start + pivot * len - (ps + at * pl)) / s),
                size: round(len / s),
            },
            Self::Stretch { from, to, .. } => Self::Stretch {
                from,
                to,
                start_gap: round((start - (ps + from * pl)) / s),
                end_gap: round((ps + to * pl - (start + len)) / s),
            },
        }
    }
}

fn round(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

/// The one-click anchor choices, in the order the Inspector shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    AcrossTop,
    AcrossMiddle,
    AcrossBottom,
    DownLeft,
    DownMiddle,
    DownRight,
    Fill,
}

impl Preset {
    pub const ALL: [Preset; 16] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Middle,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
        Self::AcrossTop,
        Self::AcrossMiddle,
        Self::AcrossBottom,
        Self::DownLeft,
        Self::DownMiddle,
        Self::DownRight,
        Self::Fill,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::Top => "Top middle",
            Self::TopRight => "Top right",
            Self::Left => "Middle left",
            Self::Middle => "Middle",
            Self::Right => "Middle right",
            Self::BottomLeft => "Bottom left",
            Self::Bottom => "Bottom middle",
            Self::BottomRight => "Bottom right",
            Self::AcrossTop => "Across the top",
            Self::AcrossMiddle => "Across the middle",
            Self::AcrossBottom => "Across the bottom",
            Self::DownLeft => "Down the left",
            Self::DownMiddle => "Down the middle",
            Self::DownRight => "Down the right",
            Self::Fill => "Fill it all",
        }
    }

    /// What each axis does: `Some(at)` sticks there, `None` stretches.
    pub fn axes(self) -> [Option<f32>; 2] {
        use Preset::*;
        match self {
            TopLeft => [Some(0.0), Some(0.0)],
            Top => [Some(0.5), Some(0.0)],
            TopRight => [Some(1.0), Some(0.0)],
            Left => [Some(0.0), Some(0.5)],
            Middle => [Some(0.5), Some(0.5)],
            Right => [Some(1.0), Some(0.5)],
            BottomLeft => [Some(0.0), Some(1.0)],
            Bottom => [Some(0.5), Some(1.0)],
            BottomRight => [Some(1.0), Some(1.0)],
            AcrossTop => [None, Some(0.0)],
            AcrossMiddle => [None, Some(0.5)],
            AcrossBottom => [None, Some(1.0)],
            DownLeft => [Some(0.0), None],
            DownMiddle => [Some(0.5), None],
            DownRight => [Some(1.0), None],
            Fill => [None, None],
        }
    }

    /// The preset a place matches, if any.
    pub fn of(place: &Place) -> Option<Self> {
        let one = |a: &Axis| match *a {
            Axis::Stick { at, pivot, .. } if at == pivot => Some(Some(at)),
            Axis::Stretch { from, to, .. } if from == 0.0 && to == 1.0 => Some(None),
            _ => None,
        };
        let want = [one(&place.x)?, one(&place.y)?];
        Self::ALL.into_iter().find(|p| p.axes() == want)
    }

    /// The place this preset gives, landing on `rect` in `parent` (screen
    /// pixels), so the element does not jump.
    pub fn apply(self, rect: crate::Rect, parent: crate::Rect, scale: f32) -> Place {
        let mut place = Place::default();
        for (a, at) in self.axes().into_iter().enumerate() {
            let kind = match at {
                Some(at) => Axis::stick(at, 0.0, 0.0),
                None => Axis::stretch(0.0, 0.0),
            };
            *place.axis_mut(a) = kind.land_on(rect.axis(a), parent.axis(a), scale);
        }
        place
    }
}

/// Start, middle or end of a line or a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    #[default]
    Centre,
    End,
}

impl Align {
    pub const ALL: [Align; 3] = [Self::Start, Self::Centre, Self::End];

    pub fn frac(self) -> f32 {
        match self {
            Self::Start => 0.0,
            Self::Centre => 0.5,
            Self::End => 1.0,
        }
    }

    /// The words for this axis (0 across, 1 down).
    pub fn word(self, axis: usize) -> &'static str {
        match (self, axis) {
            (Self::Start, 0) => "Left",
            (Self::Centre, 0) => "Centre",
            (Self::End, 0) => "Right",
            (Self::Start, _) => "Top",
            (Self::Centre, _) => "Middle",
            (Self::End, _) => "Bottom",
        }
    }
}

/// A filled, rounded box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub fill: Rgba,
    /// Rounded corners, in reference pixels.
    pub corner: f32,
    /// Edge line width in reference pixels; 0 for none.
    pub border: f32,
    pub border_colour: Rgba,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            fill: [24, 28, 34, 220],
            corner: 12.0,
            border: 0.0,
            border_colour: [255, 255, 255, 60],
        }
    }
}

impl Look {
    pub const CLEAR: Look = Look {
        fill: [0, 0, 0, 0],
        corner: 0.0,
        border: 0.0,
        border_colour: [0, 0, 0, 0],
    };
}

/// What to do when text doesn't fit its box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "when_too_long", rename_all = "snake_case")]
pub enum Overflow {
    /// Go on to the next line.
    Wrap,
    /// Get smaller, but never below `smallest` pixels.
    Shrink { smallest: f32 },
    /// Stay on one line and end with "...".
    CutOff,
}

impl Default for Overflow {
    fn default() -> Self {
        Self::Shrink { smallest: 18.0 }
    }
}

impl Overflow {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Wrap => "Wrap",
            Self::Shrink { .. } => "Shrink to fit",
            Self::CutOff => "Cut off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    /// Size in reference pixels.
    pub size: f32,
    pub colour: Rgba,
    /// Across, then down.
    pub align: [Align; 2],
    pub overflow: Overflow,
    /// A dark edge around each letter, for text over the game.
    pub outline: bool,
    /// A soft dark copy just below and right.
    pub shadow: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 28.0,
            colour: [240, 242, 245, 255],
            align: [Align::Centre, Align::Centre],
            overflow: Overflow::default(),
            outline: false,
            shadow: false,
        }
    }
}

/// Words on the screen. `{Score}` shows the value named Score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextEl {
    pub text: String,
    pub style: TextStyle,
}

impl Default for TextEl {
    fn default() -> Self {
        Self {
            text: "Text".into(),
            style: TextStyle::default(),
        }
    }
}

/// What a button does when pressed, besides telling the Logic graph and C#.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Action {
    /// `screen` is the screen's name, kept in step with the screen
    /// `screen_id` points at (see [`UiDoc::follow_screen_ids`]); 0 is not
    /// linked yet, as in files from 0.9.0 and before.
    ShowScreen {
        screen: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        screen_id: ScreenId,
    },
    /// An empty name hides the screen the button is on.
    HideScreen {
        screen: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        screen_id: ScreenId,
    },
    SendMessage {
        message: String,
    },
    SetValue {
        value: String,
        to: f32,
    },
    StopPlay,
}

impl Action {
    pub const KINDS: [&'static str; 5] = [
        "Show screen",
        "Hide screen",
        "Send message",
        "Set a value",
        "Stop play",
    ];

    pub fn kind_index(&self) -> usize {
        match self {
            Self::ShowScreen { .. } => 0,
            Self::HideScreen { .. } => 1,
            Self::SendMessage { .. } => 2,
            Self::SetValue { .. } => 3,
            Self::StopPlay => 4,
        }
    }

    pub fn of_kind(i: usize) -> Self {
        match i {
            0 => Self::ShowScreen {
                screen: String::new(),
                screen_id: 0,
            },
            1 => Self::HideScreen {
                screen: String::new(),
                screen_id: 0,
            },
            2 => Self::SendMessage {
                message: String::new(),
            },
            3 => Self::SetValue {
                value: String::new(),
                to: 0.0,
            },
            _ => Self::StopPlay,
        }
    }

    /// One plain line, as the Inspector and the play strip show it.
    pub fn sentence(&self) -> String {
        match self {
            Self::ShowScreen { screen, .. } => format!("Show the {} screen", or_blank(screen)),
            Self::HideScreen { screen, .. } if screen.trim().is_empty() => {
                "Hide this screen".into()
            }
            Self::HideScreen { screen, .. } => format!("Hide the {} screen", screen.trim()),
            Self::SendMessage { message } => format!("Send the message {}", or_blank(message)),
            Self::SetValue { value, to } => format!("Set {} to {}", or_blank(value), num(*to)),
            Self::StopPlay => "Stop play".into(),
        }
    }
}

fn is_zero(id: &ScreenId) -> bool {
    *id == 0
}

fn or_blank(s: &str) -> &str {
    let s = s.trim();
    if s.is_empty() { "(no name yet)" } else { s }
}

fn num(v: f32) -> String {
    crate::text::number(v)
}

/// A button. Its name is what the Logic graph and C# hear when it is pressed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ButtonEl {
    pub text: String,
    pub style: TextStyle,
    /// Hover and press colours are worked out from this.
    pub look: Look,
    pub actions: Vec<Action>,
}

impl Default for ButtonEl {
    fn default() -> Self {
        Self {
            text: "Button".into(),
            style: TextStyle::default(),
            look: Look {
                fill: [70, 110, 160, 255],
                corner: 14.0,
                ..Look::default()
            },
            actions: Vec::new(),
        }
    }
}

/// A bar that fills with a value, such as health.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarEl {
    pub value: String,
    /// The value that fills the bar.
    pub max: f32,
    pub fill: Rgba,
    pub back: Look,
}

impl Default for BarEl {
    fn default() -> Self {
        Self {
            value: "Health".into(),
            max: 100.0,
            fill: [96, 186, 120, 255],
            back: Look {
                fill: [20, 24, 28, 200],
                corner: 8.0,
                ..Look::default()
            },
        }
    }
}

/// A slider the player drags to set a value, such as the menu size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SliderEl {
    pub value: String,
    pub min: f32,
    pub max: f32,
    /// Snaps to steps of this size; 0 for none.
    pub step: f32,
    /// The value before anything sets it.
    pub start: f32,
    pub fill: Rgba,
}

impl Default for SliderEl {
    fn default() -> Self {
        Self {
            value: "Volume".into(),
            min: 0.0,
            max: 1.0,
            step: 0.05,
            start: 1.0,
            fill: [111, 168, 220, 255],
        }
    }
}

/// A tick box the player turns on and off. The value is 1 for on, 0 for off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToggleEl {
    pub value: String,
    pub text: String,
    pub style: TextStyle,
    pub start_on: bool,
}

impl Default for ToggleEl {
    fn default() -> Self {
        Self {
            value: "Option".into(),
            text: "Option".into(),
            style: TextStyle {
                align: [Align::Start, Align::Centre],
                ..TextStyle::default()
            },
            start_on: false,
        }
    }
}

/// How a group lines up its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "arrange", rename_all = "snake_case")]
pub enum Arrange {
    /// Side by side, left to right.
    Row,
    /// One under the other, top to bottom.
    #[default]
    Column,
    /// In a grid with this many columns.
    Grid { columns: u32 },
}

impl Arrange {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Row => "Row",
            Self::Column => "Column",
            Self::Grid { .. } => "Grid",
        }
    }
}

/// A Row, Column or Grid that places its children for them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupEl {
    pub arrange: Arrange,
    /// Pixels between children.
    pub gap: f32,
    /// Pixels inside the edge.
    pub padding: f32,
    /// Where the children sit when there is room left, across then down.
    pub align: [Align; 2],
    /// The group takes the size of what is in it.
    pub fit_contents: bool,
    pub look: Look,
}

impl Default for GroupEl {
    fn default() -> Self {
        Self {
            arrange: Arrange::Column,
            gap: 16.0,
            padding: 0.0,
            align: [Align::Centre, Align::Centre],
            fit_contents: false,
            look: Look::CLEAR,
        }
    }
}

/// What an element is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    Panel(Look),
    Text(TextEl),
    Button(ButtonEl),
    Bar(BarEl),
    Slider(SliderEl),
    Toggle(ToggleEl),
    Group(GroupEl),
}

impl Kind {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Panel(_) => "Panel",
            Self::Text(_) => "Text",
            Self::Button(_) => "Button",
            Self::Bar(_) => "Bar",
            Self::Slider(_) => "Slider",
            Self::Toggle(_) => "Toggle",
            Self::Group(g) => g.arrange.word(),
        }
    }

    /// Can hold other elements.
    pub fn holds(&self) -> bool {
        matches!(self, Self::Panel(_) | Self::Group(_))
    }

    /// The player can press or drag it.
    pub fn interactive(&self) -> bool {
        matches!(self, Self::Button(_) | Self::Slider(_) | Self::Toggle(_))
    }

    /// Its filled box, if it has one.
    pub fn look(&self) -> Option<&Look> {
        match self {
            Self::Panel(l) => Some(l),
            Self::Button(b) => Some(&b.look),
            Self::Group(g) => Some(&g.look),
            Self::Bar(b) => Some(&b.back),
            _ => None,
        }
    }

    /// Its words and their style, if it has any.
    pub fn text(&self) -> Option<(&str, &TextStyle)> {
        match self {
            Self::Text(t) => Some((&t.text, &t.style)),
            Self::Button(b) => Some((&b.text, &b.style)),
            Self::Toggle(t) => Some((&t.text, &t.style)),
            _ => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<(&mut String, &mut TextStyle)> {
        match self {
            Self::Text(t) => Some((&mut t.text, &mut t.style)),
            Self::Button(b) => Some((&mut b.text, &mut b.style)),
            Self::Toggle(t) => Some((&mut t.text, &mut t.style)),
            _ => None,
        }
    }

    /// The value it shows or sets, if any.
    pub fn value(&self) -> Option<&str> {
        match self {
            Self::Bar(b) => Some(&b.value),
            Self::Slider(s) => Some(&s.value),
            Self::Toggle(t) => Some(&t.value),
            _ => None,
        }
    }
}

impl Element {
    pub fn new(name: impl Into<String>, kind: Kind, place: Place) -> Self {
        Self {
            name: name.into(),
            kind,
            place,
            ..Self::default()
        }
    }

    pub fn with(mut self, children: Vec<Element>) -> Self {
        self.children = children;
        self
    }

    pub fn filling(mut self, x: bool, y: bool) -> Self {
        self.fill = [x, y];
        self
    }

    /// This element and everything inside it, parents first.
    pub fn walk<'a>(&'a self, out: &mut Vec<&'a Element>) {
        out.push(self);
        for c in &self.children {
            c.walk(out);
        }
    }

    pub fn find(&self, id: ElementId) -> Option<&Element> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    pub fn find_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }
}

/// Every element of a list, parents first.
pub fn walk(list: &[Element]) -> Vec<&Element> {
    let mut out = Vec::new();
    for e in list {
        e.walk(&mut out);
    }
    out
}

/// Where an element is: the path of child indices from the screen's list.
pub fn path_of(list: &[Element], id: ElementId) -> Option<Vec<usize>> {
    for (i, e) in list.iter().enumerate() {
        if e.id == id {
            return Some(vec![i]);
        }
        if let Some(mut p) = path_of(&e.children, id) {
            p.insert(0, i);
            return Some(p);
        }
    }
    None
}

/// The list that holds the element at `path`, and its index in it.
pub fn list_at<'a>(
    list: &'a mut Vec<Element>,
    path: &[usize],
) -> Option<(&'a mut Vec<Element>, usize)> {
    let (&last, rest) = path.split_last()?;
    let mut cur = list;
    for &i in rest {
        cur = &mut cur.get_mut(i)?.children;
    }
    (last < cur.len()).then_some((cur, last))
}

impl Screen {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn find(&self, id: ElementId) -> Option<&Element> {
        self.elements.iter().find_map(|e| e.find(id))
    }

    pub fn find_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        self.elements.iter_mut().find_map(|e| e.find_mut(id))
    }

    /// The element that holds `id`, if it isn't at the top.
    pub fn parent_of(&self, id: ElementId) -> Option<&Element> {
        let path = path_of(&self.elements, id)?;
        if path.len() < 2 {
            return None;
        }
        let mut e = &self.elements[path[0]];
        for &i in &path[1..path.len() - 1] {
            e = &e.children[i];
        }
        Some(e)
    }

    /// Takes an element (with what is inside it) out of the screen.
    pub fn remove(&mut self, id: ElementId) -> Option<Element> {
        let path = path_of(&self.elements, id)?;
        let (list, i) = list_at(&mut self.elements, &path)?;
        Some(list.remove(i))
    }

    pub fn has_interactive(&self) -> bool {
        walk(&self.elements)
            .iter()
            .any(|e| e.shown && e.kind.interactive())
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// One reference to a screen, kept in step with `screens` (id and name).
/// True when it changed.
fn follow(screens: &[(ScreenId, String)], name: &mut String, id: &mut ScreenId) -> bool {
    if *id != 0 {
        match screens.iter().find(|(i, _)| i == id) {
            Some((_, now)) if now != name => {
                *name = now.clone();
                true
            }
            Some(_) => false,
            None => {
                *id = 0;
                true
            }
        }
    } else if name.trim().is_empty() {
        false
    } else if let Some((i, now)) = screens.iter().find(|(_, n)| same(n, name)) {
        *id = *i;
        *name = now.clone();
        true
    } else {
        false
    }
}

fn walk_mut(list: &mut [Element], f: &mut impl FnMut(&mut Element)) {
    for e in list {
        f(e);
        walk_mut(&mut e.children, f);
    }
}

impl UiDoc {
    /// A fresh element id.
    pub fn new_id(&mut self) -> ElementId {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// The screen with this name (case and spaces at the ends don't matter).
    pub fn screen_index(&self, name: &str) -> Option<usize> {
        self.screens.iter().position(|s| same(&s.name, name))
    }

    /// The screen with this fixed id.
    pub fn screen_by_id(&self, id: ScreenId) -> Option<usize> {
        if id == 0 {
            return None;
        }
        self.screens.iter().position(|s| s.id == id)
    }

    /// Keep every button's Show screen and Hide screen action pointing at
    /// its screen: a linked action takes its screen's name now, so renaming
    /// a screen never breaks a button; an action whose screen was deleted
    /// lets go of it and keeps the name; and an action not linked yet (from
    /// an older file, or a ready-made screen) links to the screen with its
    /// name. True when anything changed.
    pub fn follow_screen_ids(&mut self) -> bool {
        let names: Vec<(ScreenId, String)> = self
            .screens
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect();
        let mut changed = false;
        for s in &mut self.screens {
            walk_mut(&mut s.elements, &mut |e| {
                let Kind::Button(b) = &mut e.kind else { return };
                for a in &mut b.actions {
                    let (Action::ShowScreen { screen, screen_id }
                    | Action::HideScreen { screen, screen_id }) = a
                    else {
                        continue;
                    };
                    changed |= follow(&names, screen, screen_id);
                }
            });
        }
        changed
    }

    /// The screen and element with this id.
    pub fn find(&self, id: ElementId) -> Option<(usize, &Element)> {
        self.screens
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.find(id).map(|e| (i, e)))
    }

    pub fn find_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        self.screens.iter_mut().find_map(|s| s.find_mut(id))
    }

    /// A name no screen has yet: `base`, then `base 2`, `base 3`...
    pub fn free_screen_name(&self, base: &str) -> String {
        let base = if base.trim().is_empty() {
            "Screen"
        } else {
            base.trim()
        };
        if self.screen_index(base).is_none() {
            return base.into();
        }
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|n| self.screen_index(n).is_none())
            .unwrap_or_default()
    }

    /// Gives every element in `e` a fresh id, so pasted and ready-made
    /// elements never share ids.
    pub fn renumber(&mut self, e: &mut Element) {
        e.id = self.new_id();
        for c in &mut e.children {
            self.renumber(c);
        }
    }

    /// Adds a screen with fresh ids and a free name. Returns its index.
    pub fn add_screen(&mut self, mut s: Screen) -> usize {
        s.id = self.new_id();
        s.name = self.free_screen_name(&s.name);
        for e in &mut s.elements {
            self.renumber(e);
        }
        self.screens.push(s);
        self.screens.len() - 1
    }

    /// Fixes what a hand-edited or older file could get wrong: ids that
    /// repeat or are zero, and `next_id` behind the ids in use. Screens from
    /// 0.9.0 and before have no id and get one here, and button actions link to
    /// the screens they name.
    pub fn repair(&mut self) {
        let mut seen = BTreeSet::new();
        let mut max = 0;
        let mut redo = false;
        for s in &self.screens {
            max = max.max(s.id);
            for e in walk(&s.elements) {
                if e.id == 0 || !seen.insert(e.id) {
                    redo = true;
                }
                max = max.max(e.id);
            }
        }
        self.next_id = self.next_id.max(max + 1);
        if redo {
            let mut screens = std::mem::take(&mut self.screens);
            for s in &mut screens {
                for e in &mut s.elements {
                    self.renumber(e);
                }
            }
            self.screens = screens;
        }
        // Screen ids: one each, never an element's.
        let elements: BTreeSet<ElementId> = self
            .screens
            .iter()
            .flat_map(|s| walk(&s.elements))
            .map(|e| e.id)
            .collect();
        let mut taken = BTreeSet::new();
        for i in 0..self.screens.len() {
            let id = self.screens[i].id;
            if id == 0 || elements.contains(&id) || !taken.insert(id) {
                let id = self.new_id();
                taken.insert(id);
                self.screens[i].id = id;
            }
        }
        self.follow_screen_ids();
    }

    /// Every button's name, on every screen.
    pub fn button_names(&self) -> BTreeSet<String> {
        self.screens
            .iter()
            .flat_map(|s| walk(&s.elements))
            .filter(|e| matches!(e.kind, Kind::Button(_)))
            .map(|e| e.name.trim().to_owned())
            .collect()
    }

    /// Every value a fill-in, bar, slider, toggle or Set a value action
    /// names.
    pub fn values_used(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for s in &self.screens {
            for e in walk(&s.elements) {
                if let Some((t, _)) = e.kind.text() {
                    out.extend(crate::text::names(t));
                }
                if let Kind::Button(b) = &e.kind {
                    for a in &b.actions {
                        if let Action::SetValue { value, .. } = a
                            && !value.trim().is_empty()
                        {
                            out.insert(value.trim().to_owned());
                        }
                    }
                }
                if let Some(v) = e.kind.value()
                    && !v.trim().is_empty()
                {
                    out.insert(v.trim().to_owned());
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    #[test]
    fn stick_measures_from_its_own_matching_point() {
        let parent = (0.0, 1920.0);
        // Left: the left edge sits 40 px in.
        assert_eq!(
            Axis::stick(0.0, 40.0, 200.0).resolve(parent, 1.0),
            (40.0, 200.0)
        );
        // Right: the right edge sits 40 px in from the right.
        assert_eq!(
            Axis::stick(1.0, -40.0, 200.0).resolve(parent, 1.0),
            (1680.0, 200.0)
        );
        // Centre.
        assert_eq!(
            Axis::stick(0.5, 0.0, 200.0).resolve(parent, 1.0),
            (860.0, 200.0)
        );
        // Scaled by two: positions and sizes both grow.
        assert_eq!(
            Axis::stick(0.0, 40.0, 200.0).resolve((0.0, 3840.0), 2.0),
            (80.0, 400.0)
        );
    }

    #[test]
    fn stretch_keeps_its_gaps() {
        let a = Axis::stretch(20.0, 30.0);
        assert_eq!(a.resolve((100.0, 1000.0), 1.0), (120.0, 950.0));
        assert_eq!(a.resolve((0.0, 40.0), 1.0), (20.0, 0.0));
        let half = Axis::Stretch {
            from: 0.5,
            to: 1.0,
            start_gap: 0.0,
            end_gap: 0.0,
        };
        assert_eq!(half.resolve((0.0, 1000.0), 1.0), (500.0, 500.0));
    }

    #[test]
    fn land_on_keeps_the_element_where_it_is() {
        let parent = (0.0, 1920.0);
        for a in [
            Axis::stick(0.0, 0.0, 0.0),
            Axis::stick(0.5, 0.0, 0.0),
            Axis::stick(1.0, 0.0, 0.0),
            Axis::stretch(0.0, 0.0),
        ] {
            let landed = a.land_on((300.0, 250.0), parent, 1.5);
            let (s, l) = landed.resolve(parent, 1.5);
            assert!(
                (s - 300.0).abs() < 0.2 && (l - 250.0).abs() < 0.2,
                "{a:?}: {s} {l}"
            );
        }
    }

    #[test]
    fn presets_land_and_are_recognised() {
        let parent = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let rect = Rect::new(40.0, 30.0, 300.0, 80.0);
        for p in Preset::ALL {
            let place = p.apply(rect, parent, 1.0);
            assert_eq!(Preset::of(&place), Some(p));
            let x = place.x.resolve(parent.axis(0), 1.0);
            let y = place.y.resolve(parent.axis(1), 1.0);
            assert!(
                (x.0 - 40.0).abs() < 0.2 && (y.1 - 80.0).abs() < 0.2,
                "{p:?}"
            );
        }
    }

    #[test]
    fn screens_get_free_names_and_fresh_ids() {
        let mut doc = UiDoc::default();
        let mut s = Screen::new("Pause");
        s.elements.push(
            Element::new("Box", Kind::Panel(Look::default()), Place::default())
                .with(vec![Element::default()]),
        );
        doc.add_screen(s.clone());
        doc.add_screen(s);
        assert_eq!(doc.screens[1].name, "Pause 2");
        let ids: BTreeSet<_> = doc
            .screens
            .iter()
            .flat_map(|s| walk(&s.elements))
            .map(|e| e.id)
            .collect();
        assert_eq!(ids.len(), 4);
        assert!(!ids.contains(&0));
    }

    #[test]
    fn repair_mends_repeated_ids() {
        let mut doc = UiDoc::default();
        let mut s = Screen::new("A");
        s.elements = vec![Element::default(), Element::default()];
        doc.screens.push(s);
        doc.repair();
        let ids: Vec<_> = walk(&doc.screens[0].elements)
            .iter()
            .map(|e| e.id)
            .collect();
        assert_ne!(ids[0], ids[1]);
        assert!(doc.next_id > ids[0].max(ids[1]));
    }

    #[test]
    fn remove_and_parents() {
        let mut s = Screen::new("A");
        let inner = Element {
            id: 2,
            ..Element::default()
        };
        let outer = Element {
            id: 1,
            ..Element::default()
        }
        .with(vec![inner]);
        s.elements.push(outer);
        assert_eq!(s.parent_of(2).map(|e| e.id), Some(1));
        assert_eq!(s.parent_of(1), None);
        assert_eq!(s.remove(2).map(|e| e.id), Some(2));
        assert!(s.find(2).is_none());
    }

    #[test]
    fn old_and_partial_files_open() {
        let doc: UiDoc = serde_json::from_str(r#"{"screens":[{"name":"HUD","elements":[{"id":3,"kind":{"kind":"text","text":"Hi"}}]}]}"#).unwrap();
        let e = &doc.screens[0].elements[0];
        assert!(e.shown);
        assert!(matches!(&e.kind, Kind::Text(t) if t.text == "Hi" && t.style.size == 28.0));
        let back: UiDoc = serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(back, doc);
    }

    #[test]
    fn action_sentences() {
        assert_eq!(
            Action::HideScreen {
                screen: " ".into(),
                screen_id: 0
            }
            .sentence(),
            "Hide this screen"
        );
        assert_eq!(
            Action::SetValue {
                value: "Lives".into(),
                to: 3.0
            }
            .sentence(),
            "Set Lives to 3"
        );
        for i in 0..Action::KINDS.len() {
            assert_eq!(Action::of_kind(i).kind_index(), i);
        }
    }

    #[test]
    fn a_set_a_value_action_counts_as_a_value_used() {
        let mut s = crate::ready::message("Shop", "Shop");
        s.elements.push(Element::new(
            "Reset",
            Kind::Button(ButtonEl {
                actions: vec![Action::SetValue {
                    value: " Lives ".into(),
                    to: 3.0,
                }],
                ..ButtonEl::default()
            }),
            Place::default(),
        ));
        let doc = UiDoc {
            screens: vec![s],
            ..UiDoc::default()
        };
        assert!(doc.values_used().contains("Lives"));
    }

    #[test]
    fn screens_from_older_files_get_ids_and_buttons_follow_a_rename() {
        // A 0.9.0 file: screens with no id, and the Main menu's Settings
        // button naming the Settings screen in other case.
        let mut old = UiDoc {
            screens: vec![crate::ready::main_menu(), crate::ready::settings()],
            next_id: 50,
            ..UiDoc::default()
        };
        fn settings(d: &mut UiDoc) -> &mut Action {
            let Some(Element {
                kind: Kind::Button(b),
                ..
            }) = walk_mut_find(&mut d.screens[0].elements, "Settings")
            else {
                unreachable!()
            };
            &mut b.actions[0]
        }
        if let Action::ShowScreen { screen, .. } = settings(&mut old) {
            *screen = "SETTINGS".into();
        }
        let mut json = serde_json::to_value(&old).unwrap();
        for s in json["screens"].as_array_mut().unwrap() {
            s.as_object_mut().unwrap().remove("id");
        }
        assert!(!json.to_string().contains("screen_id"));
        let mut d: UiDoc = serde_json::from_value(json).unwrap();
        d.repair();
        let ids: Vec<ScreenId> = d.screens.iter().map(|s| s.id).collect();
        assert!(
            ids.iter().all(|i| *i >= 50),
            "never an element's id: {ids:?}"
        );
        assert_ne!(ids[0], ids[1]);
        assert_eq!(
            settings(&mut d).clone(),
            Action::ShowScreen {
                screen: "Settings".into(),
                screen_id: ids[1]
            },
            "links by name, and takes the screen's own spelling"
        );
        d.screens[1].name = "Options".into();
        assert!(d.follow_screen_ids());
        assert!(
            matches!(settings(&mut d), Action::ShowScreen { screen, .. } if screen == "Options")
        );
        assert!(!d.follow_screen_ids());
        // Saved and read back, the link stays.
        let mut back: UiDoc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(settings(&mut back).clone(), settings(&mut d).clone());
    }

    fn walk_mut_find<'a>(list: &'a mut [Element], name: &str) -> Option<&'a mut Element> {
        for e in list {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = walk_mut_find(&mut e.children, name) {
                return Some(f);
            }
        }
        None
    }

    #[test]
    fn an_added_screen_gets_its_own_id() {
        let mut d = UiDoc::default();
        let a = d.add_screen(crate::ready::pause());
        let b = d.add_screen(crate::ready::pause());
        assert_ne!(d.screens[a].id, 0);
        assert_ne!(d.screens[a].id, d.screens[b].id);
        assert_eq!(d.screen_by_id(d.screens[b].id), Some(b));
    }
}
