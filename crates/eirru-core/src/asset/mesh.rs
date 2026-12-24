//! A frozen, indexed solid in a part's local unit box. Both caps and the
//! interior walls of through-holes belong to the same closed boundary.
use super::{SceneError, error};
use glam::{DVec3, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TriangleMesh {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    #[serde(default)]
    smooth: bool,
}

impl TriangleMesh {
    pub const MAX_VERTICES: usize = 8192;
    pub const MAX_TRIANGLES: usize = 16384;

    pub fn vertices(&self) -> &[[f32; 3]] {
        &self.vertices
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
    pub fn smooth(&self) -> bool {
        self.smooth
    }

    pub(super) fn check(&self, path: &str) -> Result<(), SceneError> {
        let n = self.vertices.len();
        if !(4..=Self::MAX_VERTICES).contains(&n)
            || !(4..=Self::MAX_TRIANGLES).contains(&self.triangles.len())
        {
            return Err(error(
                path,
                "expected 4..8192 vertices and 4..16384 triangles",
            ));
        }
        for (i, point) in self.vertices.iter().enumerate() {
            if point.iter().any(|v| !(-0.5..=0.5).contains(v)) {
                return Err(error(
                    format!("{path}.vertices[{i}]"),
                    "vertex outside unit box",
                ));
            }
        }
        let mut used = vec![false; n];
        let mut edges = HashSet::with_capacity(self.triangles.len() * 3);
        let mut volume = 0.;
        for (i, &tri) in self.triangles.iter().enumerate() {
            let invalid = |why| error(format!("{path}.triangles[{i}]"), why);
            if tri.iter().any(|&idx| idx as usize >= n) {
                return Err(invalid("vertex index out of range"));
            }
            let [a, b, c] = tri.map(|idx| Vec3::from(self.vertices[idx as usize]));
            if (b - a).cross(c - a).try_normalize().is_none() {
                return Err(invalid("collapsed triangle"));
            }
            volume += a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3()));
            let [i, j, k] = tri;
            for (u, v) in [(i, j), (j, k), (k, i)] {
                used[u as usize] = true;
                if !edges.insert((u, v)) {
                    return Err(invalid(
                        "adjacent faces must share each edge in opposite directions",
                    ));
                }
            }
        }
        if used.contains(&false)
            || volume <= 0.
            || edges.iter().any(|&(u, v)| !edges.contains(&(v, u)))
        {
            return Err(error(
                path,
                "expected a closed, outward-wound solid without unused vertices",
            ));
        }
        Ok(())
    }

    /// Called only after the segment has hit the bounding box. A camera can
    /// pass through a doorway, or stay inside the wall for several frames.
    pub(crate) fn intersects(&self, start: Vec3, end: Vec3) -> bool {
        let p = start.as_dvec3();
        let q = end.as_dvec3();
        let inside_box = start.abs().max_element() <= 0.5;
        let mut angle = 0.;
        for &triangle in &self.triangles {
            let [a, b, c] = triangle.map(|i| Vec3::from(self.vertices[i as usize]).as_dvec3() - p);
            if hits_triangle(q - p, a, b, c) {
                return true;
            }
            // For a segment wholly inside, the signed solid angles around
            // its start sum to 4 pi. Outside (including holes) they cancel.
            if inside_box {
                let (x, y, z) = (a.length(), b.length(), c.length());
                angle += a
                    .dot(b.cross(c))
                    .atan2(x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y);
            }
        }
        angle.abs() > std::f64::consts::PI
    }
}

// Test the segment [0, d] against the triangle plane, then clip to the
// three inward-facing edge planes. Includes coplanar and stationary contacts.
fn hits_triangle(d: DVec3, a: DVec3, b: DVec3, c: DVec3) -> bool {
    let normal = (b - a).cross(c - a);
    let plane = normal.dot(a);
    let denom = normal.dot(d);
    let (mut lo, mut hi) = (0_f64, 1_f64);
    if denom != 0. {
        let t = plane / denom;
        if !(0.0..=1.).contains(&t) {
            return false;
        }
        lo = t;
        hi = t;
    } else if plane != 0. {
        return false;
    }
    for (u, v) in [(a, b), (b, c), (c, a)] {
        let edge = normal.cross(v - u);
        let limit = edge.dot(u);
        let rate = edge.dot(d);
        if rate > 0. {
            lo = lo.max(limit / rate);
        } else if rate < 0. {
            hi = hi.min(limit / rate);
        } else if limit > 0. {
            return false;
        }
    }
    lo <= hi + 1e-12
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    #[test]
    fn segments_test_the_actual_solid_including_interior_and_grazing_contacts() {
        let mesh = TriangleMesh {
            vertices: vec![
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [-0.5, -0.5, 0.5],
            ],
            triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
            smooth: false,
        };
        mesh.check("mesh").unwrap();
        let inside = Vec3::splat(-0.4);
        assert!(mesh.intersects(inside, inside));
        assert!(mesh.intersects(inside, Vec3::splat(-0.2)));
        assert!(!mesh.intersects(Vec3::ZERO, Vec3::ZERO));
        assert!(mesh.intersects(vec3(-0.3, -0.3, -1.), vec3(-0.3, -0.3, 1.)));
        assert!(!mesh.intersects(vec3(0.3, 0.3, -1.), vec3(0.3, 0.3, 1.)));
        assert!(mesh.intersects(vec3(-1., 0., -0.5), vec3(1., 0., -0.5)));
        assert!(!mesh.intersects(vec3(0.3, 0., -0.5), vec3(0.4, 0., -0.5)));
        assert!(mesh.intersects(Vec3::splat(-0.5), Vec3::splat(-0.5)));
    }
}
