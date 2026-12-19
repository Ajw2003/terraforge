//! Works out where every element of a screen goes on a screen of a given
//! size: anchors first, then Rows, Columns and Grids for their children.

use std::collections::HashMap;

use crate::Rect;
use crate::model::{Arrange, Element, ElementId, GroupEl, Kind, Screen};

/// Measures text, so layout and fitting can run without the app's fonts.
pub trait Measure {
    /// Width and height of `text` at `px` pixels, wrapped at `wrap` if given.
    fn text(&self, text: &str, px: f32, wrap: Option<f32>) -> [f32; 2];
}

/// A rough measure for tests, checks and exports: each letter is a little
/// over half as wide as it is tall.
pub struct Estimate;

const CHAR: f32 = 0.55;
const LINE: f32 = 1.25;

impl Measure for Estimate {
    fn text(&self, text: &str, px: f32, wrap: Option<f32>) -> [f32; 2] {
        let cw = CHAR * px;
        let mut lines = 0usize;
        let mut widest: f32 = 0.0;
        for line in text.split('\n') {
            match wrap {
                None => {
                    lines += 1;
                    widest = widest.max(line.chars().count() as f32 * cw);
                }
                Some(max) => {
                    let mut cur: f32 = 0.0;
                    let mut count = 1;
                    for word in line.split_whitespace() {
                        let ww = word.chars().count() as f32 * cw;
                        let with = if cur == 0.0 { ww } else { cur + cw + ww };
                        if with > max && cur > 0.0 {
                            widest = widest.max(cur);
                            count += 1;
                            cur = ww;
                        } else {
                            cur = with;
                        }
                    }
                    widest = widest.max(cur);
                    lines += count;
                }
            }
        }
        [widest, lines.max(1) as f32 * LINE * px]
    }
}

/// One element's place on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidItem {
    pub id: ElementId,
    pub rect: Rect,
    /// 0 for elements at the top of the screen's list.
    pub depth: usize,
    pub parent: Option<ElementId>,
    /// Its parent is a Row, Column or Grid, which places it.
    pub in_group: bool,
}

/// Where everything on one screen goes, in drawing order (parents first).
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub items: Vec<LaidItem>,
    /// Reference pixels to screen pixels.
    pub scale: f32,
    /// The area the screen was laid out in (after the safe margin).
    pub view: Rect,
    index: HashMap<ElementId, usize>,
}

impl Laid {
    pub fn item(&self, id: ElementId) -> Option<&LaidItem> {
        self.index.get(&id).map(|&i| &self.items[i])
    }

    pub fn rect(&self, id: ElementId) -> Option<Rect> {
        self.item(id).map(|i| i.rect)
    }

    /// The rectangle an element is placed in: its parent's, or the view.
    pub fn parent_rect(&self, id: ElementId) -> Rect {
        self.item(id)
            .and_then(|i| i.parent)
            .and_then(|p| self.rect(p))
            .unwrap_or(self.view)
    }
}

/// Lays out a screen in `view` (screen pixels) at `scale`.
pub fn lay_out(screen: &Screen, view: Rect, scale: f32, m: &dyn Measure) -> Laid {
    let mut laid = Laid {
        scale,
        view,
        ..Laid::default()
    };
    let kids: Vec<&Element> = screen.elements.iter().filter(|e| e.shown).collect();
    place_children(&kids, None, None, view, scale, m, 0, &mut laid);
    for (i, it) in laid.items.iter().enumerate() {
        laid.index.insert(it.id, i);
    }
    laid
}

#[allow(clippy::too_many_arguments)]
fn place_children(
    kids: &[&Element],
    parent: Option<ElementId>,
    group: Option<&GroupEl>,
    rect: Rect,
    scale: f32,
    m: &dyn Measure,
    depth: usize,
    out: &mut Laid,
) {
    let rects: Vec<Rect> = match group {
        Some(g) => group_rects(g, kids, rect.shrink(g.padding * scale), scale, m),
        None => kids.iter().map(|e| own_rect(e, rect, scale, m)).collect(),
    };
    for (e, r) in kids.iter().zip(rects) {
        out.items.push(LaidItem {
            id: e.id,
            rect: r,
            depth,
            parent,
            in_group: group.is_some(),
        });
        let inner: Vec<&Element> = e.children.iter().filter(|c| c.shown).collect();
        if inner.is_empty() {
            continue;
        }
        let g = match &e.kind {
            Kind::Group(g) => Some(g),
            _ => None,
        };
        place_children(&inner, Some(e.id), g, r, scale, m, depth + 1, out);
    }
}

