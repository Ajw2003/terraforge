//! On-screen handles for Move, Turn and Resize: arrows move, rings turn,
//! small squares resize. This file holds their maths, hit testing and
//! drawing, and knows nothing about models or bones: callers pass a pivot,
//! an orientation and which handles they allow, and get back a `Change`.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use tf_core::FlyCamera;
use tf_core::glam::{Mat4, Quat, Vec2, Vec3};

/// egui points from the centre to an arrow tip. egui points already grow
/// with the UI scale, so no extra factor (decision P1).
pub const SIZE: f32 = 90.0;
/// egui points.
pub const HIT_RADIUS: f32 = 8.0;
/// Arrow shafts.
pub const SHAFT_WIDTH: f32 = 2.0;
pub const RING_WIDTH: f32 = 1.5;
/// An arrow pointing within this angle of the camera falls back to the
/// screen-projected move.
pub const FACING_LIMIT_DEG: f32 = 10.0;
/// Metres.
pub const SNAP_MOVE: f32 = 0.1;
pub const SNAP_TURN_DEG: f32 = 15.0;
/// 10 %.
pub const SNAP_RESIZE: f32 = 0.1;

/// The view ring sits outside the axis rings.
const VIEW_RING_RADIUS: f32 = SIZE + 20.0;
/// Shafts start this share of the way out, leaving the centre clear.
const SHAFT_START: f32 = 0.1;
const RING_POINTS: usize = 64;
const CENTRE_DOT_RADIUS: f32 = 4.0;
const SQUARE_SIZE: f32 = 8.0;
const ARROW_HEAD_LENGTH: f32 = 10.0;
const ARROW_HEAD_WIDTH: f32 = 4.0;
/// The plane squares sit between these shares of the arrow length.
const PLANE_NEAR: f32 = 0.2;
const PLANE_FAR: f32 = 0.4;
/// Inside this share of the ring size, the Turn tool turns freely.
const FREE_TURN_SHARE: f32 = 0.85;
/// A handle under the mouse or in use: yellow, as in Unity.
pub const HOT: Color32 = Color32::from_rgb(255, 214, 10);
/// While Shift is held a drag goes this share as far as the mouse.
pub const FINE: f32 = 0.1;

/// Turns world points into screen points for one frame.
pub struct Screen {
    pub view_proj: Mat4,
    pub rect: Rect,
    pub camera: Vec3,
}

impl Screen {
    pub fn project(&self, p: Vec3) -> Option<Pos2> {
        let c = self.view_proj * p.extend(1.0);
        if c.w <= 1e-5 {
            return None;
        }
        let n = c.truncate() / c.w;
        if n.z < 0.0 || n.z > 1.0 {
            return None;
        }
        Some(Pos2::new(
            self.rect.min.x + (n.x + 1.0) * 0.5 * self.rect.width(),
            self.rect.min.y + (1.0 - n.y) * 0.5 * self.rect.height(),
        ))
    }

