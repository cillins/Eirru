//! Shared part geometry. Work in metres (f64) until serializing normalized
//! vertices, then validate against the renderer's f32 asset contract.
use super::*;
use eirru_core::{Asset, TriangleMesh};
use glam::DMat3 as Mat;
use std::f64::consts::TAU;

pub(super) fn rotation(angles: V3) -> Mat {
    Mat::from_rotation_y(angles.y.to_radians())
        * Mat::from_rotation_x(angles.x.to_radians())
        * Mat::from_rotation_z(angles.z.to_radians())
}

pub(super) fn orientation(a: Args<'_>) -> Result<Mat> {
    Ok(rotation(
        a.xyz("rotation_deg")? + V3::Y * a.num("yaw_deg", 0.)?,
    ))
}

pub(super) fn angles(m: Mat) -> V3 {
    let len = m.x_axis.y.hypot(m.y_axis.y);
    let (yaw, roll) = if len < 1e-10 {
        ((-m.x_axis.z).atan2(m.x_axis.x), 0.)
    } else {
        (m.z_axis.x.atan2(m.z_axis.z), m.x_axis.y.atan2(m.y_axis.y))
    };
    V3::new(
        (-m.z_axis.y).atan2(len).to_degrees(),
        yaw.to_degrees(),
        roll.to_degrees(),
    )
}

pub(super) fn validate_asset(v: &Value) -> Result<()> {
    check_size(v, "asset")?;
    Asset::parse(&serde_json::to_vec(v).expect("JSON value"))?;
    Ok(())
}

pub(super) fn validate_part(v: &Value) -> Result<()> {
    validate_asset(
        &json!({"schema":eirru_core::ASSET_SCHEMA,"id":"local","version":1,"label":"local","parts":[v]}),
    )
}

pub(super) fn finish(a: Args<'_>, mut part: Value) -> Result<Value> {
    part["id"] = json!(a.id("part")?);
    copy_fields(&mut part, a.0, &["tone", "tint", "detail"]);
    validate_part(&part)?;
    Ok(part)
}

#[derive(Default)]
pub(super) struct Mesh {
    pub vertices: Vec<V3>,
    pub faces: Vec<[usize; 3]>,
    pub smooth: bool,
}

pub(super) fn capacity(n: usize, faces: usize) -> Result<()> {
    if n > TriangleMesh::MAX_VERTICES || faces > TriangleMesh::MAX_TRIANGLES {
        return Err(limit(
            "mesh",
            "reduce subdivisions (8192 vertices and 16384 triangles per part)",
        ));
    }
    Ok(())
}

fn normalize(points: &mut [V3], at: V3) -> Result<Value> {
    let mut min = V3::INFINITY;
    let mut max = V3::NEG_INFINITY;
    for &p in points.iter() {
        if !p.is_finite() {
            return Err(invalid("points", "non-finite coordinate"));
        }
        min = min.min(p);
        max = max.max(p);
    }
    let size = valid_size(max - min)?;
    let center = min + size * 0.5 + at;
    for p in points {
        *p = (*p - min) / size - V3::splat(0.5);
    }
    Ok(json!({"center":center,"size":size}))
}

impl Mesh {
    pub fn solid(mut self, at: V3) -> Result<Value> {
        capacity(self.vertices.len(), self.faces.len())?;
        let mut geo = normalize(&mut self.vertices, at)?;
        geo["mesh"] = json!({"vertices":self.vertices,"triangles":self.faces,"smooth":self.smooth});
        Ok(geo)
    }

    pub fn sections(rows: Vec<Vec<V3>>, closed: bool, smooth: bool) -> Result<Value> {
        let width = rows[0].len();
        let mut vertices: Vec<_> = rows.into_iter().flatten().collect();
        capacity(vertices.len(), 0)?;
        if closed {
            let faces = join(&indices(vertices.len() / width, width), true);
            Self {
                vertices,
                faces,
                smooth,
            }
            .solid(V3::ZERO)
        } else {
            let mut geo = normalize(&mut vertices, V3::ZERO)?;
            geo["surface"] =
                json!({"rings":vertices.chunks(width).collect::<Vec<_>>(),"smooth":smooth});
            Ok(geo)
        }
    }