/// An element placed by its own anchors in `parent`.
fn own_rect(e: &Element, parent: Rect, scale: f32, m: &dyn Measure) -> Rect {
    let mut x = e.place.x.resolve(parent.axis(0), scale);
    let mut y = e.place.y.resolve(parent.axis(1), scale);
    if let Kind::Group(g) = &e.kind
        && g.fit_contents
    {
        let size = content_size(g, &shown(e), scale, m);
        for (a, (start, len)) in [(0, &mut x), (1, &mut y)] {
            if let crate::Axis::Stick { at, pivot, pos, .. } = *e.place.axis(a) {
                let (ps, pl) = parent.axis(a);
                *len = size[a];
                *start = ps + at * pl + pos * scale - pivot * size[a];
            }
        }
    }
    Rect::from_axes(x, y)
}

fn shown(e: &Element) -> Vec<&Element> {
    e.children.iter().filter(|c| c.shown).collect()
}

/// How big an element wants to be, in screen pixels; 0 on an axis that
/// has no size of its own (it stretches).
pub fn preferred(e: &Element, scale: f32, m: &dyn Measure) -> [f32; 2] {
    if let Kind::Group(g) = &e.kind
        && g.fit_contents
    {
        return content_size(g, &shown(e), scale, m);
    }
    [0, 1].map(|a| e.place.axis(a).size().map_or(0.0, |s| (s * scale).max(0.0)))
}

/// The size a group needs to hold its children, padding included.
pub fn content_size(g: &GroupEl, kids: &[&Element], scale: f32, m: &dyn Measure) -> [f32; 2] {
    let pad = 2.0 * g.padding * scale;
    if kids.is_empty() {
        return [pad, pad];
    }
    let gap = g.gap * scale;
    let prefs: Vec<[f32; 2]> = kids.iter().map(|k| preferred(k, scale, m)).collect();
    let n = prefs.len() as f32;
    let sum = |a: usize| prefs.iter().map(|p| p[a]).sum::<f32>();
    let max = |a: usize| prefs.iter().map(|p| p[a]).fold(0.0, f32::max);
    let [w, h] = match g.arrange {
        Arrange::Row => [sum(0) + gap * (n - 1.0), max(1)],
        Arrange::Column => [max(0), sum(1) + gap * (n - 1.0)],
        Arrange::Grid { columns } => {
            let cols = columns.max(1) as f32;
            let rows = (n / cols).ceil();
            let c = cols.min(n);
            [
                max(0) * c + gap * (c - 1.0),
                max(1) * rows + gap * (rows - 1.0),
            ]
        }
    };
    [w + pad, h + pad]
}

