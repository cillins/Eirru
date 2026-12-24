//! Edge treatments and shared-frame deformations of local parts.
use super::*;
use geometry::{Mesh, capacity, finish, validate_asset, validate_part};
use std::collections::HashMap;

fn rounded(center: V3, size: V3, r: f64, n: usize) -> Result<Value> {
    let mut core = size * 0.5 - V3::splat(r);
    if core.min_element() < -r * 1e-12 {
        return Err(invalid("radius", "cannot exceed half the shortest edge"));
    }
    // Merge coincident rings when the radius is half of an edge.
    core = core.map(|v| if v < r * 1e-8 { 0. } else { v });
    let grid = core.to_array().map(|h| {
        let side: Vec<_> = (0..=n).map(|i| h + r * i as f64 / n as f64).collect();
        side.iter()
            .rev()
            .filter(|&&v| v > 0.)
            .map(|v| -v)
            .chain(side.iter().copied())
            .collect::<Vec<_>>()
    });
    let mut index = HashMap::new();
    let mut m = Mesh {
        smooth: n > 1,
        ..Default::default()
    };
    for k in 0..3 {
        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
        for face in [0, grid[k].len() - 1] {
            for i in 0..grid[u].len() - 1 {
                for j in 0..grid[v].len() - 1 {
                    let mut quad =
                        [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(x, y)| {
                            let mut key = [0; 3];
                            key[k] = face;
                            key[u] = x;
                            key[v] = y;
                            *index.entry(key).or_insert_with(|| {
                                let p = V3::from_array(std::array::from_fn(|a| grid[a][key[a]]));
                                let base = p.clamp(-core, core);
                                let delta = p - base;
                                let length = if n == 1 {
                                    delta.abs().element_sum()
                                } else {
                                    delta.length()
                                };
                                m.vertices.push(base + delta * (r / length));
                                m.vertices.len() - 1
                            })
                        });
                    if face == 0 {
                        quad.reverse()
                    }
                    let [a, b, c, d] = quad;
                    m.faces.extend([[a, b, c], [a, c, d]]);
                }
            }
        }
    }
    m.solid(center)
}

pub(super) fn round_box(a: Args<'_>) -> Result<Value> {
    let mut part = rounded(
        a.xyz("center")?,
        a.size()?,
        a.pos("radius")?,
        a.integer("segments", 3, 1, 16)?,
    )?;
    copy_fields(&mut part, a.0, &["yaw_deg", "rotation_deg"]);
    finish(a, part)
}

pub(super) fn bevel(a: Args<'_>) -> Result<Value> {
    let obj = a.req("obj")?;
    let width = a.pos("width")?;
    let segments = a.integer("segments", 1, 1, 16)?;
    let change = |v: &Value| -> Result<Value> {
        let part = Args(v);
        if ["kind", "mesh", "profile", "surface"]
            .iter()
            .any(|k| part.get(k).is_some())
        {
            return Err(invalid(
                "obj",
                "bevel a plain local box or a 2D outline before extrusion",
            ));
        }
        let mut result = rounded(part.v("center")?, part.size()?, width, segments)?;
        copy_fields(&mut result, v, &["yaw_deg", "rotation_deg"]);
        finish(part, result)
    };
    if obj.is_object() {
        return change(obj);
    }
    if obj[0].is_object() {
        let mut out = Group::default();
        for p in flat(obj, "obj")? {
            out.push(change(p)?)?;
        }
        return Ok(Value::Array(out.items));
    }
    let points = solids::polygon(read(obj, "obj")?, "obj")?;
    let n = points.len();
    let mut result = Vec::new();
    let mut trims = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        let u = (points[(i + n - 1) % n] - p).normalize();
        let v = (points[(i + 1) % n] - p).normalize();
        let dot = u.dot(v);
        if dot <= -1. + 1e-12 {
            trims.push(0.);
            result.push(p);
            continue;
        }
        if dot >= 1. - 1e-12 {
            return Err(invalid("obj", "cannot bevel a reversing edge"));
        }
        let trim = if segments == 1 {
            width
        } else {
            width * ((1. + dot) / (1. - dot)).sqrt()
        };
        trims.push(trim);
        let (a, b) = (p + u * trim, p + v * trim);
        result.push(a);
        if segments > 1 {
            let center = p + (u + v) * (trim / (1. + dot));
            let (x, y) = (a - center, b - center);
            let angle = x.perp_dot(y).atan2(x.dot(y));
            for j in 1..segments {
                let theta = x.y.atan2(x.x) + angle * j as f64 / segments as f64;
                result.push(center + width * V2::from_angle(theta));
            }
        }
        result.push(b);
    }
    for (i, &v) in points.iter().enumerate() {
        let j = (i + n - 1) % n;
        if trims[i] + trims[j] > v.distance(points[j]) + 1e-10 {
            return Err(invalid("width", format!("bevels overlap before point {i}")));
        }
    }
    let contour = result
        .iter()
        .enumerate()
        .filter_map(|(i, &p)| {
            (p.distance(result[(i + result.len() - 1) % result.len()]) > 1e-10).then_some(p)
        })
        .collect();
    Ok(json!(solids::polygon(contour, "bevel")?))
}

