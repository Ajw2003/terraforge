//! Where the camera goes for an icon or a sprite: a set angle around the
//! subject, moved back just far enough that the whole subject fits.
//!
//! Subjects face +Z (characters are made that way), so "Front" looks along
//! -Z at them. TerraForge space: right-handed, Y up.

use tf_core::glam::{Mat4, Vec3, Vec4Swizzles};

/// A camera angle around the subject.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angle {
    /// Degrees around the subject, 0 = in front, 90 = its left side
    /// (the camera on +X), 180 = behind.
    pub turn: f32,
    /// Degrees above the subject, 0 = level, 90 = straight down.
    pub tilt: f32,
}

/// The angles offered first, with plain names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnglePreset {
    Front,
    ThreeQuarter,
    Side,
    Back,
    Top,
    Isometric,
}

impl AnglePreset {
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::ThreeQuarter,
        Self::Side,
        Self::Back,
        Self::Top,
        Self::Isometric,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::ThreeQuarter => "Three-quarter",
            Self::Side => "Side",
            Self::Back => "Back",
            Self::Top => "Top",
            Self::Isometric => "Isometric",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Front => "Straight on, a little above.",
            Self::ThreeQuarter => {
                "Turned a third of the way round and from above. The usual item icon."
            }
            Self::Side => "From the subject's left side.",
            Self::Back => "From behind.",
            Self::Top => {
                "Straight down from above, front at the bottom. For maps and top-down games."
            }
            Self::Isometric => {
                "45 degrees round and 35 degrees down with no perspective, like tiles in an isometric game."
            }
        }
    }

    /// For file names: "three_quarter".
    pub fn file_part(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::ThreeQuarter => "three_quarter",
            Self::Side => "side",
            Self::Back => "back",
            Self::Top => "top",
            Self::Isometric => "isometric",
        }
    }

    pub fn angle(self) -> Angle {
        let (turn, tilt) = match self {
            Self::Front => (0.0, 8.0),
            Self::ThreeQuarter => (35.0, 22.0),
            Self::Side => (90.0, 8.0),
            Self::Back => (180.0, 8.0),
            Self::Top => (0.0, 90.0),
            // atan(1 / sqrt 2): the classic isometric view.
            Self::Isometric => (45.0, 35.264),
        };
        Angle { turn, tilt }
    }

    /// The lens that suits the angle best.
    pub fn lens(self) -> Lens {
        match self {
            Self::Isometric | Self::Top => Lens::Flat,
            _ => Lens::Normal { fov_y: 30.0 },
        }
    }
}

/// How the camera sees depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    /// Perspective: far things look smaller. `fov_y` is the field of view
    /// from top to bottom, in degrees.
    Normal { fov_y: f32 },
    /// No perspective (orthographic): sizes stay the same at any distance.
    Flat,
}

/// A camera worked out for one picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// Pixels per metre at the subject's centre, for a picture `height`
    /// pixels tall. Unity's "Pixels Per Unit".
    pub pixels_per_metre: f32,
}

impl View {
    /// Where a world point lands in the picture: (0, 0) top left, (1, 1)
    /// bottom right.
    pub fn to_picture(&self, p: Vec3) -> (f32, f32) {
        let c = self.view_proj * p.extend(1.0);
        let n = c.xyz() / c.w;
        (n.x * 0.5 + 0.5, 0.5 - n.y * 0.5)
    }
}

/// The direction from the subject to the camera.
pub fn eye_direction(angle: Angle) -> Vec3 {
    let (st, ct) = angle.turn.to_radians().sin_cos();
    let (sl, cl) = angle.tilt.to_radians().sin_cos();
    Vec3::new(st * cl, sl, ct * cl).normalize()
}