    /// World metres per screen point at a distance from the camera.
    pub fn metres_per_point(&self, at: Vec3, fov_y: f32) -> f32 {
        let d = (at - self.camera).length().max(0.01);
        2.0 * d * (fov_y * 0.5).tan() / self.rect.height().max(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis3 {
    X,
    Y,
    Z,
}

impl Axis3 {
    pub const ALL: [Axis3; 3] = [Axis3::X, Axis3::Y, Axis3::Z];

    pub fn unit(self) -> Vec3 {
        match self {
            Axis3::X => Vec3::X,
            Axis3::Y => Vec3::Y,
            Axis3::Z => Vec3::Z,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Axis3::X => "X",
            Axis3::Y => "Y",
            Axis3::Z => "Z",
        }
    }

    /// The other two axes, in order.
    pub fn others(self) -> [Axis3; 2] {
        match self {
            Axis3::X => [Axis3::Y, Axis3::Z],
            Axis3::Y => [Axis3::X, Axis3::Z],
            Axis3::Z => [Axis3::X, Axis3::Y],
        }
    }

    fn index(self) -> usize {
        match self {
            Axis3::X => 0,
            Axis3::Y => 1,
            Axis3::Z => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    MoveAxis(Axis3),
    /// The small square that moves on the flat plane across this axis.
    MovePlane(Axis3),
    MoveFree,
    TurnAxis(Axis3),
    TurnView,
    /// Inside the rings: turn freely, like rolling a ball.
    TurnFree,
    ResizeAxis(Axis3),
    /// Resize along the two axes other than this one. Only from Shift+X,
    /// Shift+Y or Shift+Z during a resize; it has no handle of its own.
    ResizePlane(Axis3),
    ResizeAll,
}

impl Handle {
    pub fn name(self) -> String {
        match self {
            Handle::MoveAxis(a) => format!("Move along {}", a.label()),
            Handle::MovePlane(a) => {
                let [u, v] = a.others();
                format!("Move flat on {} and {}", u.label(), v.label())
            }
            Handle::MoveFree => "Move on the view plane".into(),
            Handle::TurnAxis(a) => format!("Turn around {}", a.label()),
            Handle::TurnView => "Turn around the view".into(),
            Handle::TurnFree => "Turn freely".into(),
            Handle::ResizeAxis(a) => format!("Resize along {}", a.label()),
            Handle::ResizePlane(a) => {
                let [u, v] = a.others();
                format!("Resize along {} and {}", u.label(), v.label())
            }
            Handle::ResizeAll => "Resize evenly".into(),
        }
    }

    /// Whether this handle moves, turns or resizes.
    pub fn kind(self) -> Kind {
        match self {
            Handle::MoveAxis(_) | Handle::MovePlane(_) | Handle::MoveFree => Kind::Move,
            Handle::TurnAxis(_) | Handle::TurnView | Handle::TurnFree => Kind::Turn,
            Handle::ResizeAxis(_) | Handle::ResizePlane(_) | Handle::ResizeAll => Kind::Resize,
        }
    }

    /// The axis the handle works along or around, for the guide line.
    fn axis(self) -> Option<Axis3> {
        match self {
            Handle::MoveAxis(a) | Handle::TurnAxis(a) | Handle::ResizeAxis(a) => Some(a),
            _ => None,
        }
    }

    /// The axis whose colour the handle wears: a plane square takes the
    /// colour of the axis it stands across, as in Blender and Unity.
    fn colour_axis(self) -> Option<Axis3> {
        match self {
            Handle::MovePlane(a) | Handle::ResizePlane(a) => Some(a),
            h => h.axis(),
        }
    }

    /// Which handle wins when several are under the mouse: lower first.
    fn priority(self) -> u8 {
        match self {
            Handle::MoveFree | Handle::ResizeAll => 0,
            Handle::MoveAxis(_) | Handle::ResizeAxis(_) => 1,
            Handle::MovePlane(_) | Handle::ResizePlane(_) => 2,
            Handle::TurnAxis(_) | Handle::TurnView => 3,
            Handle::TurnFree => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    #[default]
    World,
    Local,
}

impl Space {
    pub fn label(self) -> &'static str {
        match self {
            Space::World => "World",
            Space::Local => "Local",
        }
    }

    /// X swaps them, as in Eden's plugin.
    pub fn other(self) -> Space {
        match self {
            Space::World => Space::Local,
            Space::Local => Space::World,
        }
    }
}

/// Where the handles sit when more than one thing is picked: Z swaps them,
/// as Unity's Pivot / Center button does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandlePlace {
    /// The middle of everything picked.
    #[default]
    Middle,
    /// The origin of the thing picked last.
    Origin,
}

impl HandlePlace {
    pub fn label(self) -> &'static str {
        match self {
            HandlePlace::Middle => "Middle",
            HandlePlace::Origin => "Origin",
        }
    }

    pub fn other(self) -> HandlePlace {
        match self {
            HandlePlace::Middle => HandlePlace::Origin,
            HandlePlace::Origin => HandlePlace::Middle,
        }
    }
}

/// Which handles to draw and hit. Built by the caller from the tool and the picked things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    pub move_axes: bool,
    /// The small squares between two arrows.
    pub move_planes: bool,
    pub move_free: bool,
    pub turn_axes: [bool; 3],
    pub turn_view: bool,
    /// Inside the rings turns freely. Only the Turn tool shows it.
    pub turn_free: bool,
    pub resize_axes: bool,
    pub resize_all: bool,
}

impl Allowed {
    /// Every handle of both, for the Move, turn and resize tool.
    pub fn with(self, other: Allowed) -> Allowed {
        Allowed {
            move_axes: self.move_axes || other.move_axes,
            move_planes: self.move_planes || other.move_planes,
            move_free: self.move_free || other.move_free,
            turn_axes: [0, 1, 2].map(|i| self.turn_axes[i] || other.turn_axes[i]),
            turn_view: self.turn_view || other.turn_view,
            turn_free: self.turn_free || other.turn_free,
            resize_axes: self.resize_axes || other.resize_axes,
            resize_all: self.resize_all || other.resize_all,
        }
    }

    fn handles(&self) -> Vec<Handle> {
        let mut out = Vec::new();
        if self.move_free {
            out.push(Handle::MoveFree);
        }
        if self.resize_all {
            out.push(Handle::ResizeAll);
        }
        for a in Axis3::ALL {
            if self.move_axes {
                out.push(Handle::MoveAxis(a));
            }
            if self.move_planes {
                out.push(Handle::MovePlane(a));
            }
            if self.resize_axes {
                out.push(Handle::ResizeAxis(a));
            }
            if self.turn_axes[a.index()] {
                out.push(Handle::TurnAxis(a));
            }
        }
        if self.turn_view {
            out.push(Handle::TurnView);
        }
        if self.turn_free {
            out.push(Handle::TurnFree);
        }
        out
    }
}

/// Where the gizmo is this frame and what it may show.
pub struct View<'a> {
    pub screen: &'a Screen,
    pub camera: &'a FlyCamera,
    pub aspect: f32,
    pub pivot: Vec3,
    /// IDENTITY in World space.
    pub orientation: Quat,
    pub allowed: Allowed,
}

impl View<'_> {
    /// Arrow length in metres, so it is `SIZE` points on screen.
    fn length(&self) -> f32 {
        SIZE * self.screen.metres_per_point(self.pivot, self.camera.fov_y)
    }

    fn world_axis(&self, a: Axis3) -> Vec3 {
        (self.orientation * a.unit()).normalize()
    }

    fn ray(&self, at: Pos2) -> (Vec3, Vec3) {
        ray(self.screen, self.camera, self.aspect, at)
    }

    /// The handle's shape on screen, or None when it can't be seen.
    fn shape(&self, handle: Handle) -> Option<Shape> {
        let c = self.screen.project(self.pivot)?;
        let len = self.length();
        let shape = match handle {
            Handle::MoveFree | Handle::ResizeAll => Shape::Point(c),
            Handle::MoveAxis(a) => {
                let w = self.world_axis(a);
                Shape::Segment(
                    self.screen.project(self.pivot + w * len * SHAFT_START)?,
                    self.screen.project(self.pivot + w * len)?,
                )
            }
            Handle::ResizeAxis(a) => {
                Shape::Point(self.screen.project(self.pivot + self.world_axis(a) * len)?)
            }
            Handle::TurnAxis(a) => {
                let w = self.world_axis(a);
                let side = w.any_orthonormal_vector();
                let other = w.cross(side);
                let points = (0..RING_POINTS)
                    .map(|i| {
                        let t = i as f32 / RING_POINTS as f32 * std::f32::consts::TAU;
                        let p = self.pivot + (side * t.cos() + other * t.sin()) * len;
                        self.screen.project(p)
                    })
                    .collect();
                Shape::Ring(points)
            }
            Handle::TurnView => Shape::Circle(c, VIEW_RING_RADIUS),
            Handle::TurnFree => Shape::Disc(c, SIZE * FREE_TURN_SHARE),
            Handle::MovePlane(a) => {
                let [u, v] = a.others().map(|o| self.world_axis(o) * len);
                let corner = |s: f32, t: f32| self.screen.project(self.pivot + u * s + v * t);
                let (n, f) = (PLANE_NEAR, PLANE_FAR);
                Shape::Quad([corner(n, n)?, corner(f, n)?, corner(f, f)?, corner(n, f)?])
            }
            // No handle of its own: only Shift+X, Y or Z picks it.
            Handle::ResizePlane(_) => return None,
        };
        Some(shape)
    }
}

/// A handle as drawn on screen, for hit testing and drawing.
enum Shape {
    Point(Pos2),
    Segment(Pos2, Pos2),
    /// A closed polyline; a point behind the camera is None.
    Ring(Vec<Option<Pos2>>),
    Circle(Pos2, f32),
    /// A filled circle: anywhere inside it hits.
    Disc(Pos2, f32),
    /// A filled four-sided square, as seen on screen.
    Quad([Pos2; 4]),
}

impl Shape {
    fn distance(&self, at: Pos2) -> f32 {
        match self {
            Shape::Point(p) => p.distance(at),
            Shape::Segment(a, b) => seg_dist(at, *a, *b),
            Shape::Ring(points) => ring_segments(points)
                .map(|(a, b)| seg_dist(at, a, b))
                .fold(f32::INFINITY, f32::min),
            Shape::Circle(c, r) => (c.distance(at) - r).abs(),
            Shape::Disc(c, r) => (c.distance(at) - r).max(0.0),
            Shape::Quad(q) => {
                if inside(q, at) {
                    0.0
                } else {
                    (0..4)
                        .map(|i| seg_dist(at, q[i], q[(i + 1) % 4]))
                        .fold(f32::INFINITY, f32::min)
                }
            }
        }
    }
}

/// Whether `p` is inside the convex four-sided `q`, either way round.
fn inside(q: &[Pos2; 4], p: Pos2) -> bool {
    let sides: Vec<f32> = (0..4)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            (b - a).x * (p - a).y - (b - a).y * (p - a).x
        })
        .collect();
    sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0)
}

