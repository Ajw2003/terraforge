//! A bounding volume tree over triangles, for fast ray tests (ambient
//! occlusion, picking the surface under the brush, and whether a texel can
//! be seen from the camera).

use glam::Vec3;

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// Leaf: first triangle and count. Inner: left child at `first`,
    /// right child at `first + 1`, count 0.
    first: u32,
    count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    pub tris: Vec<[Vec3; 3]>,
    /// Original triangle number for each entry of `tris`.
    pub ids: Vec<u32>,
    nodes: Vec<Node>,
}

/// Where a ray hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f32,
    /// Original triangle number.
    pub tri: u32,
    /// Barycentric weights of corners 1 and 2.
    pub u: f32,
    pub v: f32,
}

fn ray_tri(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<(f32, f32, f32)> {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let dist = e2.dot(q) * inv;
    (dist > 0.0).then_some((dist, u, v))
}

fn ray_box(o: Vec3, inv_d: Vec3, lo: Vec3, hi: Vec3, tmax: f32) -> bool {
    let t1 = (lo - o) * inv_d;
    let t2 = (hi - o) * inv_d;
    let tmin = t1.min(t2).max_element().max(0.0);
    let tfar = t1.max(t2).min_element().min(tmax);
    tmin <= tfar
}

impl Bvh {
    pub fn new(tris: Vec<[Vec3; 3]>) -> Self {
        let n = tris.len();
        let mut b = Bvh {
            ids: (0..n as u32).collect(),
            tris,
            nodes: Vec::new(),
        };
        if n > 0 {
            b.nodes.push(Node {
                lo: Vec3::ZERO,
                hi: Vec3::ZERO,
                first: 0,
                count: n as u32,
            });
            b.split(0);
        }
        b
    }

    fn bounds(&self, first: usize, count: usize) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for t in &self.tris[first..first + count] {
            for p in t {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
        }
        (lo, hi)
    }

    fn split(&mut self, node: usize) {
        let (first, count) = (
            self.nodes[node].first as usize,
            self.nodes[node].count as usize,
        );
        let (lo, hi) = self.bounds(first, count);
        self.nodes[node].lo = lo;
        self.nodes[node].hi = hi;
        if count <= 4 {
            return;
        }
        let ext = hi - lo;
        let axis = if ext.x >= ext.y && ext.x >= ext.z {
            0
        } else if ext.y >= ext.z {
            1
        } else {
            2
        };
        let centre = |t: &[Vec3; 3]| (t[0][axis] + t[1][axis] + t[2][axis]) / 3.0;
        let mut order: Vec<usize> = (first..first + count).collect();
        order.sort_by(|&a, &b| centre(&self.tris[a]).total_cmp(&centre(&self.tris[b])));
        let tris: Vec<[Vec3; 3]> = order.iter().map(|&i| self.tris[i]).collect();
        let ids: Vec<u32> = order.iter().map(|&i| self.ids[i]).collect();
        self.tris[first..first + count].copy_from_slice(&tris);
        self.ids[first..first + count].copy_from_slice(&ids);
        let half = count / 2;
        let left = self.nodes.len();
        self.nodes.push(Node {
            lo,
            hi,
            first: first as u32,
            count: half as u32,
        });
        self.nodes.push(Node {
            lo,
            hi,
            first: (first + half) as u32,
            count: (count - half) as u32,
        });
        self.nodes[node].first = left as u32;
        self.nodes[node].count = 0;
        self.split(left);
        self.split(left + 1);
    }

    /// Nearest hit along the ray closer than `tmax`.
    pub fn closest(&self, o: Vec3, d: Vec3, tmax: f32) -> Option<Hit> {
        self.walk(o, d, tmax, false)
    }

    /// True if anything is hit closer than `tmax`.
    pub fn any(&self, o: Vec3, d: Vec3, tmax: f32) -> bool {
        self.walk(o, d, tmax, true).is_some()
    }

    fn walk(&self, o: Vec3, d: Vec3, tmax: f32, any: bool) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_d = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut best: Option<Hit> = None;
        let mut limit = tmax;
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = self.nodes[n];
            if !ray_box(o, inv_d, node.lo, node.hi, limit) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(node.first as usize + 1);
                continue;
            }
            for i in node.first as usize..(node.first + node.count) as usize {
                if let Some((t, u, v)) = ray_tri(o, d, &self.tris[i])
                    && t < limit
                {
                    let hit = Hit {
                        t,
                        tri: self.ids[i],
                        u,
                        v,
                    };
                    if any {
                        return Some(hit);
                    }
                    limit = t;
                    best = Some(hit);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(z: f32) -> Vec<[Vec3; 3]> {
        let a = Vec3::new(-1.0, -1.0, z);
        let b = Vec3::new(1.0, -1.0, z);
        let c = Vec3::new(1.0, 1.0, z);
        let d = Vec3::new(-1.0, 1.0, z);
        vec![[a, b, c], [a, c, d]]
    }

    #[test]
    fn finds_the_nearest_of_many() {
        let mut tris = Vec::new();
        for i in 0..20 {
            tris.extend(quad(i as f32));
        }
        let b = Bvh::new(tris);
        let hit = b
            .closest(Vec3::new(0.1, 0.2, -5.0), Vec3::Z, 100.0)
            .unwrap();
        assert!((hit.t - 5.0).abs() < 1e-4);
        assert!(hit.tri < 2);
        assert!(b.any(Vec3::new(0.0, 0.0, 3.5), Vec3::Z, 1.0));
        assert!(!b.any(Vec3::new(0.0, 0.0, 3.5), Vec3::Z, 0.4));
        assert!(
            b.closest(Vec3::new(5.0, 0.0, -5.0), Vec3::Z, 100.0)
                .is_none()
        );
    }
}
