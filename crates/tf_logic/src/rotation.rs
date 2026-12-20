//! Terra Forge's `Rotation`, Unity's `Quaternion`: x, y, z and w. Worked
//! out step by step in plain floats, the same way as `Rotation` in
//! `scripting/TerraForge.Scripting/TerraForge.cs`, so a graph and its C#
//! give the same answers. Angles are in degrees, turned around Z, then X,
//! then Y, as Unity's Quaternion.Euler. A thing's front is its -Z side, the
//! way the camera looks before it turns.

/// No turn at all.
pub const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// `a * b`: turn by `b`, then by `a`.
pub fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by + ay * bw + az * bx - ax * bz,
        aw * bz + az * bw + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// From angles in degrees, as Quaternion.Euler: Y * X * Z.
pub fn euler(x: f32, y: f32, z: f32) -> [f32; 4] {
    let half = |d: f32| (d.to_radians() * 0.5).sin_cos();
    let (sx, cx) = half(x);
    let (sy, cy) = half(y);
    let (sz, cz) = half(z);
    mul(
        mul([0.0, sy, 0.0, cy], [sx, 0.0, 0.0, cx]),
        [0.0, 0.0, sz, cz],
    )
}

/// The same rotation with a length of 1; no turn for one of length 0.
pub fn normalize(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len < 1e-6 {
        IDENTITY
    } else {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    }
}

/// `q * v`: a position or direction turned.
pub fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = q;
    let [vx, vy, vz] = v;
    // t = 2 * cross(q.xyz, v); v + w * t + cross(q.xyz, t)
    let tx = 2.0 * (y * vz - z * vy);
    let ty = 2.0 * (z * vx - x * vz);
    let tz = 2.0 * (x * vy - y * vx);
    [
        vx + w * tx + (y * tz - z * ty),
        vy + w * ty + (z * tx - x * tz),
        vz + w * tz + (x * ty - y * tx),
    ]
}

/// The angles in degrees, each from 0 to 360, as Unity's eulerAngles.
pub fn angles(q: [f32; 4]) -> [f32; 3] {
    let [x, y, z, w] = normalize(q);
    let sin_x = (2.0 * (w * x - y * z)).clamp(-1.0, 1.0);
    let ax = sin_x.asin();
    let (ay, az) = if sin_x.abs() > 0.9999 {
        // Looking straight up or down: Z is folded into Y.
        let m00 = 1.0 - 2.0 * (y * y + z * z);
        let m20 = 2.0 * (x * z - w * y);
        ((-m20).atan2(m00), 0.0)
    } else {
        (
            (2.0 * (x * z + w * y)).atan2(1.0 - 2.0 * (x * x + y * y)),
            (2.0 * (x * y + w * z)).atan2(1.0 - 2.0 * (x * x + z * z)),
        )
    };
    let wrap = |r: f32| {
        let d = r.to_degrees() % 360.0;
        if d < 0.0 { d + 360.0 } else { d }
    };
    [wrap(ax), wrap(ay), wrap(az)]
}

/// The rotation whose front (-Z) points along `dir`, staying upright, as
/// Quaternion.LookRotation. No turn for a direction of length 0.
pub fn look(dir: [f32; 3]) -> [f32; 4] {
    let [dx, dy, dz] = dir;
    let flat = (dx * dx + dz * dz).sqrt();
    if flat < 1e-6 && dy.abs() < 1e-6 {
        return IDENTITY;
    }
    let yaw = (-dx).atan2(-dz).to_degrees();
    let pitch = dy.atan2(flat).to_degrees();
    euler(pitch, yaw, 0.0)
}

/// The directions a rotation's front, right side and top point in.
pub fn axes(q: [f32; 4]) -> [[f32; 3]; 3] {
    [
        rotate(q, [0.0, 0.0, -1.0]),
        rotate(q, [1.0, 0.0, 0.0]),
        rotate(q, [0.0, 1.0, 0.0]),
    ]
}

/// Unity's ==: the dot of the two is more than 1 - 0.000001, so very
/// nearly the same numbers.
pub fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    dot > 0.999_999
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn euler_matches_unity_order_and_angles_go_back() {
        // Unity: Quaternion.Euler(30, 45, 60) is (0.39190, 0.20056, 0.36042, 0.82236).
        let q = euler(30.0, 45.0, 60.0);
        let unity = [0.391_903_7, 0.200_562_4, 0.360_423_8, 0.822_363];
        assert!(
            q.iter().zip(unity).all(|(a, b)| (a - b).abs() < 1e-5),
            "{q:?}"
        );
        assert!(near(angles(q), [30.0, 45.0, 60.0]), "{:?}", angles(q));
        assert!(near(angles(euler(-10.0, 0.0, 0.0)), [350.0, 0.0, 0.0]));
    }

    #[test]
    fn turning_a_quarter_round_y_faces_left() {
        // Turning left adds, as the camera's yaw: the front goes from -Z to -X.
        let [f, r, u] = axes(euler(0.0, 90.0, 0.0));
        assert!(near(f, [-1.0, 0.0, 0.0]), "{f:?}");
        assert!(near(r, [0.0, 0.0, -1.0]), "{r:?}");
        assert!(near(u, [0.0, 1.0, 0.0]), "{u:?}");
    }

    #[test]
    fn look_points_the_front_along_the_direction() {
        for d in [
            [1.0, 0.0, 0.0],
            [0.0, 2.0, -3.0],
            [-4.0, -1.0, 2.0],
            [0.0, 5.0, 0.0],
        ] {
            let len: f32 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let unit = d.map(|x: f32| x / len.sqrt());
            assert!(near(axes(look(d))[0], unit), "{d:?}");
        }
        assert_eq!(look([0.0, 0.0, 0.0]), IDENTITY);
        assert!(same(euler(0.0, 0.0, 0.0), IDENTITY));
        assert!(!same(euler(0.0, 1.0, 0.0), IDENTITY));
    }
}