    // Read unit geometry from user JSON. Never index externally supplied
    // triangles without checking their bounds, even for a measurement.
    fn local(a: Args<'_>) -> Result<Self> {
        if ["profile", "mesh", "surface"]
            .iter()
            .filter(|k| a.get(k).is_some())
            .count()
            > 1
        {
            return Err(invalid(
                "obj",
                "choose only one of mesh, surface or profile",
            ));
        }
        if let Some(v) = a.get("mesh") {
            let m = Args(v);
            capacity(m.list("vertices")?.len(), m.list("triangles")?.len())?;
            let vertices: Vec<V3> = m.val("vertices")?;
            let faces: Vec<[usize; 3]> = m.val("triangles")?;
            if vertices.len() < 4
                || faces.len() < 4
                || faces.iter().flatten().any(|&i| i >= vertices.len())
            {
                return Err(invalid("mesh", "invalid mesh size or triangle index"));
            }
            return Ok(Self {
                vertices,
                faces,
                smooth: m.opt("smooth", false)?,
            });
        }
        if let Some(v) = a.get("surface") {
            let s = Args(v);
            let rows: Vec<Vec<V3>> = s.val("rings")?;
            let width = rows.first().map_or(0, Vec::len);
            if !(2..=512).contains(&rows.len())
                || !(3..=64).contains(&width)
                || rows.iter().any(|r| r.len() != width)
            {
                return Err(invalid(
                    "surface.rings",
                    "expected matching rings of 3..64 vertices",
                ));
            }
            capacity(rows.len() * width, 0)?;
            return Ok(Self {
                faces: join(&indices(rows.len(), width), false),
                vertices: rows.into_iter().flatten().collect(),
                smooth: s.opt("smooth", false)?,
            });
        }
        primitive(a.string("profile", "")?)
    }

    pub fn part(obj: &Value) -> Result<Self> {
        let a = Args(obj);
        let center = a.v("center")?;
        let size = a.size()?;
        let rot = orientation(a)?;
        let mut m = Self::local(a)?;
        for p in &mut m.vertices {
            if !p.is_finite() || p.abs().max_element() > 0.500001 {
                return Err(invalid("vertices", "expected normalized part coordinates"));
            }
            *p = center + rot * (*p * size);
        }
        Ok(m)
    }
}

fn indices(count: usize, width: usize) -> Vec<Vec<usize>> {
    (0..count)
        .map(|i| (i * width..(i + 1) * width).collect())
        .collect()
}

// A collapsed ring repeats its single vertex. Omitting the corresponding
// half-quads gives a triangle fan with no zero-area faces at a pole.
pub(super) fn join(rows: &[Vec<usize>], closed: bool) -> Vec<[usize; 3]> {
    let mut faces = Vec::new();
    let n = rows.len();
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (&rows[i], &rows[(i + 1) % n]);
        for j in 0..a.len() {
            let k = (j + a.len() - 1) % a.len();
            if a[k] != a[j] {
                faces.push([a[k], a[j], b[j]])
            }
            if b[k] != b[j] {
                faces.push([a[k], b[j], b[k]])
            }
        }
    }
    if !closed {
        let first: Vec<_> = rows[0].iter().copied().rev().collect();
        for end in [&first, &rows[n - 1]] {
            if end[0] != end[1] {
                for edge in end[1..].windows(2) {
                    faces.push([end[0], edge[0], edge[1]])
                }
            }
        }
    }
    faces
}

fn primitive(profile: &str) -> Result<Mesh> {
    let sections = match profile {
        "" => {
            let mut vertices = Vec::new();
            for z in [-0.5, 0.5] {
                for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    vertices.push(V3::new(x, y, z));
                }
            }
            return Ok(Mesh {
                vertices,
                faces: join(&indices(2, 4), false),
                smooth: false,
            });
        }
        "leaf" => vec![
            (-0.5, 0., 0., -0.49),
            (-0.4, 0.085, 0.036, -0.46),
            (-0.21, 0.34, 0.064, -0.38),
            (0.02, 0.5, 0.078, -0.24),
            (0.23, 0.435, 0.061, -0.026),
            (0.39, 0.25, 0.048, 0.196),
            (0.5, 0., 0., 0.49),
        ],
        "sphere" => (0..=16)
            .map(|i| {
                let a = TAU * i as f64 / 32.;
                let r = if i == 0 || i == 16 { 0. } else { 0.5 * a.sin() };
                (-0.5 * a.cos(), r, r, 0.)
            })
            .collect(),
        "cylinder" | "narrow_top" | "narrow_base" => {
            let a = if profile == "narrow_base" { 0.37 } else { 0.5 };
            let b = if profile == "narrow_top" { 0.32 } else { 0.5 };
            vec![
                (-0.5, 0., 0., 0.),
                (-0.5, a - 0.015, a - 0.015, 0.),
                (-0.485, a, a, 0.),
                (0.485, b, b, 0.),
                (0.5, b - 0.015, b - 0.015, 0.),
                (0.5, 0., 0., 0.),
            ]
        }
        _ => return Err(invalid("profile", "unsupported primitive profile")),
    };
    let mut vertices = Vec::new();
    let mut rows = Vec::new();
    for (y, rx, rz, dz) in sections {
        let start = vertices.len();
        let count = if rx == 0. { 1 } else { 32 };
        for i in 0..count {
            let a = -TAU * i as f64 / 32.;
            vertices.push(V3::new(rx * a.cos(), y, dz + rz * a.sin()));
        }
        rows.push((0..32).map(|i| start + i % count).collect());
    }
    Ok(Mesh {
        vertices,
        faces: join(&rows, false),
        smooth: true,
    })
}
