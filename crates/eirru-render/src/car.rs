//! A self-contained sedan. Local +Z points toward the headlights, +Y is up.
//! The ground origin is centred between bumpers. Dimensions include the tyres.
use crate::mesh::Mesh;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const SIZE: Vec3 = vec3(1.84, 1.47, 4.40);

impl Mesh {
    /// The same wheelbase, contact radius, bumper limits and roof height.
    /// No trim, glass, lettering, lights, rims or visible spokes.
    pub fn reference_car(tone: f32) -> Self {
        let mut m = Self::default();
        m.coachwork(
            &[
                [0.145, 0.765, -2.05, 2.04, 0.16],
                [0.336, 0.875, -2.20, 2.20, 0.17],
                [0.745, 0.870, -2.14, 2.03, 0.14],
                [0.898, 0.816, -2.04, 1.106, 0.12],
                [0.914, 0.810, -1.698, 1.080, 0.11],
                [1.390, 0.675, -0.88, 0.335, 0.10],
                [1.470, 0.584, -0.590, 0.195, 0.12],
            ],
            tone,
        );
        let r = SIZE.y * eirru_core::TIRE_RADIUS_RATIO;
        for side in [-1., 1.] {
            for z in [-1.363, 1.363] {
                m.loft(
                    vec3(0.80 * side, r, z),
                    Quat::from_rotation_z(-side * FRAC_PI_2),
                    &[
                        [-0.105, 0., 0., 0.],
                        [-0.105, r, r, 0.],
                        [0.120, r, r, 0.],
                        [0.120, 0., 0., 0.],
                    ],
                    tone * 0.69,
                );
            }
        }
        m
    }

