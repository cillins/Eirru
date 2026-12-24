use super::*;
use geometry::{Mesh, finish};
use std::f64::consts::TAU;

// Two-dimensional paths are XZ. Promote them only while doing vector math.
pub(super) fn path(a: Args<'_>, key: &str, allow_2d: bool) -> Result<(Vec<V3>, bool)> {
    let points = a.list(key)?;
    if !(2..=4096).contains(&points.len()) {
        return Err(invalid(key, "expected 2..4096 path points"));
    }
    let flat = allow_2d && array(&points[0], key)?.len() == 2;
    let mut out: Vec<V3> = Vec::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        let here = format!("{key}[{i}]");
        let q = if flat {
            let [x, z] = read(p, &here)?;
            V3::new(x, 0., z)
        } else {
            vector(p, &here)?
        };
        if !q.as_vec3().is_finite() || out.last().is_some_and(|v| v.distance(q) < 1e-10) {
            return Err(invalid(
                here,
                "each point must be finite and distinct from its predecessor",
            ));
        }
        out.push(q);
    }
    Ok((out, flat))
}

fn output(points: Vec<V3>, flat: bool) -> Result<Value> {
    if points.iter().any(|p| !p.as_vec3().is_finite()) {
        return Err(invalid("path", "result exceeds finite coordinate range"));
    }
    Ok(if flat {
        Value::Array(points.iter().map(|p| json!([p.x, p.z])).collect())
    } else {
        json!(points)
    })
}

pub(super) fn curve(a: Args<'_>) -> Result<Value> {
    let steps = a.integer("steps", 8, 1, 4095)?;
    let (mut p, flat) = path(a, "points", true)?;
    if a.opt("closed", false)? && p.first() != p.last() {
        if p[0].distance(p[p.len() - 1]) < 1e-10 {
            return Err(invalid(
                "points",
                "repeat the exact first point for a closed curve",
            ));
        }
        p.push(p[0]);
    }
    let n = p.len() - 1;
    let closed = p[0] == p[n];
    if closed && !p.iter().any(|q| *q != p[0] && *q != p[1]) {
        return Err(invalid("points", "a loop needs three distinct points"));
    }
    if steps * n >= 4096 {
        return Err(limit(
            "steps",
            "reduce steps or points to at most 4096 samples",
        ));
    }
    // Centripetal Catmull-Rom, using one-sided slopes at open ends.
    let dt: Vec<_> = p.windows(2).map(|w| w[0].distance(w[1]).sqrt()).collect();
    let slope = |i: usize| (p[i + 1] - p[i]) / dt[i];
    let tangent = |i: usize| {
        if !closed && (i == 0 || i == n) {
            return slope(i.min(n - 1));
        }
        let (l, r) = ((i + n - 1) % n, i % n);
        (dt[r] * slope(l) + dt[l] * slope(r)) / (dt[l] + dt[r])
    };
    let mut out = Vec::with_capacity(n * steps + 1);
    for i in 0..n {
        let (u, v) = (tangent(i), tangent(i + 1));
        for j in 0..steps {
            let t = j as f64 / steps as f64;
            let s = t * t * (3. - 2. * t);
            out.push(
                (1. - s) * p[i] + s * p[i + 1] + dt[i] * t * (1. - t) * ((1. - t) * u - t * v),
            );
        }
    }
    out.push(p[n]);
    output(out, flat)
}

