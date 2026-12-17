//! Outlines, drop shadows and edge colour fill for pictures with a
//! see-through background.
//!
//! Sizes are in pixels of the finished picture. The editor shows them as a
//! share of the picture's size, so one setting works for every icon size.

use crate::image::{Image, srgb_to_linear};

/// A solid line around the shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// Thickness in pixels.
    pub width: f32,
    /// sRGB colour.
    pub color: [u8; 3],
}

/// A soft shadow behind the shape, as if lit from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How far the shadow sits from the shape, in pixels (right, down).
    pub offset: (f32, f32),
    /// How soft its edge is, in pixels.
    pub blur: f32,
    /// 0 to 1.
    pub opacity: f32,
    /// sRGB colour.
    pub color: [u8; 3],
}

/// Pixels at least this opaque count as inside the shape.
const INSIDE: f32 = 0.5;

/// Add an outline and a drop shadow under `image`. Either may be None.
pub fn decorate(image: &Image, outline: Option<Outline>, shadow: Option<Shadow>) -> Image {
    let mut shape = image.clone();
    if let Some(o) = outline.filter(|o| o.width > 0.0) {
        let mut line = solid(image, o.color, outline_coverage(image, o.width));
        line.place_under(&shape);
        shape = line;
    }
    let Some(s) = shadow.filter(|s| s.opacity > 0.0) else {
        return shape;
    };
    let alpha: Vec<f32> = shape.pixels.iter().map(|p| p[3]).collect();
    let moved = shift(&alpha, shape.width, shape.height, s.offset);
    let soft = blur(&moved, shape.width, shape.height, s.blur);
    let cover: Vec<f32> = soft.iter().map(|a| a * s.opacity.min(1.0)).collect();
    let mut out = solid(image, s.color, cover);
    out.place_under(&shape);
    out
}

/// A picture of one colour with the given alpha per pixel.
fn solid(size: &Image, color: [u8; 3], alpha: Vec<f32>) -> Image {
    let c = color.map(srgb_to_linear);
    Image {
        width: size.width,
        height: size.height,
        pixels: alpha
            .into_iter()
            .map(|a| [c[0] * a, c[1] * a, c[2] * a, a])
            .collect(),
    }
}

/// How much of each pixel the outline covers: full within `width` pixels
/// of the shape's edge, fading over one pixel so the edge stays smooth.
/// Distances run between pixel centres, so a neighbour is 1 away but its
/// centre is only half a pixel from the shape's edge.
fn outline_coverage(image: &Image, width: f32) -> Vec<f32> {
    let (dist, _) = distance_to_shape(image);
    dist.iter()
        .zip(&image.pixels)
        .map(|(d, p)| (width + 1.0 - d.sqrt()).clamp(0.0, 1.0).max(p[3]))
        .collect()
}

/// Give see-through pixels the colour of the nearest solid pixel (alpha
/// stays 0). Without this, smoothing in a game engine pulls black into the
/// edges, leaving a dark rim around icons and sprites.
pub fn fill_edge_colours(image: &mut Image) {
    let (_, nearest) = distance_to_shape(image);
    let solid: Vec<[f32; 4]> = image.pixels.clone();
    for (i, p) in image.pixels.iter_mut().enumerate() {
        if p[3] > 0.0 {
            continue;
        }
        let Some(n) = nearest[i] else { return };
        let s = solid[n];
        // Unpremultiplied colour of the solid pixel, kept at alpha 0 by
        // storing it in a tiny alpha the PNG rounds to 0.
        let a = s[3].max(1e-6);
        *p = [s[0] / a * 1e-4, s[1] / a * 1e-4, s[2] / a * 1e-4, 1e-4];
    }
}

