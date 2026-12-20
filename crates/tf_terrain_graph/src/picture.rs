//! Pictures of fields for the node boxes and the Inspector.
//!
//! Heights are shaded like a relief map, lit from the top left, so ridges
//! and valleys show at a glance; plain grey heights hide them. Masks are
//! plain grey: white where the mask is on.

use crate::field::Field;
use crate::nodes::PinKind;

/// An RGBA picture, rows from the top (north, lowest Z first).
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// A picture of `field`.
pub fn picture(field: &Field, kind: PinKind) -> Picture {
    let (w, d) = (field.width(), field.depth());
    let mut rgba = Vec::with_capacity(w * d * 4);
    let mask = kind == PinKind::Mask;
    let (lo, hi) = field.range();
    let span = (hi - lo).max(1e-6);
    // Light from the top left and above.
    let light = {
        let l = [-1.0f32, 1.4, -1.0];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };
    // Steeper-looking shading on small pictures of big terrains, so a
    // 300 m mountain still reads as a mountain at a few pixels across.
    let lift = 2.0;
    let s = field.frame.spacing;
    for z in 0..d {
        for x in 0..w {
            let v = field.at(x as isize, z as isize);
            let grey = if mask {
                v.clamp(0.0, 1.0)
            } else if hi - lo < 1e-4 {
                0.55
            } else {
                let (xi, zi) = (x as isize, z as isize);
                let dx = (field.at(xi + 1, zi) - field.at(xi - 1, zi)) / (2.0 * s) * lift;
                let dz = (field.at(xi, zi + 1) - field.at(xi, zi - 1)) / (2.0 * s) * lift;
                let n = (dx * dx + 1.0 + dz * dz).sqrt();
                let normal = [-dx / n, 1.0 / n, -dz / n];
                let lit = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2])
                    .clamp(0.0, 1.0);
                let height = (v - lo) / span;
                (0.25 + 0.45 * height) * (0.45 + 0.75 * lit)
            };
            let g = (grey.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
            rgba.extend_from_slice(&[g, g, g, 255]);
        }
    }
    Picture {
        width: w,
        height: d,
        rgba,
    }
}