/// Fit a box (`min`, `max`, world space) into a picture `width` x
/// `height` pixels, seen from `angle`. `margin` is the share of the
/// picture left empty on each side (0.1 = a tenth), for outlines and
/// shadows to fit.
pub fn fit(
    min: Vec3,
    max: Vec3,
    angle: Angle,
    lens: Lens,
    (width, height): (u32, u32),
    margin: f32,
) -> View {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let fill = (1.0 - 2.0 * margin.clamp(0.0, 0.45)).max(0.1);
    let center = (min + max) * 0.5;
    let radius = ((max - min).length() * 0.5).max(1e-3);
    let dir = eye_direction(angle);
    // Looking straight down, "up" in the picture is away from the
    // subject's front, so the front is at the bottom.
    let up = if dir.y.abs() > 0.999 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let rotation = Mat4::look_to_rh(Vec3::ZERO, -dir, up);
    let corners: Vec<Vec3> = (0..8)
        .map(|i| {
            let p = Vec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            );
            rotation.transform_point3(p - center)
        })
        .collect();
    // Centre the box in the picture, not just its middle point.
    let lo = corners.iter().fold(Vec3::splat(f32::MAX), |a, c| a.min(*c));
    let hi = corners.iter().fold(Vec3::splat(f32::MIN), |a, c| a.max(*c));
    let shift = Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, 0.0);
    let inv = rotation.inverse();
    let aim = center + inv.transform_vector3(shift);
    let local: Vec<Vec3> = corners.iter().map(|c| *c - shift).collect();

    match lens {
        Lens::Flat => {
            let half_h = ((hi.y - lo.y) * 0.5).max((hi.x - lo.x) * 0.5 / aspect) / fill;
            let half_h = half_h.max(1e-3);
            let half_w = half_h * aspect;
            let dist = radius * 3.0;
            let eye = aim + dir * dist;
            let view = Mat4::look_to_rh(eye, -dir, up);
            let proj = Mat4::orthographic_rh(
                -half_w,
                half_w,
                -half_h,
                half_h,
                dist - radius * 2.0,
                dist + radius * 2.0,
            );
            View {
                view_proj: proj * view,
                eye,
                pixels_per_metre: height as f32 / (2.0 * half_h),
            }
        }
        Lens::Normal { fov_y } => {
            let ty = (fov_y.clamp(1.0, 150.0).to_radians() * 0.5).tan() * fill;
            let tx = ty * aspect;
            // View space looks down -Z; z here is towards the camera.
            let dist = local
                .iter()
                .map(|c| (c.z + c.x.abs() / tx).max(c.z + c.y.abs() / ty))
                .fold(radius * 0.1, f32::max);
            let eye = aim + dir * dist;
            let view = Mat4::look_to_rh(eye, -dir, up);
            let near = (dist - radius * 1.5).max(radius * 0.01);
            let proj = Mat4::perspective_rh(
                fov_y.clamp(1.0, 150.0).to_radians(),
                aspect,
                near,
                dist + radius * 2.0,
            );
            let full_ty = ty / fill;
            View {
                view_proj: proj * view,
                eye,
                pixels_per_metre: height as f32 / (2.0 * dist * full_ty),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corners(min: Vec3, max: Vec3) -> Vec<Vec3> {
        (0..8)
            .map(|i| {
                Vec3::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
            })
            .collect()
    }

    /// Every corner is inside the picture, and the box touches the margin.
    fn check_fit(view: &View, min: Vec3, max: Vec3, margin: f32) {
        let pts: Vec<(f32, f32)> = corners(min, max)
            .into_iter()
            .map(|c| view.to_picture(c))
            .collect();
        let (mut lo_u, mut lo_v, mut hi_u, mut hi_v) = (1.0f32, 1.0f32, 0.0f32, 0.0f32);
        for (u, v) in &pts {
            assert!(
                *u >= margin - 1e-3 && *u <= 1.0 - margin + 1e-3,
                "u {u} outside"
            );
            assert!(
                *v >= margin - 1e-3 && *v <= 1.0 - margin + 1e-3,
                "v {v} outside"
            );
            lo_u = lo_u.min(*u);
            lo_v = lo_v.min(*v);
            hi_u = hi_u.max(*u);
            hi_v = hi_v.max(*v);
        }
        // Tight: it reaches the margin on at least one pair of sides.
        let touches_u = (lo_u - margin).abs() < 0.02 && (1.0 - margin - hi_u).abs() < 0.02;
        let touches_v = (lo_v - margin).abs() < 0.02 && (1.0 - margin - hi_v).abs() < 0.02;
        assert!(
            touches_u || touches_v,
            "loose fit {lo_u} {hi_u} {lo_v} {hi_v}"
        );
    }

    #[test]
    fn every_preset_fits_a_tall_box() {
        let (min, max) = (Vec3::new(9.0, 2.0, 4.0), Vec3::new(10.0, 5.0, 4.5));
        for p in AnglePreset::ALL {
            for size in [(256, 256), (512, 256), (200, 400)] {
                let flat = fit(min, max, p.angle(), Lens::Flat, size, 0.1);
                check_fit(&flat, min, max, 0.1);
                let normal = fit(min, max, p.angle(), Lens::Normal { fov_y: 30.0 }, size, 0.1);
                // Perspective can only be tight on the nearest corners;
                // check that nothing is cut off.
                for c in corners(min, max) {
                    let (u, v) = normal.to_picture(c);
                    assert!((0.09..=0.91).contains(&u) && (0.09..=0.91).contains(&v));
                }
            }
        }
    }

    #[test]
    fn front_looks_at_the_front_and_top_puts_front_at_the_bottom() {
        assert!(eye_direction(AnglePreset::Front.angle()).z > 0.9);
        let side = eye_direction(AnglePreset::Side.angle());
        assert!(side.x > 0.9);
        let top = fit(
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            AnglePreset::Top.angle(),
            Lens::Flat,
            (100, 100),
            0.0,
        );
        // A point at the front (+Z) shows lower in the picture.
        let (_, v_front) = top.to_picture(Vec3::new(0.0, 0.0, 1.0));
        let (_, v_back) = top.to_picture(Vec3::new(0.0, 0.0, -1.0));
        assert!(v_front > v_back);
        // And +X is on the right.
        let (u_right, _) = top.to_picture(Vec3::new(1.0, 0.0, 0.0));
        assert!(u_right > 0.5);
    }

    #[test]
    fn flat_lens_gives_exact_pixels_per_metre() {
        // A 2 m tall box seen from the front fills 80% of 100 pixels.
        let v = fit(
            Vec3::new(-0.1, 0.0, -0.1),
            Vec3::new(0.1, 2.0, 0.1),
            Angle {
                turn: 0.0,
                tilt: 0.0,
            },
            Lens::Flat,
            (100, 100),
            0.1,
        );
        assert!(
            (v.pixels_per_metre - 40.0).abs() < 1e-3,
            "{}",
            v.pixels_per_metre
        );
    }
}