/// For each pixel, the squared distance in pixels to the nearest pixel
/// inside the shape, and which pixel that is (None if the shape is empty).
fn distance_to_shape(image: &Image) -> (Vec<f32>, Vec<Option<usize>>) {
    let (w, h) = (image.width as usize, image.height as usize);
    let far = ((w * w + h * h) as f32) * 4.0 + 1.0;
    // Down each column: distance to the nearest inside row.
    let mut col_dist = vec![far; w * h];
    let mut col_row = vec![0usize; w * h];
    let mut f = vec![0.0f32; h.max(w)];
    let mut d = vec![0.0f32; h.max(w)];
    let mut arg = vec![0usize; h.max(w)];
    for x in 0..w {
        for (y, v) in f[..h].iter_mut().enumerate() {
            *v = if image.pixels[y * w + x][3] >= INSIDE {
                0.0
            } else {
                far
            };
        }
        distance_1d(&f[..h], &mut d[..h], &mut arg[..h], far);
        for y in 0..h {
            col_dist[y * w + x] = d[y];
            col_row[y * w + x] = arg[y];
        }
    }
    // Along each row, over the column results.
    let mut dist = vec![far; w * h];
    let mut nearest = vec![None; w * h];
    for y in 0..h {
        f[..w].copy_from_slice(&col_dist[y * w..y * w + w]);
        distance_1d(&f[..w], &mut d[..w], &mut arg[..w], far);
        for x in 0..w {
            dist[y * w + x] = d[x];
            if d[x] < far {
                let cx = arg[x];
                nearest[y * w + x] = Some(col_row[y * w + cx] * w + cx);
            }
        }
    }
    (dist, nearest)
}

/// Squared distance transform of one line (Felzenszwalb and Huttenlocher):
/// `d[q] = min over p of (q - p)^2 + f[p]`, with `arg[q]` the best p.
fn distance_1d(f: &[f32], d: &mut [f32], arg: &mut [usize], far: f32) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k = 0usize;
    // Start from the first finite point; with none, every distance is far.
    let Some(first) = f.iter().position(|&x| x < far) else {
        d.fill(far);
        arg.fill(0);
        return;
    };
    v[0] = first;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in first + 1..n {
        if f[q] >= far {
            continue;
        }
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q - p) as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                // k == 0 and the new point wins everywhere.
                v[0] = q;
                z[1] = f32::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
            break;
        }
    }
    let mut k = 0;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        let dq = (q as f32 - p as f32).powi(2) + f[p];
        d[q] = dq;
        arg[q] = p;
    }
}

/// Move alpha by (dx, dy) pixels, rounding to whole pixels.
fn shift(alpha: &[f32], w: u32, h: u32, (dx, dy): (f32, f32)) -> Vec<f32> {
    let (w, h) = (w as i64, h as i64);
    let (dx, dy) = (dx.round() as i64, dy.round() as i64);
    let mut out = vec![0.0; alpha.len()];
    for y in 0..h {
        let sy = y - dy;
        if !(0..h).contains(&sy) {
            continue;
        }
        for x in 0..w {
            let sx = x - dx;
            if (0..w).contains(&sx) {
                out[(y * w + x) as usize] = alpha[(sy * w + sx) as usize];
            }
        }
    }
    out
}

/// Soften with three box blurs, which together look like a smooth blur
/// about `radius` pixels wide.
fn blur(alpha: &[f32], w: u32, h: u32, radius: f32) -> Vec<f32> {
    let r = (radius / 2.0).round() as usize;
    if r == 0 {
        return alpha.to_vec();
    }
    let (w, h) = (w as usize, h as usize);
    let mut a = alpha.to_vec();
    let mut tmp = vec![0.0; a.len()];
    for _ in 0..3 {
        box_pass(&a, &mut tmp, w, h, r, 1, w);
        box_pass(&tmp, &mut a, h, w, r, w, 1);
    }
    a
}