fn ring_segments(points: &[Option<Pos2>]) -> impl Iterator<Item = (Pos2, Pos2)> + '_ {
    let n = points.len();
    (0..n).filter_map(move |i| Some((points[i]?, points[(i + 1) % n]?)))
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

fn ray(screen: &Screen, camera: &FlyCamera, aspect: f32, at: Pos2) -> (Vec3, Vec3) {
    let rect = screen.rect;
    let uv = Vec2::new(
        (at.x - rect.min.x) / rect.width(),
        (at.y - rect.min.y) / rect.height(),
    );
    let r = camera.screen_ray(uv, aspect);
    (r.origin, r.dir)
}

/// Where a ray meets a plane, or None when it runs alongside it.
fn ray_plane(o: Vec3, d: Vec3, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let denom = d.dot(normal);
    if denom.abs() < 1e-6 {
        return None;
    }
    Some(o + d * ((point - o).dot(normal) / denom))
}

/// How far along the line `p + s*w` (w unit) the point nearest the ray is.
fn line_ray_param(p: Vec3, w: Vec3, o: Vec3, d: Vec3) -> Option<f32> {
    let r = p - o;
    let b = w.dot(d);
    let c = d.dot(d);
    let denom = w.dot(w) * c - b * b;
    if denom.abs() < 1e-9 {
        return None;
    }
    Some((b * d.dot(r) - c * w.dot(r)) / denom)
}

fn round_to(v: f32, step: f32) -> f32 {
    (v / step).round() * step
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragStart {
    pub handle: Handle,
    pub pivot: Vec3,
    pub orientation: Quat,
    pub at: Pos2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// World offset.
    Move(Vec3),
    /// World unit axis, radians.
    Turn { axis: Vec3, angle: f32 },
    /// Factor per gizmo axis.
    Resize { orientation: Quat, factor: Vec3 },
}

/// Which of today's drag-anywhere tools a drag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Move,
    Turn,
    Resize,
}

/// Everything the app keeps about the gizmo between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GizmoState {
    pub space: Space,
    pub place: HandlePlace,
    pub hovered: Option<Handle>,
    /// While a drag runs: the point the drag maths follows, and where the
    /// mouse really was last frame. They part while Shift is held.
    pub steer: Option<(Pos2, Pos2)>,
}

impl GizmoState {
    /// Start following a drag pressed at `at`.
    pub fn begin_steer(&mut self, at: Pos2) {
        self.steer = Some((at, at));
    }

    /// The point the drag maths should use with the mouse at `mouse`: it
    /// goes a tenth as far as the mouse while `fine` (Shift) is held.
    pub fn steer(&mut self, mouse: Pos2, fine: bool) -> Pos2 {
        let (point, last) = self.steer.unwrap_or((mouse, mouse));
        let step = (mouse - last) * if fine { FINE } else { 1.0 };
        let point = point + step;
        self.steer = Some((point, mouse));
        point
    }

    /// Where the drag maths last was, without moving it.
    pub fn steered(&self) -> Option<Pos2> {
        self.steer.map(|(p, _)| p)
    }
}

/// Keys that act on a running handle drag this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DragKeys {
    /// Ctrl: go in steps.
    pub snap: bool,
    /// Shift: fine control.
    pub fine: bool,
    /// Esc or a right click: put everything back.
    pub cancel: bool,
    /// X, Y or Z: keep to that axis; with Shift, to the flat plane across it.
    pub axis: Option<(Axis3, bool)>,
}

/// Read, and take out of the input, the keys for a running drag.
pub fn drag_keys(ctx: &egui::Context) -> DragKeys {
    use egui::{Key, Modifiers, PointerButton};
    ctx.input_mut(|i| {
        let mut keys = DragKeys {
            snap: i.modifiers.command,
            fine: i.modifiers.shift,
            cancel: i.pointer.button_pressed(PointerButton::Secondary),
            axis: None,
        };
        keys.cancel |= i.consume_key(Modifiers::NONE, Key::Escape);
        for (key, a) in [(Key::X, Axis3::X), (Key::Y, Axis3::Y), (Key::Z, Axis3::Z)] {
            // Shift first: a plain key would also match it.
            if i.consume_key(Modifiers::SHIFT, key) {
                keys.axis = Some((a, true));
            } else if i.consume_key(Modifiers::NONE, key) {
                keys.axis = Some((a, false));
            }
        }
        keys
    })
}

/// The handle a drag swaps to when X, Y or Z (`plane`: with Shift) is
/// pressed during a `kind` drag now on `now`. Pressing the key of the
/// handle in use goes back to `first`, the handle the drag began on (None
/// for a drag anywhere). Outer None: nothing to change, or that handle is
/// not allowed for what is picked.
pub fn switch_handle(
    kind: Kind,
    now: Option<Handle>,
    first: Option<Handle>,
    axis: Axis3,
    plane: bool,
    allowed: &Allowed,
) -> Option<Option<Handle>> {
    let to = match kind {
        Kind::Move if allowed.move_axes => {
            if plane {
                Handle::MovePlane(axis)
            } else {
                Handle::MoveAxis(axis)
            }
        }
        Kind::Turn if allowed.turn_axes[axis.index()] => Handle::TurnAxis(axis),
        Kind::Resize if allowed.resize_axes => {
            if plane {
                Handle::ResizePlane(axis)
            } else {
                Handle::ResizeAxis(axis)
            }
        }
        _ => return None,
    };
    if now == Some(to) {
        return (first != now).then_some(first);
    }
    Some(Some(to))
}

/// The handle under `at`, if any: centre first, then arrows and squares,
/// then rings; the nearest within its class.
pub fn hit(view: &View, at: Pos2) -> Option<Handle> {
    view.allowed
        .handles()
        .into_iter()
        .filter_map(|h| {
            let d = view.shape(h)?.distance(at);
            (d <= HIT_RADIUS).then_some((h, d))
        })
        .min_by(|a, b| {
            a.0.priority()
                .cmp(&b.0.priority())
                .then(a.1.total_cmp(&b.1))
        })
        .map(|(h, _)| h)
}

