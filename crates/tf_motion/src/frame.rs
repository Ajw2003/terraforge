//! The one basis change from the phone's axes, and the player's own frame.
//!
//! Drop Motion's phone page sends the phone's turn as a quaternion in the
//! phone's own frame: x to the right of the screen, y up the screen, z out of
//! the screen. The gesture maths works in the **motion frame**: x right, y up,
//! z straight ahead, the frame Drop Motion's Unity package uses, so the same
//! numbers give the same tilt, pointer and swing in both. Terra Forge's world
//! has straight ahead as -z; only [`ahead_to_world`] turns one into the
//! other.
//!
//! A mirrored rotation is fixed here, never where a value is used (Drop
//! Motion's rule, from Rock Skipping's `PhoneAttitude.ToUnity`).

use glam::{Mat3, Quat, Vec3};

/// A phone quaternion `[x, y, z, w]` in the motion frame.
pub fn quat_from_phone(q: [f32; 4]) -> Quat {
    Quat::from_xyzw(-q[0], -q[2], -q[1], q[3]).normalize()
}

/// A phone vector (acceleration, gyro) in the motion frame: (-x, -z, -y).
pub fn vec_from_phone(v: [f32; 3]) -> Vec3 {
    Vec3::new(-v[0], -v[2], -v[1])
}

/// The opposite of [`quat_from_phone`], for pretend phones and tests.
pub fn quat_to_phone(q: Quat) -> [f32; 4] {
    [-q.x, -q.z, -q.y, q.w]
}

/// A direction in the motion frame (z ahead) as a Terra Forge world
/// direction (-z ahead).
pub fn ahead_to_world(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, -v.z)
}

/// A turn whose ahead (+z) is `forward` and whose up is as near `up` as it
/// can be: Unity's `Quaternion.LookRotation`.
pub fn look_rotation(forward: Vec3, up: Vec3) -> Quat {
    let z = forward.normalize_or_zero();
    if z == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    let mut x = up.cross(z);
    if x.length_squared() < 1e-12 {
        x = z.any_orthonormal_vector();
    }
    let x = x.normalize();
    let y = z.cross(x);
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

/// The player's frame at a pose, from the screen alone: their right is the
/// screen's right as they see it. When the screen is near flat (an upright
/// Wii-style hold), the phone's top edge is "up the screen" instead. From
/// `DropMotionPlayer.Facing`.
pub fn facing(pose: Quat) -> Quat {
    let normal = pose * Vec3::Y; // out of the screen (phone z is motion y)
    let mut up_on_screen = Vec3::Y - normal * Vec3::Y.dot(normal);
    if up_on_screen.length() < 0.5 {
        up_on_screen = pose * Vec3::Z; // the phone's top edge
    }
    let mut right = normal.cross(up_on_screen);
    right.y = 0.0;
    if right.length_squared() < 1e-6 {
        return Quat::IDENTITY;
    }
    look_rotation(right.normalize().cross(Vec3::Y), Vec3::Y)
}

/// The angle between two turns, in degrees: Unity's `Quaternion.Angle`.
pub fn angle_between(a: Quat, b: Quat) -> f32 {
    let d = a.dot(b).abs().min(1.0);
    2.0 * d.acos().to_degrees()
}

/// Unity's `Quaternion.AngleAxis`: a turn of `degrees` about `axis`.
pub fn angle_axis(degrees: f32, axis: Vec3) -> Quat {
    Quat::from_axis_angle(axis.normalize(), degrees.to_radians())
}