/// Where a Row, Column or Grid puts each child, inside `inner`.
fn group_rects(
    g: &GroupEl,
    kids: &[&Element],
    inner: Rect,
    scale: f32,
    m: &dyn Measure,
) -> Vec<Rect> {
    if kids.is_empty() {
        return Vec::new();
    }
    let gap = g.gap * scale;
    let prefs: Vec<[f32; 2]> = kids.iter().map(|k| preferred(k, scale, m)).collect();
    match g.arrange {
        Arrange::Row | Arrange::Column => {
            let a = if g.arrange == Arrange::Row { 0 } else { 1 };
            let c = 1 - a;
            let (ms, ml) = inner.axis(a);
            let (cs, cl) = inner.axis(c);
            let n = kids.len() as f32;
            let total = prefs.iter().map(|p| p[a]).sum::<f32>() + gap * (n - 1.0);
            let spare = ml - total;
            let fillers = kids.iter().filter(|k| k.fill[a]).count();
            let each = if fillers > 0 && spare > 0.0 {
                spare / fillers as f32
            } else {
                0.0
            };
            let mut cursor = ms
                + if fillers == 0 && spare > 0.0 {
                    spare * g.align[a].frac()
                } else {
                    0.0
                };
            kids.iter()
                .zip(&prefs)
                .map(|(k, p)| {
                    let len_a = p[a] + if k.fill[a] { each } else { 0.0 };
                    let len_c = if k.fill[c] || p[c] <= 0.0 { cl } else { p[c] };
                    let start_c = cs + (cl - len_c) * g.align[c].frac();
                    let main = (cursor, len_a);
                    cursor += len_a + gap;
                    let cross = (start_c, len_c);
                    if a == 0 {
                        Rect::from_axes(main, cross)
                    } else {
                        Rect::from_axes(cross, main)
                    }
                })
                .collect()
        }
        Arrange::Grid { columns } => {
            let cols = columns.max(1) as usize;
            let rows = kids.len().div_ceil(cols);
            let cell_w = ((inner.w - gap * (cols as f32 - 1.0)) / cols as f32).max(0.0);
            let even_h = ((inner.h - gap * (rows as f32 - 1.0)) / rows as f32).max(0.0);
            let tallest = prefs.iter().map(|p| p[1]).fold(0.0, f32::max);
            let cell_h = if tallest <= 0.0 || kids.iter().any(|k| k.fill[1]) {
                even_h
            } else {
                tallest
            };
            let block_h = cell_h * rows as f32 + gap * (rows as f32 - 1.0);
            let top = inner.y + (inner.h - block_h).max(0.0) * g.align[1].frac();
            kids.iter()
                .zip(&prefs)
                .enumerate()
                .map(|(i, (k, p))| {
                    let (col, row) = ((i % cols) as f32, (i / cols) as f32);
                    let cx = inner.x + col * (cell_w + gap);
                    let cy = top + row * (cell_h + gap);
                    let w = if k.fill[0] || p[0] <= 0.0 {
                        cell_w
                    } else {
                        p[0].min(cell_w)
                    };
                    let h = if k.fill[1] || p[1] <= 0.0 {
                        cell_h
                    } else {
                        p[1].min(cell_h)
                    };
                    Rect::new(
                        cx + (cell_w - w) * g.align[0].frac(),
                        cy + (cell_h - h) * g.align[1].frac(),
                        w,
                        h,
                    )
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Align, Axis, Look, Place, TextEl};

    fn el(id: ElementId, place: Place) -> Element {
        Element {
            id,
            place,
            ..Element::default()
        }
    }

    fn group(id: ElementId, g: GroupEl, place: Place, kids: Vec<Element>) -> Element {
        Element {
            id,
            place,
            kind: Kind::Group(g),
            children: kids,
            ..Element::default()
        }
    }

    fn screen(elements: Vec<Element>) -> Screen {
        Screen {
            elements,
            ..Screen::default()
        }
    }

    const HD: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);

    #[test]
    fn anchors_keep_corners_at_every_size() {
        let s = screen(vec![
            el(1, Place::at([0.0, 0.0], [40.0, 40.0], [200.0, 50.0])),
            el(2, Place::at([1.0, 1.0], [-40.0, -40.0], [200.0, 50.0])),
        ]);
        for size in crate::PREVIEWS.map(|p| p.size) {
            let view = Rect::new(0.0, 0.0, size[0], size[1]);
            let scale = crate::Scaling::default().scale(size, 1.0);
            let laid = lay_out(&s, view, scale, &Estimate);
            let a = laid.rect(1).unwrap();
            let b = laid.rect(2).unwrap();
            assert!((a.x - 40.0 * scale).abs() < 0.01);
            assert!((view.right() - b.right() - 40.0 * scale).abs() < 0.01);
            assert!((view.bottom() - b.bottom() - 40.0 * scale).abs() < 0.01);
        }
    }

    #[test]
    fn children_sit_in_their_parent() {
        let mut outer = el(1, Place::at([0.5, 0.5], [0.0, 0.0], [400.0, 400.0]));
        outer.children.push(el(2, Place::fill_parent(10.0)));
        let laid = lay_out(&screen(vec![outer]), HD, 1.0, &Estimate);
        assert_eq!(laid.rect(2), Some(Rect::new(770.0, 350.0, 380.0, 380.0)));
        assert_eq!(laid.item(2).unwrap().depth, 1);
        assert_eq!(laid.parent_rect(2), laid.rect(1).unwrap());
        assert_eq!(laid.parent_rect(1), HD);
    }

    #[test]
    fn hidden_elements_take_no_room() {
        let mut hidden = el(3, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 100.0]));
        hidden.shown = false;
        let col = group(
            1,
            GroupEl {
                align: [Align::Start, Align::Start],
                ..GroupEl::default()
            },
            Place::fill_parent(0.0),
            vec![
                hidden,
                el(2, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 100.0])),
            ],
        );
        let laid = lay_out(&screen(vec![col]), HD, 1.0, &Estimate);
        assert!(laid.rect(3).is_none());
        assert_eq!(laid.rect(2).unwrap().y, 0.0);
    }

    #[test]
    fn column_centres_and_spaces() {
        let kids = (2..=4)
            .map(|i| el(i, Place::at([0.0, 0.0], [0.0, 0.0], [300.0, 80.0])))
            .collect();
        let col = group(
            1,
            GroupEl {
                gap: 20.0,
                ..GroupEl::default()
            },
            Place::fill_parent(0.0),
            kids,
        );
        let laid = lay_out(&screen(vec![col]), HD, 1.0, &Estimate);
        // 3 * 80 + 2 * 20 = 280 tall, centred in 1080.
        assert_eq!(laid.rect(2), Some(Rect::new(810.0, 400.0, 300.0, 80.0)));
        assert_eq!(laid.rect(3).unwrap().y, 500.0);
        assert_eq!(laid.rect(4).unwrap().y, 600.0);
        assert!(laid.item(3).unwrap().in_group);
    }

    #[test]
    fn row_gives_spare_room_to_fillers() {
        let kids = vec![
            el(2, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 50.0])),
            el(3, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 50.0])).filling(true, true),
        ];
        let row = group(
            1,
            GroupEl {
                arrange: Arrange::Row,
                gap: 10.0,
                padding: 20.0,
                ..GroupEl::default()
            },
            Place::at([0.0, 0.0], [0.0, 0.0], [600.0, 100.0]),
            kids,
        );
        let laid = lay_out(&screen(vec![row]), HD, 1.0, &Estimate);
        assert_eq!(laid.rect(2), Some(Rect::new(20.0, 25.0, 100.0, 50.0)));
        // 560 inside, 100 + 10 taken: the filler is 100 + 350.
        assert_eq!(laid.rect(3), Some(Rect::new(130.0, 20.0, 450.0, 60.0)));
    }

    #[test]
    fn grid_rows_and_columns() {
        let kids = (2..=6)
            .map(|i| el(i, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 40.0])))
            .collect();
        let grid = group(
            1,
            GroupEl {
                arrange: Arrange::Grid { columns: 2 },
                gap: 10.0,
                align: [Align::Centre, Align::Start],
                ..GroupEl::default()
            },
            Place::at([0.0, 0.0], [0.0, 0.0], [410.0, 400.0]),
            kids,
        );
        let laid = lay_out(&screen(vec![grid]), HD, 1.0, &Estimate);
        // Cells 200 wide; a 100-wide child is centred in its cell.
        assert_eq!(laid.rect(2), Some(Rect::new(50.0, 0.0, 100.0, 40.0)));
        assert_eq!(laid.rect(3), Some(Rect::new(260.0, 0.0, 100.0, 40.0)));
        assert_eq!(laid.rect(6), Some(Rect::new(50.0, 100.0, 100.0, 40.0)));
    }

    #[test]
    fn fit_contents_wraps_the_children() {
        let kids = vec![
            el(2, Place::at([0.0, 0.0], [0.0, 0.0], [300.0, 80.0])),
            el(3, Place::at([0.0, 0.0], [0.0, 0.0], [200.0, 80.0])),
        ];
        let col = group(
            1,
            GroupEl {
                gap: 20.0,
                padding: 10.0,
                fit_contents: true,
                ..GroupEl::default()
            },
            Place::at([0.5, 0.5], [0.0, 0.0], [10.0, 10.0]),
            kids,
        );
        let laid = lay_out(&screen(vec![col]), HD, 2.0, &Estimate);
        let r = laid.rect(1).unwrap();
        assert_eq!((r.w, r.h), (640.0, 400.0));
        assert_eq!(r.centre(), [960.0, 540.0]);
    }

    #[test]
    fn scale_grows_padding_and_gaps() {
        let kids = vec![
            el(2, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 50.0])),
            el(3, Place::at([0.0, 0.0], [0.0, 0.0], [100.0, 50.0])),
        ];
        let row = group(
            1,
            GroupEl {
                arrange: Arrange::Row,
                gap: 10.0,
                padding: 5.0,
                align: [Align::Start, Align::Start],
                ..GroupEl::default()
            },
            Place::fill_parent(0.0),
            kids,
        );
        let laid = lay_out(&screen(vec![row]), HD, 2.0, &Estimate);
        assert_eq!(laid.rect(3), Some(Rect::new(230.0, 10.0, 200.0, 100.0)));
    }

    #[test]
    fn estimate_wraps_words() {
        let [w, h] = Estimate.text("aaaa bbbb", 10.0, Some(30.0));
        assert_eq!(h, 2.0 * 12.5);
        assert!((w - 22.0).abs() < 1e-3);
        assert_eq!(Estimate.text("a\nb", 10.0, None)[1], 25.0);
        let _ = (Look::default(), Axis::default(), TextEl::default());
    }
}