// Slice triangles before bending. Shared edge/plane intersections must
// retain one index, otherwise the adjacent strips open along the cut.
fn split(m: &mut Mesh, k: usize, cuts: &[f64], eps: f64) -> Result<()> {
    let mut cache = HashMap::new();
    let mut faces = Vec::new();
    let mut fan = |poly: &[usize]| {
        if poly.len() >= 3 {
            faces.extend(poly[1..].windows(2).map(|w| [poly[0], w[0], w[1]]));
        }
        capacity(0, faces.len())
    };
    for face in &m.faces {
        let coords = face.map(|i| m.vertices[i][k]);
        let lo = coords.into_iter().fold(f64::INFINITY, f64::min);
        let hi = coords.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let mut poly = face.to_vec();
        for (i, &plane) in cuts.iter().enumerate() {
            if plane <= lo + eps {
                continue;
            }
            if plane >= hi - eps {
                break;
            }
            let (mut before, mut after) = (Vec::new(), Vec::new());
            for (j, &a) in poly.iter().enumerate() {
                let b = poly[(j + poly.len() - 1) % poly.len()];
                let (x, y) = (m.vertices[a][k] - plane, m.vertices[b][k] - plane);
                if x.min(y) < -eps && x.max(y) > eps {
                    let id = *cache.entry((a.min(b), a.max(b), i)).or_insert_with(|| {
                        let v = m.vertices[a] + (m.vertices[b] - m.vertices[a]) * (x / (x - y));
                        m.vertices.push(v);
                        m.vertices.len() - 1
                    });
                    capacity(m.vertices.len(), 0)?;
                    before.push(id);
                    after.push(id);
                }
                if x <= eps {
                    before.push(a);
                }
                if x >= -eps {
                    after.push(a);
                }
            }
            fan(&before)?;
            poly = after;
        }
        fan(&poly)?;
    }
    m.faces = faces;
    m.smooth = true;
    Ok(())
}

fn deform(obj: &Value, k: usize, cuts: &[f64], eps: f64, map: impl Fn(V3) -> V3) -> Result<Value> {
    let change = |v: &Value| -> Result<Value> {
        if v.get("kind").is_some() {
            return Err(invalid(
                "obj",
                "deform local parts or an asset before instancing",
            ));
        }
        let mut mesh = Mesh::part(v)?;
        if !cuts.is_empty() {
            split(&mut mesh, k, cuts, eps)?;
        }
        for p in &mut mesh.vertices {
            *p = map(*p);
        }
        let mut out = mesh.solid(V3::ZERO)?;
        copy_fields(&mut out, v, &["id", "tone", "tint", "detail"]);
        if out.get("id").is_none() {
            out["id"] = json!("part");
        }
        validate_part(&out)?;
        Ok(out)
    };
    let asset = obj["schema"] == eirru_core::ASSET_SCHEMA;
    if !asset && !obj.is_array() {
        return change(obj);
    }
    if asset {
        validate_asset(obj)?;
    }
    let mut parts = Group::default();
    for v in flat(if asset { &obj["parts"] } else { obj }, "obj")? {
        parts.push(change(v)?)?;
    }
    if !asset {
        return Ok(Value::Array(parts.items));
    }
    let mut result = obj.clone();
    result["parts"] = Value::Array(parts.items);
    if let Some(anchors) = result.get_mut("anchors").and_then(Value::as_object_mut) {
        for anchor in anchors.values_mut() {
            let p = Args(anchor).v("position")?;
            let (s, c) = Args(anchor).num("yaw_deg", 0.)?.to_radians().sin_cos();
            let dir = map(p + V3::new(s, 0., c) * 1e-5) - map(p);
            anchor["position"] = json!(map(p));
            anchor["yaw_deg"] = json!(dir.x.atan2(dir.z).to_degrees());
        }
    }
    validate_asset(&result)?;
    Ok(result)
}

pub(super) fn taper(a: Args<'_>) -> Result<Value> {
    let obj = a.req("obj")?;
    let k = a.axis("y")?;
    let (u, v) = cross_axes(k);
    let f = if a.req("factor")?.is_number() {
        V2::splat(a.pos("factor")?)
    } else {
        a.val("factor")?
    };
    if f.min_element() <= 0. {
        return Err(invalid("factor", "expected a positive number or pair"));
    }
    let frame = layout::measure(obj)?;
    let span = positive(frame.size()[k], "obj")?;
    let center = frame.center();
    deform(obj, k, &[], 0., |mut p| {
        let t = (p[k] - frame.min[k]) / span;
        p[u] += (p[u] - center[u]) * t * (f.x - 1.);
        p[v] += (p[v] - center[v]) * t * (f.y - 1.);
        p
    })
}

pub(super) fn bend(a: Args<'_>) -> Result<Value> {
    let obj = a.req("obj")?;
    let k = a.axis("x")?;
    let j = axis(a.string("toward", "y")?, "toward")?;
    let segments = a.integer("segments", 24, 2, 128)?;
    let degrees = a.number("angle_deg")?;
    if k == j || degrees.abs() >= 360. || degrees.abs() / segments as f64 >= 90. {
        return Err(invalid(
            "angle_deg",
            "use distinct axes, under 360 degrees and under 90 degrees per segment",
        ));
    }
    let frame = layout::measure(obj)?;
    if degrees == 0. {
        return Ok(obj.clone());
    }
    let span = positive(frame.size()[k], "obj")?;
    let center = frame.center();
    let curvature = degrees.to_radians() / span;
    if curvature.abs() * frame.size()[j] * 0.5 >= 1. {
        return Err(invalid(
            "angle_deg",
            "bend collapses the inner edge, reduce angle or thickness",
        ));
    }
    if curvature == 0. || !curvature.recip().is_finite() {
        return Ok(obj.clone());
    }
    let cuts: Vec<_> = (1..segments)
        .map(|i| frame.min[k] + span * i as f64 / segments as f64)
        .collect();
    deform(obj, k, &cuts, span * 1e-8, |mut p| {
        let theta = (p[k] - center[k]) * curvature;
        let v = p[j] - center[j];
        p[k] = center[k] + theta.sin() * (curvature.recip() - v);
        p[j] = center[j] + 2. * (theta * 0.5).sin().powi(2) / curvature + v * theta.cos();
        p
    })
}