const X_COLOUR: [Color32; 2] = [
    Color32::from_rgb(196, 104, 104),
    Color32::from_rgb(224, 122, 122),
];
const Y_COLOUR: [Color32; 2] = [
    Color32::from_rgb(122, 170, 112),
    Color32::from_rgb(150, 205, 140),
];
const Z_COLOUR: [Color32; 2] = [
    Color32::from_rgb(96, 146, 196),
    Color32::from_rgb(111, 168, 220),
];
const GREY_COLOUR: [Color32; 2] = [
    Color32::from_rgb(169, 176, 184),
    Color32::from_rgb(230, 232, 235),
];

fn colour(handle: Handle, bright: bool) -> Color32 {
    if bright {
        return HOT;
    }
    let pair = match handle.colour_axis() {
        Some(Axis3::X) => X_COLOUR,
        Some(Axis3::Y) => Y_COLOUR,
        Some(Axis3::Z) => Z_COLOUR,
        None => GREY_COLOUR,
    };
    pair[bright as usize]
}

/// Draw the allowed handles. While `active` is Some, only that handle is
/// drawn, plus a line along its axis for an axis handle.
pub fn draw(painter: &egui::Painter, view: &View, hovered: Option<Handle>, active: Option<Handle>) {
    let handles = match active {
        Some(h) => vec![h],
        None => view.allowed.handles(),
    };
    for h in handles {
        let bright = active == Some(h) || hovered == Some(h);
        let c = colour(h, bright);
        let extra = if bright { 1.0 } else { 0.0 };
        if active == Some(h)
            && let Some(a) = h.axis()
        {
            let w = view.world_axis(a);
            let len = (view.pivot - view.camera.position).length();
            if let (Some(p), Some(q)) = (
                view.screen.project(view.pivot - w * len),
                view.screen.project(view.pivot + w * len),
            ) {
                painter.line_segment([p, q], Stroke::new(1.0, c));
            }
        }
        let Some(shape) = view.shape(h) else {
            continue;
        };
        match (h, shape) {
            (Handle::MoveFree, Shape::Point(p)) => {
                painter.circle_filled(p, CENTRE_DOT_RADIUS + extra, c);
            }
            (Handle::ResizeAll | Handle::ResizeAxis(_), Shape::Point(p)) => {
                let size = SQUARE_SIZE + extra * 2.0;
                painter.rect_filled(Rect::from_center_size(p, egui::vec2(size, size)), 0.0, c);
            }
            (_, Shape::Segment(a, b)) => {
                painter.line_segment([a, b], Stroke::new(SHAFT_WIDTH + extra, c));
                let dir = (b - a).normalized();
                if dir.length_sq() > 0.5 {
                    let side = egui::vec2(-dir.y, dir.x) * (ARROW_HEAD_WIDTH + extra);
                    let back = b - dir * ARROW_HEAD_LENGTH;
                    painter.add(egui::Shape::convex_polygon(
                        vec![b, back + side, back - side],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
            (_, Shape::Ring(points)) => {
                for (a, b) in ring_segments(&points) {
                    painter.line_segment([a, b], Stroke::new(RING_WIDTH + extra, c));
                }
            }
            (_, Shape::Circle(centre, r)) => {
                painter.circle_stroke(centre, r, Stroke::new(RING_WIDTH + extra, c));
            }
            (_, Shape::Disc(centre, r)) => {
                // Only shown faintly while it is under the mouse or in use.
                if bright {
                    painter.circle_filled(centre, r, c.gamma_multiply(0.12));
                }
            }
            (_, Shape::Quad(q)) => {
                let fill = if bright { c } else { c.gamma_multiply(0.55) };
                painter.add(egui::Shape::convex_polygon(
                    q.to_vec(),
                    fill,
                    Stroke::new(1.0, c),
                ));
            }
            _ => {}
        }
    }
}

/// The change a handle drag from `start.at` to `at` makes. `snap` (Ctrl
/// held) rounds it.
pub fn drag(view: &View, start: &DragStart, at: Pos2, snap: bool) -> Change {
    let pivot = start.pivot;
    let camera = view.camera;
    let world_axis = |a: Axis3| (start.orientation * a.unit()).normalize();
    let projected = view.screen.project(pivot);
    let change = match start.handle {
        Handle::MoveAxis(a) => {
            let w = world_axis(a);
            let towards = (pivot - camera.position).normalize_or_zero();
            let facing = w.dot(towards).abs() > FACING_LIMIT_DEG.to_radians().cos();
            let distance = if facing {
                let total = Vec2::new(at.x - start.at.x, at.y - start.at.y);
                match anywhere(Kind::Move, Some(w), total, camera, view.screen, pivot) {
                    Change::Move(d) => d.dot(w),
                    _ => 0.0,
                }
            } else {
                let (o_now, d_now) = view.ray(at);
                let (o_start, d_start) = view.ray(start.at);
                match (
                    line_ray_param(pivot, w, o_now, d_now),
                    line_ray_param(pivot, w, o_start, d_start),
                ) {
                    (Some(now), Some(then)) => now - then,
                    _ => 0.0,
                }
            };
            // An arrow move snaps its signed distance, whichever way the arrow points.
            let distance = if snap {
                round_to(distance, SNAP_MOVE)
            } else {
                distance
            };
            return Change::Move(w * distance);
        }
        Handle::MovePlane(a) => {
            let normal = world_axis(a);
            let (o_now, d_now) = view.ray(at);
            let (o_start, d_start) = view.ray(start.at);
            match (
                ray_plane(o_now, d_now, pivot, normal),
                ray_plane(o_start, d_start, pivot, normal),
            ) {
                (Some(now), Some(then)) => {
                    let d = now - then;
                    // Far off when the plane is seen edge on: stay put.
                    if d.length() < 1e3 {
                        Change::Move(d)
                    } else {
                        Change::Move(Vec3::ZERO)
                    }
                }
                _ => Change::Move(Vec3::ZERO),
            }
        }
        Handle::TurnFree => {
            let t = Vec2::new(at.x - start.at.x, at.y - start.at.y);
            let across = camera.right() * t.x - camera.up() * t.y;
            let axis = (-camera.forward()).cross(across).normalize_or_zero();
            if axis == Vec3::ZERO {
                Change::Turn {
                    axis: camera.up(),
                    angle: 0.0,
                }
            } else {
                Change::Turn {
                    axis,
                    angle: t.length() * 0.01,
                }
            }
        }
        Handle::MoveFree => {
            let normal = camera.forward();
            let (o_now, d_now) = view.ray(at);
            let (o_start, d_start) = view.ray(start.at);
            match (
                ray_plane(o_now, d_now, pivot, normal),
                ray_plane(o_start, d_start, pivot, normal),
            ) {
                (Some(now), Some(then)) => Change::Move(now - then),
                _ => Change::Move(Vec3::ZERO),
            }
        }
        Handle::TurnAxis(_) | Handle::TurnView => {
            let w = match start.handle {
                Handle::TurnAxis(a) => world_axis(a),
                _ => -camera.forward(),
            };
            let angle = match projected {
                Some(c) => {
                    let screen_angle = |p: Pos2| (p.y - c.y).atan2(p.x - c.x);
                    let mut d = screen_angle(at) - screen_angle(start.at);
                    if d > std::f32::consts::PI {
                        d -= std::f32::consts::TAU;
                    } else if d < -std::f32::consts::PI {
                        d += std::f32::consts::TAU;
                    }
                    let sign = if w.dot(camera.position - pivot) >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    -d * sign
                }
                None => 0.0,
            };
            Change::Turn { axis: w, angle }
        }
        Handle::ResizeAxis(a) => {
            let len = SIZE * view.screen.metres_per_point(pivot, camera.fov_y);
            let tip = view.screen.project(pivot + world_axis(a) * len);
            let f = match (projected, tip) {
                (Some(c), Some(tip)) if (tip - c).length() > 1e-3 => {
                    let u = (tip - c).normalized();
                    let s = |p: Pos2| (p - c).dot(u);
                    if s(start.at).abs() < 1.0 {
                        1.0
                    } else {
                        (s(at) / s(start.at)).max(0.01)
                    }
                }
                _ => 1.0,
            };
            Change::Resize {
                orientation: start.orientation,
                factor: Vec3::ONE + a.unit() * (f - 1.0),
            }
        }
        Handle::ResizePlane(a) => {
            let f = ((at.x - start.at.x) * 0.005).exp();
            Change::Resize {
                orientation: start.orientation,
                factor: Vec3::splat(f) - a.unit() * (f - 1.0),
            }
        }
        Handle::ResizeAll => Change::Resize {
            orientation: start.orientation,
            factor: Vec3::splat(((at.x - start.at.x) * 0.005).exp()),
        },
    };
    if snap { change.snapped() } else { change }
}

/// Today's drag-anywhere maths for a drag of `total` screen points: Move
/// follows the screen (along `axis` as seen on screen when given), Turn goes
/// around `axis` or the view, Resize grows along `axis` or evenly.
pub fn anywhere(
    kind: Kind,
    axis: Option<Vec3>,
    total: Vec2,
    camera: &FlyCamera,
    screen: &Screen,
    pivot: Vec3,
) -> Change {
    match kind {
        Kind::Move => {
            let mpp = screen.metres_per_point(pivot, camera.fov_y);
            let mut d = (camera.right() * total.x - camera.up() * total.y) * mpp;
            if let Some(a) = axis {
                // Follow the mouse along the axis as seen on screen.
                let on_screen = Vec2::new(a.dot(camera.right()), -a.dot(camera.up()));
                let len = on_screen.length();
                d = if len > 1e-3 {
                    a * (total.dot(on_screen) / len) * mpp / len
                } else {
                    Vec3::ZERO
                };
            }
            Change::Move(d)
        }
        Kind::Turn => Change::Turn {
            axis: axis.unwrap_or(-camera.forward()),
            angle: total.x * 0.01,
        },
        Kind::Resize => {
            let f = (total.x * 0.005).exp();
            let factor = match axis {
                Some(a) => Vec3::ONE + a * (f - 1.0),
                None => Vec3::splat(f),
            };
            Change::Resize {
                orientation: Quat::IDENTITY,
                factor,
            }
        }
    }
}

impl Change {
    /// (op, turn, size) in the form `transform_picked` takes: `op` is the
    /// world change around nothing in particular, `turn` the added turn and
    /// `size` the size factor.
    pub fn to_parts(self, pivot: Vec3) -> (Mat4, Quat, Vec3) {
        let around = |m: Mat4| Mat4::from_translation(pivot) * m * Mat4::from_translation(-pivot);
        match self {
            Change::Move(d) => (Mat4::from_translation(d), Quat::IDENTITY, Vec3::ONE),
            Change::Turn { axis, angle } => {
                let q = Quat::from_axis_angle(axis.normalize(), angle);
                (around(Mat4::from_quat(q)), q, Vec3::ONE)
            }
            Change::Resize {
                orientation,
                factor,
            } => {
                let r = Mat4::from_quat(orientation);
                let op = around(r * Mat4::from_scale(factor) * r.inverse());
                (op, Quat::IDENTITY, factor)
            }
        }
    }

    /// Rounded for Ctrl snapping (decision P4): each world part of a move to
    /// `SNAP_MOVE`, a turn to `SNAP_TURN_DEG`, each resize factor that is not
    /// 1 to `SNAP_RESIZE`, never below it.
    pub fn snapped(self) -> Change {
        match self {
            Change::Move(d) => Change::Move(Vec3::new(
                round_to(d.x, SNAP_MOVE),
                round_to(d.y, SNAP_MOVE),
                round_to(d.z, SNAP_MOVE),
            )),
            Change::Turn { axis, angle } => Change::Turn {
                axis,
                angle: round_to(angle.to_degrees(), SNAP_TURN_DEG).to_radians(),
            },
            Change::Resize {
                orientation,
                factor,
            } => {
                let snap = |f: f32| {
                    if f == 1.0 {
                        f
                    } else {
                        round_to(f, SNAP_RESIZE).max(SNAP_RESIZE)
                    }
                };
                Change::Resize {
                    orientation,
                    factor: Vec3::new(snap(factor.x), snap(factor.y), snap(factor.z)),
                }
            }
        }
    }

    /// The status bar words while dragging on `handle` (None: a drag anywhere).
    pub fn readout_on(&self, handle: Option<Handle>) -> String {
        match (handle, *self) {
            (Some(Handle::TurnFree), Change::Turn { angle, .. }) => {
                format!("Turning freely by {:.0}°.", angle.to_degrees())
            }
            _ => self.readout(),
        }
    }

    /// The status bar words while dragging.
    pub fn readout(&self) -> String {
        match *self {
            Change::Move(d) => format!(
                "Moving by {:.2} m (x {:.2}, y {:.2}, z {:.2}).",
                d.length(),
                d.x,
                d.y,
                d.z
            ),
            Change::Turn { axis, angle } => {
                let around = Axis3::ALL
                    .into_iter()
                    .find(|a| (axis - a.unit()).length() < 1e-3)
                    .map_or("the view", |a| a.label());
                format!("Turning by {:.0}° around {around}.", angle.to_degrees())
            }
            Change::Resize { factor, .. } => {
                let even = factor.x == factor.y && factor.y == factor.z;
                let along = Axis3::ALL
                    .into_iter()
                    .find(|a| factor[a.index()] != 1.0)
                    .filter(|_| !even);
                let flat = Axis3::ALL
                    .into_iter()
                    .find(|a| factor[a.index()] == 1.0)
                    .filter(|a| a.others().iter().all(|o| factor[o.index()] != 1.0));
                if let Some(a) = flat {
                    let [u, v] = a.others();
                    return format!(
                        "Resizing to {:.0}% along {} and {}.",
                        factor[u.index()] * 100.0,
                        u.label(),
                        v.label()
                    );
                }
                match along {
                    Some(a) => format!(
                        "Resizing to {:.0}% along {}.",
                        factor[a.index()] * 100.0,
                        a.label()
                    ),
                    None => format!("Resizing to {:.0}%.", factor.x * 100.0),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 800.0;
    const H: f32 = 600.0;

    fn camera_at(z: f32) -> FlyCamera {
        FlyCamera {
            position: Vec3::new(0.0, 0.0, z),
            yaw: 0.0,
            pitch: 0.0,
            ..Default::default()
        }
    }

    fn screen(camera: &FlyCamera) -> Screen {
        Screen {
            view_proj: camera.view_projection(W / H),
            rect: Rect::from_min_size(Pos2::ZERO, egui::vec2(W, H)),
            camera: camera.position,
        }
    }

    fn view<'a>(screen: &'a Screen, camera: &'a FlyCamera, allowed: Allowed) -> View<'a> {
        View {
            screen,
            camera,
            aspect: W / H,
            pivot: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            allowed,
        }
    }

    fn start(handle: Handle, at: Pos2) -> DragStart {
        DragStart {
            handle,
            pivot: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            at,
        }
    }

    const MOVE: Allowed = Allowed {
        move_axes: true,
        move_planes: false,
        move_free: true,
        turn_axes: [false; 3],
        turn_view: false,
        turn_free: false,
        resize_axes: false,
        resize_all: false,
    };

    #[test]
    fn move_axis_follows_the_mouse_ray() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, MOVE);
        let from = s.project(Vec3::ZERO).unwrap();
        let to = s.project(Vec3::new(2.0, 1.0, 0.0)).unwrap();
        let Change::Move(d) = drag(&v, &start(Handle::MoveAxis(Axis3::X), from), to, false) else {
            panic!("an arrow drag should move");
        };
        // The point on the X axis nearest the mouse ray through (2, 1, 0)
        // from (0, 0, 10) is at x = 200 / 101 (closest point between lines).
        let expected = Vec3::new(200.0 / 101.0, 0.0, 0.0);
        assert!(d.abs_diff_eq(expected, 1e-3), "moved by {d:?}");
    }

    #[test]
    fn move_axis_facing_the_camera_falls_back() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, MOVE);
        let from = Pos2::new(400.0, 300.0);
        let to = Pos2::new(430.0, 260.0);
        let got = drag(&v, &start(Handle::MoveAxis(Axis3::Z), from), to, false);
        let want = anywhere(
            Kind::Move,
            Some(Vec3::Z),
            Vec2::new(30.0, -40.0),
            &cam,
            &s,
            Vec3::ZERO,
        );
        assert_eq!(got, want);
    }

    #[test]
    fn move_free_stays_on_the_view_plane() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, MOVE);
        let from = s.project(Vec3::ZERO).unwrap();
        let to = Pos2::new(from.x + 57.0, from.y - 31.0);
        let Change::Move(d) = drag(&v, &start(Handle::MoveFree, from), to, false) else {
            panic!("a free drag should move");
        };
        assert!(d.dot(cam.forward()).abs() < 1e-4, "left the plane: {d:?}");
        let end = s.project(d).unwrap();
        assert!(end.distance(to) < 1.0, "end {end:?} is not under {to:?}");
    }

    #[test]
    fn turn_ring_follows_the_mouse() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, Allowed::default());
        let c = s.project(Vec3::ZERO).unwrap();
        let right = Pos2::new(c.x + 50.0, c.y);
        let up = Pos2::new(c.x, c.y - 50.0);
        let down = Pos2::new(c.x, c.y + 50.0);
        let ring = Handle::TurnAxis(Axis3::Z);
        let Change::Turn { axis, angle } = drag(&v, &start(ring, right), up, false) else {
            panic!("a ring drag should turn");
        };
        assert!(axis.abs_diff_eq(Vec3::Z, 1e-5));
        assert!((angle.to_degrees() - 90.0).abs() < 1e-3, "{angle}");
        let Change::Turn { angle, .. } = drag(&v, &start(ring, right), down, false) else {
            panic!("a ring drag should turn");
        };
        assert!((angle.to_degrees() + 90.0).abs() < 1e-3, "{angle}");
    }

    #[test]
    fn turn_view_uses_the_view_direction() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, Allowed::default());
        let c = s.project(Vec3::ZERO).unwrap();
        let from = Pos2::new(c.x + 110.0, c.y);
        let to = Pos2::new(c.x, c.y - 110.0);
        let Change::Turn { axis, .. } = drag(&v, &start(Handle::TurnView, from), to, false) else {
            panic!("a ring drag should turn");
        };
        assert!(axis.abs_diff_eq(Vec3::Z, 1e-5), "{axis:?}");
    }

    #[test]
    fn resize_axis_is_a_screen_ratio() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, Allowed::default());
        let c = s.project(Vec3::ZERO).unwrap();
        let from = Pos2::new(c.x + 60.0, c.y);
        let handle = Handle::ResizeAxis(Axis3::X);
        let Change::Resize { factor, .. } =
            drag(&v, &start(handle, from), Pos2::new(c.x + 120.0, c.y), false)
        else {
            panic!("a square drag should resize");
        };
        assert!(
            factor.abs_diff_eq(Vec3::new(2.0, 1.0, 1.0), 1e-4),
            "{factor:?}"
        );
        let Change::Resize { factor, .. } =
            drag(&v, &start(handle, from), Pos2::new(c.x - 30.0, c.y), false)
        else {
            panic!("a square drag should resize");
        };
        assert!((factor.x - 0.01).abs() < 1e-6, "{factor:?}");
    }

    #[test]
    fn resize_all_matches_today() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, Allowed::default());
        let from = Pos2::new(400.0, 300.0);
        let Change::Resize { factor, .. } = drag(
            &v,
            &start(Handle::ResizeAll, from),
            Pos2::new(500.0, 300.0),
            false,
        ) else {
            panic!("a square drag should resize");
        };
        assert!(
            factor.abs_diff_eq(Vec3::splat(0.5f32.exp()), 1e-5),
            "{factor:?}"
        );
    }

    #[test]
    fn snapping() {
        let along = Change::Move(Vec3::new(0.26, 0.0, 0.0)).snapped();
        assert!(matches!(along, Change::Move(d) if d.abs_diff_eq(Vec3::new(0.3, 0.0, 0.0), 1e-6)));
        let free = Change::Move(Vec3::new(0.26, 0.04, -0.13)).snapped();
        assert!(matches!(free, Change::Move(d) if d.abs_diff_eq(Vec3::new(0.3, 0.0, -0.1), 1e-6)));
        let turn = Change::Turn {
            axis: Vec3::Y,
            angle: 37f32.to_radians(),
        }
        .snapped();
        assert!(
            matches!(turn, Change::Turn { angle, .. } if (angle.to_degrees() - 30.0).abs() < 1e-4)
        );
        let resize = Change::Resize {
            orientation: Quat::IDENTITY,
            factor: Vec3::new(1.26, 1.0, 0.02),
        }
        .snapped();
        assert!(matches!(
            resize,
            Change::Resize { factor, .. } if factor.abs_diff_eq(Vec3::new(1.3, 1.0, 0.1), 1e-6)
        ));
    }

    #[test]
    fn hit_radius_is_eight_points() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let allowed = Allowed {
            move_axes: true,
            ..Default::default()
        };
        let v = view(&s, &cam, allowed);
        let c = s.project(Vec3::ZERO).unwrap();
        let near = Pos2::new(c.x + 50.0, c.y + 7.9);
        let far = Pos2::new(c.x + 50.0, c.y + 8.1);
        assert_eq!(hit(&v, near), Some(Handle::MoveAxis(Axis3::X)));
        assert_eq!(hit(&v, far), None);
    }

    #[test]
    fn centre_beats_arrows_beats_rings() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let c = s.project(Vec3::ZERO).unwrap();
        let centre_and_arrow = Allowed {
            move_axes: true,
            move_free: true,
            turn_axes: [true; 3],
            turn_view: true,
            ..Default::default()
        };
        let v = view(&s, &cam, centre_and_arrow);
        assert_eq!(hit(&v, Pos2::new(c.x + 5.0, c.y)), Some(Handle::MoveFree));
        // Near the X arrow's tip, which is also on the Z ring.
        let arrow_and_ring = Allowed {
            move_axes: true,
            turn_axes: [true; 3],
            ..Default::default()
        };
        let v = view(&s, &cam, arrow_and_ring);
        let near_tip = Pos2::new(c.x + 88.0, c.y + 3.0);
        assert!(
            v.shape(Handle::TurnAxis(Axis3::Z))
                .unwrap()
                .distance(near_tip)
                < HIT_RADIUS
        );
        assert_eq!(hit(&v, near_tip), Some(Handle::MoveAxis(Axis3::X)));
    }

    #[test]
    fn only_allowed_handles_hit() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(
            &s,
            &cam,
            Allowed {
                turn_axes: [false, true, false],
                ..Default::default()
            },
        );
        let len = SIZE * s.metres_per_point(Vec3::ZERO, cam.fov_y);
        // The top of the X ring (the ring square to X, through Y and Z).
        let on_x_ring = s.project(Vec3::new(0.0, len, 0.0)).unwrap();
        assert_eq!(hit(&v, on_x_ring), None);
    }

    #[test]
    fn size_is_fixed_on_screen() {
        for z in [10.0, 40.0] {
            let cam = camera_at(z);
            let s = screen(&cam);
            let v = view(&s, &cam, MOVE);
            let c = s.project(Vec3::ZERO).unwrap();
            let Some(Shape::Segment(_, tip)) = v.shape(Handle::MoveAxis(Axis3::X)) else {
                panic!("the X arrow should be on screen");
            };
            let d = tip.distance(c);
            assert!((d - SIZE).abs() < 0.5, "tip {d} points out at {z} m");
        }
    }

    #[test]
    fn to_parts_matches_drag_change() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let pivot = Vec3::new(1.0, 2.0, 3.0);
        // Golden values from the old `drag_change` in modeling/view.rs.
        // Move, free: (30, -20) points at the origin, 10 m away; 0.019245 m per point.
        let mv = anywhere(
            Kind::Move,
            None,
            Vec2::new(30.0, -20.0),
            &cam,
            &s,
            Vec3::ZERO,
        );
        let (op, turn, size) = mv.to_parts(Vec3::ZERO);
        let d = op.transform_point3(Vec3::ZERO);
        assert!(
            d.abs_diff_eq(Vec3::new(0.57735, 0.38490, 0.0), 1e-4),
            "{d:?}"
        );
        assert_eq!((turn, size), (Quat::IDENTITY, Vec3::ONE));
        // Move kept to X.
        let mv = anywhere(
            Kind::Move,
            Some(Vec3::X),
            Vec2::new(30.0, -20.0),
            &cam,
            &s,
            Vec3::ZERO,
        );
        let d = mv.to_parts(Vec3::ZERO).0.transform_point3(Vec3::ZERO);
        assert!(d.abs_diff_eq(Vec3::new(0.57735, 0.0, 0.0), 1e-4), "{d:?}");
        // Turn 50 points around Y about (1, 2, 3): 0.5 radians.
        let tn = anywhere(
            Kind::Turn,
            Some(Vec3::Y),
            Vec2::new(50.0, 7.0),
            &cam,
            &s,
            pivot,
        );
        let (op, turn, size) = tn.to_parts(pivot);
        let moved = op.transform_point3(Vec3::ZERO);
        assert!(
            moved.abs_diff_eq(Vec3::new(-1.31586, 0.0, 0.84668), 1e-4),
            "{moved:?}"
        );
        assert!(turn.abs_diff_eq(Quat::from_xyzw(0.0, 0.247404, 0.0, 0.968912), 1e-5));
        assert_eq!(size, Vec3::ONE);
        // Resize 100 points along X about (1, 2, 3): exp(0.5) = 1.648721.
        let rs = anywhere(
            Kind::Resize,
            Some(Vec3::X),
            Vec2::new(100.0, 0.0),
            &cam,
            &s,
            pivot,
        );
        let (op, turn, size) = rs.to_parts(pivot);
        let moved = op.transform_point3(Vec3::ZERO);
        assert!(
            moved.abs_diff_eq(Vec3::new(-0.648721, 0.0, 0.0), 1e-5),
            "{moved:?}"
        );
        assert_eq!(turn, Quat::IDENTITY);
        assert!(size.abs_diff_eq(Vec3::new(1.648721, 1.0, 1.0), 1e-5));
    }

    #[test]
    fn readouts() {
        assert_eq!(
            Change::Move(Vec3::new(1.2, 0.0, 0.0)).readout(),
            "Moving by 1.20 m (x 1.20, y 0.00, z 0.00)."
        );
        let turn = Change::Turn {
            axis: Vec3::Y,
            angle: 30f32.to_radians(),
        };
        assert_eq!(turn.readout(), "Turning by 30° around Y.");
    }

    #[test]
    fn plane_square_moves_only_on_its_plane() {
        let cam = FlyCamera {
            position: Vec3::new(0.0, 6.0, 8.0),
            yaw: 0.0,
            pitch: -0.6,
            ..Default::default()
        };
        let s = screen(&cam);
        let allowed = Allowed {
            move_planes: true,
            ..Default::default()
        };
        let v = view(&s, &cam, allowed);
        let from = s.project(Vec3::new(0.6, 0.0, 0.6)).unwrap();
        let to = s.project(Vec3::new(1.6, 0.0, -0.4)).unwrap();
        let Change::Move(d) = drag(&v, &start(Handle::MovePlane(Axis3::Y), from), to, false) else {
            panic!("a plane square moves")
        };
        assert!(d.abs_diff_eq(Vec3::new(1.0, 0.0, -1.0), 1e-3), "{d}");
    }

    #[test]
    fn plane_square_is_hit_inside_and_wears_its_axis_colour() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(
            &s,
            &cam,
            Allowed {
                move_planes: true,
                ..Default::default()
            },
        );
        let len = SIZE * s.metres_per_point(Vec3::ZERO, cam.fov_y);
        // Facing -Z, the square across Z sits up and to the right.
        let inside = s.project(Vec3::new(len * 0.3, len * 0.3, 0.0)).unwrap();
        assert_eq!(hit(&v, inside), Some(Handle::MovePlane(Axis3::Z)));
        assert_eq!(colour(Handle::MovePlane(Axis3::Z), false), Z_COLOUR[0]);
        assert_eq!(colour(Handle::MovePlane(Axis3::Z), true), HOT);
    }

    #[test]
    fn inside_the_rings_turns_freely_like_a_ball() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let allowed = Allowed {
            turn_axes: [true; 3],
            turn_free: true,
            ..Default::default()
        };
        let v = view(&s, &cam, allowed);
        let c = s.project(Vec3::ZERO).unwrap();
        let inside = Pos2::new(c.x + 30.0, c.y + 20.0);
        assert_eq!(hit(&v, inside), Some(Handle::TurnFree));
        // Dragging right rolls the front to the right: around up.
        let change = drag(
            &v,
            &start(Handle::TurnFree, inside),
            Pos2::new(inside.x + 50.0, inside.y),
            false,
        );
        let Change::Turn { axis, angle } = change else {
            panic!("a free turn turns")
        };
        assert!(axis.abs_diff_eq(Vec3::Y, 1e-4), "{axis}");
        assert!((angle - 0.5).abs() < 1e-4);
        assert_eq!(
            change.readout_on(Some(Handle::TurnFree)),
            "Turning freely by 29°."
        );
        // Without the free turn, inside the rings hits nothing.
        let v = view(
            &s,
            &cam,
            Allowed {
                turn_axes: [true; 3],
                ..Default::default()
            },
        );
        assert_eq!(hit(&v, inside), None);
    }

    #[test]
    fn x_y_z_during_a_drag_swaps_the_handle_and_back() {
        let all = Allowed {
            move_axes: true,
            move_free: true,
            turn_axes: [false, true, false],
            resize_axes: true,
            ..Default::default()
        };
        let x = Handle::MoveAxis(Axis3::X);
        // A drag anywhere: X keeps to X, Shift+Y to the flat ground.
        assert_eq!(
            switch_handle(Kind::Move, None, None, Axis3::X, false, &all),
            Some(Some(x))
        );
        assert_eq!(
            switch_handle(Kind::Move, Some(x), None, Axis3::Y, true, &all),
            Some(Some(Handle::MovePlane(Axis3::Y)))
        );
        // The same key again goes back to how the drag began.
        assert_eq!(
            switch_handle(Kind::Move, Some(x), None, Axis3::X, false, &all),
            Some(None)
        );
        assert_eq!(
            switch_handle(Kind::Move, Some(x), Some(x), Axis3::X, false, &all),
            None
        );
        // A thing that only turns around up can't turn around X.
        assert_eq!(
            switch_handle(Kind::Turn, None, None, Axis3::X, false, &all),
            None
        );
        assert_eq!(
            switch_handle(Kind::Resize, None, None, Axis3::Z, true, &all),
            Some(Some(Handle::ResizePlane(Axis3::Z)))
        );
    }

    #[test]
    fn resize_plane_grows_the_other_two() {
        let cam = camera_at(10.0);
        let s = screen(&cam);
        let v = view(&s, &cam, Allowed::default());
        let from = Pos2::new(400.0, 300.0);
        let change = drag(
            &v,
            &start(Handle::ResizePlane(Axis3::Y), from),
            Pos2::new(from.x + 100.0, from.y),
            false,
        );
        let Change::Resize { factor, .. } = change else {
            panic!("resizes")
        };
        assert_eq!(factor.y, 1.0);
        assert!((factor.x - factor.z).abs() < 1e-6 && factor.x > 1.5);
        assert_eq!(change.readout(), "Resizing to 165% along X and Z.");
    }

    #[test]
    fn shift_makes_the_drag_go_a_tenth_as_far() {
        let mut g = GizmoState::default();
        g.begin_steer(Pos2::new(100.0, 100.0));
        assert_eq!(
            g.steer(Pos2::new(150.0, 100.0), false),
            Pos2::new(150.0, 100.0)
        );
        assert_eq!(
            g.steer(Pos2::new(250.0, 100.0), true),
            Pos2::new(160.0, 100.0)
        );
        // Letting go of Shift carries on from there, without a jump.
        assert_eq!(
            g.steer(Pos2::new(260.0, 110.0), false),
            Pos2::new(170.0, 110.0)
        );
    }

    #[test]
    fn transform_tool_shows_everything_of_both() {
        let a = Allowed {
            move_axes: true,
            ..Default::default()
        };
        let b = Allowed {
            turn_axes: [false, true, false],
            resize_all: true,
            ..Default::default()
        };
        let both = a.with(b);
        assert!(both.move_axes && both.turn_axes[1] && both.resize_all);
        assert!(!both.turn_axes[0] && !both.move_free);
    }
}