pub(super) fn offset(a: Args<'_>) -> Result<Value> {
    let (p, flat) = path(a, "path", true)?;
    let distance = a.number("distance")?;
    let miter = a.num("miter_limit", 4.)?;
    if miter < 1. {
        return Err(invalid("miter_limit", "expected a limit of at least 1"));
    }
    if distance == 0. {
        return output(p, flat);
    }
    let n = p.len() - 1;
    let closed = p[0] == p[n];
    let normals = p
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            unit(V3::Y.cross(w[1] - w[0]), &format!("path[{i}]")).map_err(|_| {
                invalid(
                    format!("path[{i}]"),
                    "vertical segment has no horizontal side",
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut out = Vec::with_capacity(n + 1);
    for (i, v) in p.into_iter().enumerate() {
        let prev = normals[if i == 0 && closed {
            n - 1
        } else {
            i.saturating_sub(1)
        }];
        let next = normals[if i == n && closed { 0 } else { i.min(n - 1) }];
        let scale = 1. + prev.dot(next);
        if scale < 1e-12 || (2. / scale).sqrt() > miter + 1e-10 {
            return Err(invalid(
                format!("path[{i}]"),
                "offset exceeds miter_limit, widen the turn",
            ));
        }
        out.push(v + distance * (prev + next) / scale);
    }
    for (i, w) in out.windows(2).enumerate() {
        if V3::Y.cross(w[1] - w[0]).dot(normals[i]) <= 1e-10 {
            return Err(invalid(
                format!("path[{i}]"),
                "offset folds, reduce distance or widen the turn",
            ));
        }
    }
    output(out, flat)
}

fn contour(a: Args<'_>, n: usize, round: bool) -> Result<Vec<V2>> {
    if !(2..=512).contains(&n) {
        return Err(invalid("sections", "expected 2..512 sections"));
    }
    if !round {
        return Ok(vec![
            V2::new(-0.5, -0.5),
            V2::new(0.5, -0.5),
            V2::new(0.5, 0.5),
            V2::new(-0.5, 0.5),
        ]);
    }
    let sides = a.integer("sides", 16, 3, 64)?;
    geometry::capacity(n * sides, 0)?;
    Ok((0..sides)
        .map(|j| V2::from_angle(TAU * j as f64 / sides as f64) * 0.5)
        .collect())
}

pub(super) fn loft(a: Args<'_>) -> Result<Value> {
    let k = a.axis("y")?;
    let round = match a.string("profile", "rect")? {
        "ellipse" => true,
        "rect" => false,
        _ => return Err(invalid("profile", "expected rect or ellipse")),
    };
    let sections = a.list("sections")?;
    let mut ring = contour(a, sections.len(), round)?;
    if k == 1 {
        ring.reverse();
    }
    let mut rows = Vec::new();
    let mut prev = f64::NEG_INFINITY;
    for (i, row) in sections.iter().enumerate() {
        let here = format!("sections[{i}]");
        let data: Vec<f64> = read(row, &here)?;
        if !matches!(data.len(), 3 | 5) || data[0] <= prev || data[1].min(data[2]) <= 0. {
            return Err(invalid(
                here,
                "expected [increasing position, positive width, positive depth, optional du, dv]",
            ));
        }
        prev = data[0];
        let shift = if data.len() == 5 {
            V2::new(data[3], data[4])
        } else {
            V2::ZERO
        };
        rows.push(
            ring.iter()
                .map(|&v| insert(k, prev, shift + v * V2::new(data[1], data[2])))
                .collect(),
        );
    }
    finish(a, Mesh::sections(rows, false, round)?)
}

pub(super) fn sweep(a: Args<'_>) -> Result<Value> {
    tube(a, a.opt("closed", false)?)
}
pub(super) fn sweep_closed(a: Args<'_>) -> Result<Value> {
    tube(a, true)
}

fn tube(a: Args<'_>, mut closed: bool) -> Result<Value> {
    let (mut p, _) = path(a, "path", false)?;
    if p.first() == p.last() {
        closed = true;
        p.pop();
    }
    let n = p.len();
    if closed && n < 3 {
        return Err(invalid(
            "path",
            "a closed sweep needs three distinct points",
        ));
    }
    let round = a.req("profile")?.is_number();
    let dimensions = if round {
        V2::splat(a.pos("profile")?)
    } else {
        a.val("profile")?
    };
    if dimensions.min_element() <= 0. {
        return Err(invalid(
            "profile",
            "expected a positive diameter or [width,height]",
        ));
    }
    let ring = contour(a, n, round)?;
    let mut lengths = Vec::new();
    let mut dirs = Vec::new();
    for i in 0..if closed { n } else { n - 1 } {
        let delta = p[(i + 1) % n] - p[i];
        dirs.push(unit(delta, "path")?);
        lengths.push(delta.length());
    }
    let mut d = dirs[if closed { n - 1 } else { 0 }];
    let mut right = unit(a.opt("up", V3::Y)?, "up")?.cross(d);
    if right.length() < 1e-8 {
        right = if d.z.abs() < 0.9 { -V3::Z } else { V3::Y }.cross(d)
    }
    right = unit(right, "path")?;
    let mut frames = Vec::new();
    for i in 0..n {
        let next = dirs.get(i).copied().unwrap_or(d);
        let bisector = d + next;
        if bisector.length() < 1e-6 {
            return Err(invalid(
                format!("path[{i}]"),
                "sweep reverses, widen the bend",
            ));
        }
        let normal = bisector.normalize();
        frames.push((d, right, normal));
        // Parallel transport keeps the cross-section stable across turns.
        right = unit(
            right - normal * (right.dot(next) / normal.dot(next)),
            "path",
        )?;
        d = next;
    }
    // Cancel residual twist around a non-planar loop by arc length.
    let twist = if closed {
        let start = frames[0].1;
        d.dot(right.cross(start)).atan2(right.dot(start)) / lengths.iter().sum::<f64>()
    } else {
        0.
    };
    let mut run = 0.;
    let mut rings = Vec::<Vec<V3>>::new();
    for (i, (d, r, normal)) in frames.into_iter().enumerate() {
        let (s, c) = (run * twist).sin_cos();
        let right = r * c + d.cross(r) * s;
        let up = d.cross(right);
        rings.push(
            ring.iter()
                .map(|v| {
                    let v = *v * dimensions;
                    let offset = v.x * right + v.y * up;
                    p[i] + (offset - d * (offset.dot(normal) / d.dot(normal)))
                })
                .collect(),
        );
        if i < lengths.len() {
            run += lengths[i];
        }
    }
    for (i, d) in dirs.iter().enumerate() {
        if rings[i]
            .iter()
            .zip(&rings[(i + 1) % n])
            .any(|(a, b)| (*b - *a).dot(*d) <= 0.)
        {
            return Err(invalid(
                format!("path[{i}]"),
                "sweep folds, widen the bend or reduce the profile",
            ));
        }
    }
    finish(a, Mesh::sections(rings, closed, round)?)
}
