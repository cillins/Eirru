//! World-space walking surface. Split the top at the marks instead of adding
//! elevated strips, so a measuring line cannot change the contact height.
use crate::mesh::Mesh;
use eirru_core::{Appearance, Terrain};
use glam::Vec3;

impl Mesh {
    fn panel(&mut self, points: [Vec3; 4], tone: f32) {
        let first = self.vertices.len() as u32;
        let normal = (points[1] - points[0])
            .cross(points[3] - points[0])
            .normalize_or_zero();
        for point in points {
            self.vertex(point, normal, tone);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    pub fn walking_surface(&mut self, t: &Terrain, level: Appearance) {
        let tone = match level {
            Appearance::Clay => 0.46,
            Appearance::Pose => 0.76,
            _ => 0.68,
        };
        let side = t.width_m * 0.5;
        let bottom = t.bounds().0.y - 0.15;
        let (lo, hi) = t.extent();
        let mut cuts: Vec<f32> = t.profile_m.iter().map(|p| p[0]).collect();
        if let Some(gap) = t.markers_m {
            let half = (gap * 0.019).min(0.009);
            for i in 0..=((hi - lo) / gap).ceil() as u32 {
                let x = lo + i as f32 * gap;
                cuts.extend([(x - half).clamp(lo, hi), (x + half).clamp(lo, hi)]);
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup();
        }
        for pair in cuts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let mark = t.markers_m.is_some_and(|gap| {
                let x = (a + (b - a) * 0.5 - lo) / gap;
                (x - x.round()).abs() * gap <= (gap * 0.019).min(0.009)
            });
            self.panel(
                [
                    t.point(a, -side),
                    t.point(a, side),
                    t.point(b, side),
                    t.point(b, -side),
                ],
                if mark { tone * 0.52 } else { tone },
            );
        }
        for pair in t.profile_m.windows(2) {
            for sign in [-1., 1.] {
                let mut edge = [
                    t.point(pair[0][0], sign * side),
                    t.point(pair[1][0], sign * side),
                ];
                if sign < 0. {
                    edge.reverse();
                }
                let [a, b] = edge;
                self.panel([a, a.with_y(bottom), b.with_y(bottom), b], tone * 0.71);
            }
        }
        for (end, sign) in [(lo, 1.), (hi, -1.)] {
            let a = t.point(end, -sign * side);
            let b = t.point(end, sign * side);
            self.panel([a, a.with_y(bottom), b.with_y(bottom), b], tone * 0.71);
        }
    }

    /// Thin neutral contact shadows for unlit references. Project each vertex
    /// onto the same supporting ground, including where two grades meet.
    pub fn contact_patch(
        &mut self,
        center: Vec3,
        normal: Vec3,
        forward: Vec3,
        span: f32,
        terrain: Option<&Terrain>,
    ) {
        let x = normal.cross(forward).normalize_or_zero();
        let z = x.cross(normal);
        let first = self.vertices.len() as u32;
        let mut vertex = |point: Vec3| {
            let p = terrain.map_or(point, |t| t.project(point));
            self.vertex(p + Vec3::Y * 0.001, normal, 0.435);
        };
        vertex(center);
        for i in 0..24 {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 24.).sin_cos();
            vertex(center + (x * c * 0.0835 + z * s * 0.165) * span);
        }
        for i in 0..24 {
            self.indices
                .extend([first, first + 1 + (i + 1) % 24, first + 1 + i]);
        }
    }
}