/// One box blur along lines of `len` items `step` apart; `count` lines,
/// each starting `line_step` after the last.
fn box_pass(
    src: &[f32],
    dst: &mut [f32],
    len: usize,
    count: usize,
    r: usize,
    step: usize,
    line_step: usize,
) {
    let scale = 1.0 / (2 * r + 1) as f32;
    for line in 0..count {
        let base = line * line_step;
        let at = |i: isize| -> f32 {
            if i < 0 || i as usize >= len {
                0.0
            } else {
                src[base + i as usize * step]
            }
        };
        let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..len {
            dst[base + i * step] = sum * scale;
            sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 21 x 21 picture with one solid white square in the middle.
    fn square() -> Image {
        let mut img = Image::clear(21, 21);
        for y in 8..13 {
            for x in 8..13 {
                img.pixels[y * 21 + x] = [1.0; 4];
            }
        }
        img
    }

    #[test]
    fn distances_match_brute_force() {
        let mut img = Image::clear(9, 7);
        for &(x, y) in &[(1usize, 1usize), (7, 5), (4, 3)] {
            img.pixels[y * 9 + x] = [1.0; 4];
        }
        let (dist, nearest) = distance_to_shape(&img);
        for y in 0..7i32 {
            for x in 0..9i32 {
                let best = [(1, 1), (7, 5), (4, 3)]
                    .iter()
                    .map(|&(px, py)| ((x - px).pow(2) + (y - py).pow(2)) as f32)
                    .fold(f32::INFINITY, f32::min);
                let i = (y * 9 + x) as usize;
                assert_eq!(dist[i], best, "at {x},{y}");
                let n = nearest[i].unwrap();
                let (nx, ny) = ((n % 9) as i32, (n / 9) as i32);
                assert_eq!(((x - nx).pow(2) + (y - ny).pow(2)) as f32, best);
            }
        }
        let (dist, nearest) = distance_to_shape(&Image::clear(3, 3));
        assert!(dist.iter().all(|d| *d > 18.0));
        assert!(nearest.iter().all(Option::is_none));
    }

    #[test]
    fn outline_grows_the_shape_by_its_width() {
        let out = decorate(
            &square(),
            Some(Outline {
                width: 2.0,
                color: [0, 0, 0],
            }),
            None,
        );
        // Square is x 8..13; a 2 pixel outline covers 6..15.
        assert_eq!(out.used_area(), Some((6, 6, 15, 15)));
        // The square itself stays white, the ring is black.
        assert_eq!(out.get(10, 10), [1.0; 4]);
        assert_eq!(out.get(6, 10), [0.0, 0.0, 0.0, 1.0]);
        // Corners are rounded: (6, 6) is about 2.8 pixels from the square.
        assert!(out.get(6, 6)[3] < 0.25);
    }

    #[test]
    fn shadow_sits_below_and_right_and_is_soft() {
        let out = decorate(
            &square(),
            None,
            Some(Shadow {
                offset: (3.0, 3.0),
                blur: 2.0,
                opacity: 0.5,
                color: [0, 0, 0],
            }),
        );
        // In front: still the white square.
        assert_eq!(out.get(10, 10), [1.0; 4]);
        // Below right of the square: shadow, at most half dark.
        let s = out.get(14, 14);
        assert!(s[3] > 0.2 && s[3] <= 0.5, "{s:?}");
        assert_eq!(s[0], 0.0);
        // Above left: nothing.
        assert_eq!(out.get(6, 6)[3], 0.0);
    }

    #[test]
    fn nothing_asked_changes_nothing() {
        let img = square();
        assert_eq!(decorate(&img, None, None), img);
    }

    #[test]
    fn edge_fill_keeps_alpha_zero_after_saving() {
        let mut img = Image::clear(3, 1);
        img.pixels[0] = [0.8, 0.2, 0.1, 1.0];
        fill_edge_colours(&mut img);
        let bytes = img.to_srgba8();
        // The see-through pixels take the red's colour but stay see-through.
        assert_eq!(
            &bytes[4..8],
            &bytes[..3].iter().copied().chain([0]).collect::<Vec<_>>()[..]
        );
        assert_eq!(bytes[11], 0);
    }
}
