//! Shared primitive meshes and transforms for articulated geometry.
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 3],
    normal: [f32; 3],
    albedo: f32,
}

impl Vertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32],
    };
}

#[derive(Default)]
pub(crate) struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub(super) fn vertex(&mut self, position: Vec3, normal: Vec3, albedo: f32) {
        self.vertices.push(Vertex {
            position: position.to_array(),
            normal: normal.to_array(),
            albedo,
        });
    }

    /// Rigid transform of the most recently built limb, including its normals.
    pub(super) fn transform_since(
        &mut self,
        first: usize,
        pivot: Vec3,
        rotation: Quat,
        shift: Vec3,
    ) {
        if rotation == Quat::IDENTITY && shift == Vec3::ZERO {
            return;
        }
        for v in &mut self.vertices[first..] {
            v.position = (pivot + rotation * (Vec3::from(v.position) - pivot) + shift).to_array();
            v.normal = (rotation * Vec3::from(v.normal)).to_array();
        }
    }

    pub fn cube() -> Self {
        let mut mesh = Mesh::default();
        for n in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
            let u = if n.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
            let v = n.cross(u);
            let i = mesh.vertices.len() as u32;
            for offset in [-u - v, u - v, u + v, -u + v] {
                mesh.vertex((n + offset) * 0.5, n, 0.62);
            }
            mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        mesh
    }

    pub fn gray_cube(tone: f32) -> Self {
        let mut mesh = Self::cube();
        for v in &mut mesh.vertices {
            v.albedo = tone;
        }
        mesh
    }

    /// Join each adjacent pair of rings once, keeping end-cap normals separate.
    /// The instance transform supplies dimensions, pose and animation as usual.
    pub fn sections(surface: &eirru_core::SectionSurface, tone: f32) -> Self {
        let mut mesh = Self::default();
        let rings = surface.rings();
        let last = rings.len() - 1;
        let n = rings[0].len();
        let point = |row: usize, col: usize| Vec3::from(rings[row][col % n]);
        let smooth = |i: usize, j: usize| {
            let across = point(i, j + 1) - point(i, j + n - 1);
            let along = point((i + 1).min(last), j) - point(i.saturating_sub(1), j);
            across.cross(along).try_normalize()
        };
        for i in 0..last {
            for j in 0..n {
                let a = point(i, j);
                let normal = (point(i, j + 1) - a).cross(point(i + 1, j) - a).normalize();
                let start = mesh.vertices.len() as u32;
                for (row, col) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    let v = if surface.smooth() {
                        smooth(row, col).unwrap_or(normal)
                    } else {
                        normal
                    };
                    mesh.vertex(point(row, col), v, tone);
                }
                mesh.indices
                    .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
            }
        }
        for row in [0, last] {
            let start = mesh.vertices.len() as u32;
            let p = |j| point(row, if row == 0 { n - 1 - j } else { j });
            let normal = (p(1) - p(0)).cross(p(2) - p(0)).normalize();
            for j in 0..n {
                mesh.vertex(p(j), normal, tone);
                if j >= 2 {
                    let end = start + j as u32;
                    mesh.indices.extend([start, end - 1, end]);
                }
            }
        }
        mesh
    }

    /// Resolve crease angles in metres so flattening a tyre into its unit
    /// box does not round over a sharp rim, or split a gently curved face.
    pub fn solid(solid: &eirru_core::TriangleMesh, size: Vec3, tone: f32) -> Self {
        let mut mesh = Self::default();
        let point = |i: u32| Vec3::from(solid.vertices()[i as usize]);
        let mut adjacent = vec![Vec::new(); solid.vertices().len()];
        let normal = |tri: [u32; 3]| {
            let [a, b, c] = tri.map(point);
            let n = (b - a).cross(c - a).normalize();
            (n / size).try_normalize().unwrap_or(n)
        };
        if solid.smooth() {
            for &tri in solid.triangles() {
                let n = normal(tri);
                // Corner weights make the result independent of the diagonal
                // chosen to triangulate a curved strip.
                for (j, &i) in tri.iter().enumerate() {
                    let u = (point(tri[(j + 1) % 3]) - point(i)) * size;
                    let v = (point(tri[(j + 2) % 3]) - point(i)) * size;
                    let angle = u.cross(v).length().atan2(u.dot(v));
                    adjacent[i as usize].push((n, angle));
                }
            }
        }
        for &tri in solid.triangles() {
            let n = normal(tri);
            for i in tri {
                let faces = &adjacent[i as usize];
                // Bound the work per corner even for a very large fan.
                let smooth = if faces.is_empty() || faces.len() > 128 {
                    n
                } else {
                    faces
                        .iter()
                        .copied()
                        .filter(|(v, _)| v.dot(n) > std::f32::consts::FRAC_1_SQRT_2)
                        .map(|(v, angle)| v * angle)
                        .sum()
                };
                // The shader applies the inverse scale to local normals.
                let local = (smooth * size).try_normalize().unwrap_or(n);
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertex(point(i), local, tone);
            }
        }
        mesh
    }

    pub fn prop(profile: Option<eirru_core::Profile>, tone: f32) -> Self {
        use eirru_core::Profile;
        let Some(profile) = profile else {
            return Self::gray_cube(tone);
        };
        let mut mesh = Self::default();
        if profile == Profile::Sphere {
            let rows: [[f32; 4]; 17] = std::array::from_fn(|i| {
                let (s, c) = (std::f32::consts::PI * i as f32 / 16.).sin_cos();
                let r = if i == 0 || i == 16 { 0. } else { s * 0.5 };
                [-0.5 * c, r, r, 0.]
            });
            mesh.loft(Vec3::ZERO, Quat::IDENTITY, &rows, tone);
        } else if profile == Profile::Leaf {
            mesh.loft(
                Vec3::ZERO,
                Quat::IDENTITY,
                &[
                    [-0.50, 0., 0., -0.49],
                    [-0.40, 0.085, 0.036, -0.46],
                    [-0.21, 0.34, 0.064, -0.38],
                    [0.02, 0.50, 0.078, -0.24],
                    [0.23, 0.435, 0.061, -0.026],
                    [0.39, 0.25, 0.048, 0.196],
                    [0.5, 0., 0., 0.49],
                ],
                tone,
            );
        } else {
            let a = if profile == Profile::NarrowBase {
                0.37
            } else {
                0.50
            };
            let b = if profile == Profile::NarrowTop {
                0.32
            } else {
                0.50
            };
            mesh.loft(
                Vec3::ZERO,
                Quat::IDENTITY,
                &[
                    [-0.5, 0., 0., 0.],
                    [-0.5, a - 0.015, a - 0.015, 0.],
                    [-0.485, a, a, 0.],
                    [0.485, b, b, 0.],
                    [0.5, b - 0.015, b - 0.015, 0.],
                    [0.5, 0., 0., 0.],
                ],
                tone,
            );
        }
        mesh
    }

    // Join horizontal, elliptical sections. Rows are [y, x radius, z radius, z offset]
    // ordered from bottom to top. End caps are single geometric poles.
    pub(super) fn loft(&mut self, origin: Vec3, rotation: Quat, rows: &[[f32; 4]], albedo: f32) {
        self.loft_with_sides::<32>(origin, rotation, rows, albedo);
    }

    pub(super) fn loft_with_sides<const SIDES: u32>(
        &mut self,
        origin: Vec3,
        rotation: Quat,
        rows: &[[f32; 4]],
        albedo: f32,
    ) {
        let base = self.vertices.len() as u32;
        for (row, &[_, rx, rz, _]) in rows.iter().enumerate() {
            for col in 0..SIDES {
                let (s, c) = (TAU * col as f32 / SIDES as f32).sin_cos();
                let point = |i: usize| {
                    let [y, x, z, offset] = rows[i];
                    vec3(x * c, y, offset + z * s)
                };
                let p = point(row);
                let n = if row == 0 {
                    -Vec3::Y
                } else if row == rows.len() - 1 {
                    Vec3::Y
                } else {
                    let up = (p - point(row - 1)).normalize() + (point(row + 1) - p).normalize();
                    let around = vec3(-rx * s, 0.0, rz * c);
                    up.cross(around).normalize()
                };
                self.vertex(origin + rotation * p, rotation * n, albedo);
                if row > 0 {
                    let low = base + (row as u32 - 1) * SIDES;
                    let a = low + col;
                    let b = low + (col + 1) % SIDES;
                    if row > 1 {
                        self.indices.extend([a, a + SIDES, b]);
                    }
                    if row + 1 < rows.len() {
                        self.indices.extend([b, a + SIDES, b + SIDES]);
                    }
                }
            }
        }
    }

    pub(super) fn oval(&mut self, center: Vec3, radii: Vec3, albedo: f32) {
        self.oval_with_segments::<15, 32>(center, radii, albedo);
    }

    pub(super) fn oval_with_segments<const ROWS: usize, const SIDES: u32>(
        &mut self,
        center: Vec3,
        radii: Vec3,
        albedo: f32,
    ) {
        let rows: [[f32; 4]; ROWS] = std::array::from_fn(|i| {
            let (y, r) = ((i as f32 / ((ROWS - 1) as f32 * 0.5) - 1.0) * FRAC_PI_2).sin_cos();
            let r = if i == 0 || i == ROWS - 1 { 0.0 } else { r };
            [radii.y * y, radii.x * r, radii.z * r, 0.0]
        });
        self.loft_with_sides::<SIDES>(center, Quat::IDENTITY, &rows, albedo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_solid_has_radial_sides_and_flat_end_caps() {
        let mut vertices = vec![];
        let mut triangles = vec![];
        let sides = 16;
        for z in [-0.5_f32, 0.5] {
            for i in 0..sides {
                let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
                vertices.push([c * 0.5, s * 0.5, z]);
            }
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            triangles.extend([[i, j, j + sides], [i, j + sides, i + sides]]);
            if i > 0 && j > 0 {
                triangles.extend([[0, j, i], [sides, i + sides, j + sides]]);
            }
        }
        let solid = serde_json::from_value(serde_json::json!({
            "vertices": vertices, "triangles": triangles, "smooth": true
        }))
        .unwrap();
        let scale = vec3(2., 2., 0.07);
        let mesh = Mesh::solid(&solid, scale, 0.7);
        assert_eq!(mesh.indices.len(), triangles.len() * 3);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let corners = tri.map(|i| mesh.vertices[i as usize]);
            let [a, b, c] = corners.map(|v| Vec3::from(v.position));
            let face = (b - a).cross(c - a).normalize();
            for vertex in corners {
                let p = Vec3::from(vertex.position);
                let n = (Vec3::from(vertex.normal) / scale).normalize();
                let expected = if face.z.abs() > 0.5 {
                    face
                } else {
                    p.with_z(0.).normalize()
                };
                assert!(n.dot(expected) > 0.99999);
                assert_eq!(vertex.albedo, 0.7);
            }
        }
    }

    #[test]
    fn connected_sections_have_closed_caps_and_outward_normals() {
        for smooth in [false, true] {
            let rings: Vec<Vec<_>> = [-0.5_f32, 0.1, 0.5]
                .into_iter()
                .map(|z| {
                    (0..8)
                        .map(|i| {
                            let (s, c) = (TAU * i as f32 / 8.).sin_cos();
                            let r = 0.4 - 0.2 * z;
                            [c * r, s * r, z]
                        })
                        .collect()
                })
                .collect();
            let surface =
                serde_json::from_value(serde_json::json!({"rings": rings, "smooth": smooth}))
                    .unwrap();
            let mesh = Mesh::sections(&surface, 0.7);
            assert_eq!(mesh.indices.len(), (8 * 4 + 2 * 6) * 3);
            for tri in mesh.indices.as_chunks::<3>().0 {
                let vertices = tri.map(|i| mesh.vertices[i as usize]);
                let [a, b, c] = vertices.map(|v| Vec3::from(v.position));
                let out = (b - a).cross(c - a);
                assert!(out.dot(a) > 0.);
                for v in vertices {
                    let n = Vec3::from(v.normal);
                    assert!((n.length() - 1.).abs() < 1e-5 && out.dot(n) > 0.);
                    assert_eq!(v.albedo, 0.7);
                }
            }
        }
    }

    #[test]
    fn meshes_have_consistent_winding_and_unit_normals() {
        for mesh in [Mesh::cube(), Mesh::mannequin(), Mesh::car(1.17)] {
            for vertex in &mesh.vertices {
                assert!(Vec3::from(vertex.position).is_finite());
                assert!((Vec3::from(vertex.normal).length() - 1.0).abs() < 1e-4);
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
                let pos = |v: Vertex| Vec3::from(v.position);
                let n = (pos(b) - pos(a)).cross(pos(c) - pos(a));
                let normal = Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
                assert!(
                    n.dot(normal) > 0.0,
                    "flipped or degenerate triangle {tri:?}"
                );
            }
        }
    }

    #[test]
    fn unit_cube_has_full_edges_and_separate_face_normals() {
        let mesh = Mesh::cube();
        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
        for v in mesh.vertices {
            assert_eq!(Vec3::from(v.position).abs(), Vec3::splat(0.5));
        }
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    use eirru_core::Appearance;

    #[test]
    fn reference_primitives_have_outward_facing_surfaces() {
        for mesh in [
            Mesh::reference_car(0.185),
            Mesh::director_figure(),
            Mesh::action_figure(None, 1.8),
            Mesh::reference_figure(None, 1.8, Appearance::Minimal, 0.037),
            Mesh::reference_figure(None, 1.8, Appearance::Pose, 0.037),
        ] {
            for vertex in &mesh.vertices {
                assert!((Vec3::from(vertex.normal).length() - 1.0).abs() < 1e-4);
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
                let p = |v: Vertex| Vec3::from(v.position);
                let n = (p(b) - p(a)).cross(p(c) - p(a));
                let smooth = Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
                assert!(n.dot(smooth) > 0.0, "invalid winding at {tri:?}");
            }
        }
    }
}