    pub fn car(roll: f32) -> Self {
        let mut m = Self::default();
        // Each section has height, half-width, rear, front, corner inset.
        m.coachwork(
            &[
                [0.145, 0.735, -2.005, 2.018, 0.16],
                [0.225, 0.815, -2.159, 2.128, 0.18],
                [0.355, 0.860, -2.199, 2.200, 0.18],
                [0.530, 0.875, -2.181, 2.175, 0.18],
                [0.671, 0.875, -2.156, 2.123, 0.16],
                [0.781, 0.856, -2.115, 1.940, 0.14],
                [0.885, 0.832, -2.072, 1.187, 0.12],
                [0.913, 0.810, -1.830, 1.043, 0.12],
            ],
            0.52,
        );
        m.coachwork(
            &[
                [0.888, 0.810, -1.733, 1.132, 0.107],
                [0.968, 0.796, -1.590, 1.037, 0.098],
                [1.300, 0.705, -1.050, 0.540, 0.083],
                [1.410, 0.669, -0.809, 0.315, 0.080],
            ],
            0.066,
        );
        m.coachwork(
            &[
                [1.378, 0.685, -0.900, 0.378, 0.10],
                [1.433, 0.667, -0.793, 0.305, 0.10],
                [1.470, 0.568, -0.580, 0.192, 0.12],
            ],
            0.58,
        );
        for side in [-1.0, 1.0] {
            let mut trim = |x, y, z, w, h, d, tone| {
                m.part(vec3(x, y, z), vec3(w, h, d), Quat::IDENTITY, tone);
            };
            trim(0.873 * side, 0.315, 0.0, 0.024, 0.065, 1.99, 0.22);
            trim(0.874 * side, 0.644, -0.256, 0.01, 0.57, 0.012, 0.22);
            trim(0.852 * side, 0.773, 0.006, 0.039, 0.033, 0.158, 0.31);
            trim(0.852 * side, 0.773, -0.973, 0.039, 0.033, 0.158, 0.31);
            trim(0.819 * side, 0.893, -0.299, 0.018, 0.031, 2.62, 0.74);
            trim(0.540 * side, 0.643, 2.130, 0.342, 0.106, 0.058, 0.95);
            trim(0.565 * side, 0.668, -2.139, 0.390, 0.121, 0.058, 0.16);
            // A/B/C pillars run along the sloping glass.
            for (start, end, width, shade) in [
                (1.048, 0.315, 0.067, 0.55),
                (-0.254, -0.267, 0.095, 0.26),
                (-1.581, -0.808, 0.145, 0.55),
            ] {
                let a = vec3(0.805 * side, 0.925, start);
                let b = vec3(0.673 * side, 1.404, end);
                m.part(
                    (a + b) * 0.5,
                    vec3(0.043, a.distance(b), width),
                    Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()),
                    shade,
                );
            }
            m.oval(
                vec3(0.839 * side, 0.976, 0.848),
                vec3(0.081, 0.047, 0.092),
                0.38,
            );
            for z in [-1.363, 1.363] {
                m.wheel(vec3(0.80 * side, 0.325, z), side, roll);
            }
        }
        m.part(
            vec3(0., 0.413, 2.184),
            vec3(0.973, 0.159, 0.032),
            Quat::IDENTITY,
            0.046,
        );
        m.part(
            vec3(0., 0.459, -2.188),
            vec3(0.437, 0.118, 0.024),
            Quat::IDENTITY,
            0.75,
        );
        m
    }

    fn part(&mut self, center: Vec3, size: Vec3, rotation: Quat, tone: f32) {
        let base = self.vertices.len() as u32;
        let unit = Self::gray_cube(tone);
        for mut vertex in unit.vertices {
            vertex.position = (Vec3::from(vertex.position) * size).to_array();
            self.vertices.push(vertex);
        }
        self.indices
            .extend(unit.indices.into_iter().map(|v| v + base));
        self.transform_since(base as usize, Vec3::ZERO, rotation, center);
    }

    fn coachwork(&mut self, rows: &[[f32; 5]], tone: f32) {
        let ring = |[y, x, rear, front, r]: [f32; 5]| {
            [
                vec3(x, y, rear + r),
                vec3(x, y, front - r),
                vec3(x - r, y, front),
                vec3(r - x, y, front),
                vec3(-x, y, front - r),
                vec3(-x, y, rear + r),
                vec3(r - x, y, rear),
                vec3(x - r, y, rear),
            ]
        };
        for pair in rows.windows(2) {
            let (low, high) = (ring(pair[0]), ring(pair[1]));
            for i in 0..8 {
                let j = (i + 1) % 8;
                let normal = (high[i] - low[i]).cross(low[j] - low[i]).normalize();
                let start = self.vertices.len() as u32;
                for p in [low[i], high[i], high[j], low[j]] {
                    self.vertex(p, normal, tone);
                }
                self.indices
                    .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
            }
        }
        for (row, normal) in [(rows[0], -Vec3::Y), (*rows.last().unwrap(), Vec3::Y)] {
            let start = self.vertices.len() as u32;
            let mut edge = ring(row);
            if normal == Vec3::Y {
                edge.reverse();
            }
            for p in edge {
                self.vertex(p, normal, tone);
            }
            for i in 1..7 {
                self.indices.extend([start, start + i, start + i + 1]);
            }
        }
    }

    fn wheel(&mut self, center: Vec3, side: f32, roll: f32) {
        let radius = SIZE.y * eirru_core::TIRE_RADIUS_RATIO;
        let axis = Quat::from_rotation_z(-side * FRAC_PI_2);
        let row = |x, r| [x, r, r, 0.0];
        self.loft(
            center,
            axis,
            &[
                row(-0.101, 0.0),
                row(-0.101, 0.266),
                row(-0.086, 0.308),
                row(-0.061, radius),
                row(0.070, radius),
                row(0.095, 0.309),
                row(0.106, 0.264),
                row(0.106, 0.0),
            ],
            0.048,
        );
        self.loft(
            center,
            axis,
            &[
                row(0.103, 0.0),
                row(0.104, 0.211),
                row(0.111, 0.216),
                row(0.115, 0.204),
                row(0.115, 0.192),
                row(0.108, 0.184),
                row(0.108, 0.0),
            ],
            0.38,
        );
        self.loft(
            center,
            axis,
            &[
                row(0.107, 0.0),
                row(0.107, 0.178),
                row(0.110, 0.182),
                row(0.110, 0.0),
            ],
            0.094,
        );
        let hub = center + Vec3::X * (side * 0.115);
        for i in 0..5 {
            let rot = Quat::from_rotation_x(roll + TAU * (i as f32) / 5.);
            self.part(
                hub + rot * vec3(0., 0.113, 0.),
                vec3(0.009, 0.162, 0.033),
                rot,
                0.69,
            );
        }
        self.oval(hub, vec3(0.005, 0.052, 0.052), 0.65);
    }
}
