//! 2D contours, clipped extrusions and solids of revolution.
use super::*;
use geometry::{Mesh, capacity, finish, join};
use std::{
    collections::{HashMap, HashSet},
    f64::consts::TAU,
};

fn snap(p: V2) -> V2 {
    p.map(|v| (v * 1e9).round_ties_even() / 1e9)
}

pub(super) fn opening(a: Args<'_>) -> Result<Value> {
    let shape = a.string("shape", "rect")?;
    let (width, height) = match shape {
        "rect" | "arch" if a.get("radius").is_none() => (a.pos("width")?, a.pos("height")?),
        "circle" if a.get("width").is_none() && a.get("height").is_none() => {
            let d = a.pos("radius")? * 2.;
            (d, d)
        }
        _ => {
            return Err(invalid(
                "shape",
                "use rect or arch with width and height, or circle with radius",
            ));
        }
    };
    let center = snap(a.opt("center", V2::new(0., height / 2.))?);
    let (r, h) = (width / 2., height / 2.);
    let mut out = vec![center + V2::new(-r, -h), center + V2::new(r, -h)];
    if shape == "rect" {
        out.extend([center + V2::new(r, h), center + V2::new(-r, h)]);
    } else {
        let sides = a.integer("sides", 48, 8, 128)?;
        if sides % 4 != 0 {
            return Err(invalid("sides", "use a multiple of four in 8..128"));
        }
        let rise = r.min(height);
        if shape == "circle" || rise == height {
            out.clear();
        }
        let count = if shape == "circle" {
            sides
        } else {
            sides / 2 + 1
        };
        for j in 0..count {
            let (s, c) = (TAU * j as f64 / sides as f64).sin_cos();
            out.push(snap(center + V2::new(r * c, h - rise + rise * s)));
        }
    }
    Ok(json!(polygon(out, "opening")?))
}

fn edges<T: Copy>(points: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}

fn turn(a: V2, b: V2, p: V2) -> f64 {
    (b - a).perp_dot(p - a)
}
fn intersects(a: V2, b: V2, c: V2, d: V2) -> bool {
    !a.max(b).cmplt(c.min(d)).any()
        && !c.max(d).cmplt(a.min(b)).any()
        && turn(a, b, c) * turn(a, b, d) <= 0.
        && turn(c, d, a) * turn(c, d, b) <= 0.
}

pub(super) fn polygon(mut p: Vec<V2>, key: &str) -> Result<Vec<V2>> {
    for v in &mut p {
        if !v.as_vec2().is_finite() {
            return Err(invalid(key, "point exceeds scene range"));
        }
        *v = snap(*v);
    }
    if !p.is_empty() && p.first() == p.last() {
        p.pop();
    }
    if !(3..=512).contains(&p.len()) || p.iter().enumerate().any(|(i, v)| p[..i].contains(v)) {
        return Err(invalid(
            key,
            "use 3..512 distinct points in perimeter order",
        ));
    }
    let mut area = 0.;
    for (i, (a, b)) in edges(&p).enumerate() {
        area += turn(p[0], a, b);
        for (c, d) in edges(&p).skip(i + 1) {
            if b != c && a != d && intersects(a, b, c, d) {
                return Err(invalid(key, "contour crosses itself"));
            }
        }
    }
    if area == 0. {
        return Err(invalid(key, "contour has no area"));
    }
    if area < 0. {
        p.reverse()
    }
    Ok(p)
}

pub(super) fn revolve(a: Args<'_>) -> Result<Value> {
    let k = a.axis("y")?;
    let sides = a.integer("sides", 32, 3, 64)?;
    let mut profile = a
        .val::<Vec<V2>>("profile")?
        .into_iter()
        .map(snap)
        .collect::<Vec<_>>();
    if profile.len() < 2 || profile.iter().any(|p| p.x < 0.) {
        return Err(invalid(
            "profile",
            "provide at least two [nonnegative radius, position] pairs",
        ));
    }
    if !a.opt("closed", false)? && profile.first() != profile.last() {
        let (lo, hi) = (profile[0], profile[profile.len() - 1]);
        if lo.x != 0. {
            profile.insert(0, V2::new(0., lo.y))
        }
        if hi.x != 0. {
            profile.push(V2::new(0., hi.y))
        }
    }
    let profile = polygon(profile, "profile")?;
    let poles = profile.iter().filter(|p| p.x == 0.).count();
    if poles != 0 && (poles != 2 || !edges(&profile).any(|(a, b)| a.x == 0. && b.x == 0.)) {
        return Err(invalid(
            "profile",
            "touch the axis only at both ends or use a closed hollow profile",
        ));
    }
    capacity((profile.len() - poles) * sides + poles, 0)?;
    let mut m = Mesh {
        smooth: a.opt("smooth", true)?,
        ..Default::default()
    };
    let mut rows = Vec::new();
    for p in profile {
        let count = if p.x == 0. { 1 } else { sides };
        let start = m.vertices.len();
        for j in 0..count {
            let angle = TAU * j as f64 / sides as f64;
            let uv = p.x * V2::from_angle(if k == 1 { -angle } else { angle });
            m.vertices.push(insert(k, p.y, uv));
        }
        rows.push((0..sides).map(|j| start + j % count).collect());
    }
    m.faces = join(&rows, true);
    finish(a, m.solid(a.xyz("at")?)?)
}

#[derive(Clone, Copy)]
struct Edge {
    contour: usize,
    a: V2,
    b: V2,
}

impl Edge {
    fn x(self, y: f64) -> f64 {
        if y == self.a.y {
            return self.a.x;
        }
        if y == self.b.y {
            return self.b.x;
        }
        self.a.x + (self.b.x - self.a.x) * ((y - self.a.y) / (self.b.y - self.a.y))
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-11 + f64::EPSILON * 64. * a.abs().max(b.abs())
}
fn unique(v: &mut Vec<f64>) {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| near(*a, *b));
}

// Split at vertices and proper crossings. Within a horizontal band the
// order of the edges is fixed, including when two openings overlap.
fn cap(contours: &[Vec<V2>]) -> Result<(Vec<V2>, Vec<[usize; 3]>)> {
    let mut levels = Vec::new();
    let mut sides = Vec::new();
    for (contour, p) in contours.iter().enumerate() {
        for (a, b) in edges(p) {
            levels.push(a.y);
            if a.y != b.y {
                sides.push(Edge { contour, a, b })
            }
        }
    }
    for (i, &Edge { a, b, contour }) in sides.iter().enumerate() {
        for &Edge {
            a: c,
            b: d,
            contour: other,
        } in &sides[i + 1..]
        {
            if contour == other {
                continue;
            }
            let (f, g) = (turn(c, d, a), turn(c, d, b));
            if f * g < 0. && turn(a, b, c) * turn(a, b, d) < 0. {
                levels.push(a.y + (b.y - a.y) * (f / (f - g)));
            }
        }
    }
    unique(&mut levels);
    if levels.len() > 4096 {
        return Err(limit("openings", "too many contour crossings"));
    }
    let mut rows = vec![Vec::new(); levels.len()];
    let mut strips = Vec::new();
    let mut used = vec![false; contours.len()];
    for (i, bounds) in levels.windows(2).enumerate() {
        let mid = (bounds[0] + bounds[1]) / 2.;
        let mut events: Vec<_> = sides
            .iter()
            .copied()
            .filter(|e| e.a.y.min(e.b.y) < mid && mid < e.a.y.max(e.b.y))
            .map(|e| (e.x(mid), e))
            .collect();
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut inside = HashSet::new();
        for pair in events.windows(2) {
            let (x, left) = pair[0];
            let (end, right) = pair[1];
            if !inside.insert(left.contour) {
                inside.remove(&left.contour);
            }
            if near(x, end) || !inside.contains(&0) {
                continue;
            }
            for &j in &inside {
                used[j] = true;
            }
            if inside.len() != 1 {
                continue;
            }
            let mut strip = [[0.; 2]; 2];
            for (j, &y) in bounds.iter().enumerate() {
                strip[j] = [left.x(y), right.x(y)];
                rows[i + j].extend(strip[j]);
            }
            strips.push((i, strip));
            if strips.len() > 8192 {
                return Err(limit("openings", "simplify contour or openings"));
            }
        }
    }
    for (j, &hit) in used.iter().enumerate().skip(1) {
        if !hit {
            return Err(invalid(
                format!("openings[{}]", j - 1),
                "opening misses the outline",
            ));
        }
    }
    if strips.is_empty() {
        return Err(invalid("openings", "openings remove the entire solid"));
    }
    // Subdivide both sides of each seam at every endpoint (no T-junctions).
    rows.iter_mut().for_each(unique);
    let mut vertices = Vec::new();
    let mut ids = HashMap::new();
    let mut faces = Vec::new();
    for (i, strip) in strips {
        let mut chain = |row: usize, [left, right]: [f64; 2]| {
            rows[row]
                .iter()
                .enumerate()
                .filter(|&(_, x)| {
                    (*x >= left || near(*x, left)) && (*x <= right || near(*x, right))
                })
                .map(|(j, &x)| {
                    *ids.entry((row, j)).or_insert_with(|| {
                        vertices.push(V2::new(x, levels[row]));
                        vertices.len() - 1
                    })
                })
                .collect::<Vec<usize>>()
        };
        let (bottom, top) = (chain(i, strip[0]), chain(i + 1, strip[1]));
        let (Some(&u), Some(&v)) = (bottom.last(), top.first()) else {
            return Err(invalid(
                "openings",
                "unstable intersection, separate nearly coincident contours",
            ));
        };
        faces.extend(bottom.windows(2).map(|e| [e[0], e[1], v]));
        faces.extend(top.windows(2).map(|e| [u, e[1], e[0]]));
        capacity(2 * vertices.len(), 2 * faces.len())?;
    }
    Ok((vertices, faces))
}

// Split fans at a tangent contact so each extruded side edge still has
// exactly two incident faces. Walk in triangle order for deterministic IDs.
fn boundary(vertices: &mut Vec<V2>, faces: &mut [[usize; 3]]) -> Vec<(usize, usize)> {
    let mut owner = HashMap::new();
    for (i, tri) in faces.iter().enumerate() {
        for (j, edge) in edges(tri).enumerate() {
            owner.insert(edge, (i, j, tri[(j + 2) % 3]));
        }
    }
    let rim: Vec<_> = faces
        .iter()
        .flat_map(|t| edges(t))
        .filter(|&(a, b)| !owner.contains_key(&(b, a)))
        .collect();
    let mut seen = HashSet::new();
    for (a, mut b) in rim {
        if !seen.insert(a) {
            let new = vertices.len();
            vertices.push(vertices[a]);
            while let Some((i, j, next)) = owner.remove(&(a, b)) {
                faces[i][j] = new;
                b = next;
            }
        }
    }
    let all: HashSet<_> = faces.iter().flat_map(|t| edges(t)).collect();
    let mut rim: Vec<_> = all
        .iter()
        .copied()
        .filter(|&(a, b)| !all.contains(&(b, a)))
        .collect();
    rim.sort_unstable();
    rim
}

pub(super) fn extrude(a: Args<'_>) -> Result<Value> {
    let k = a.axis("z")?;
    let h = a.pos("depth")? / 2.;
    let outline = a.list("outline")?;
    let points = if outline.len() == 2 && outline[0].is_number() {
        let [w, d]: [f64; 2] = a.val("outline")?;
        let r = positive(w, "outline[0]")? / 2.;
        positive(d, "outline[1]")?;
        vec![
            V2::new(-r, 0.),
            V2::new(r, 0.),
            V2::new(r, d),
            V2::new(-r, d),
        ]
    } else {
        a.val("outline")?
    };
    let mut contours = vec![polygon(points, "outline")?];
    if let Some(openings) = a.get("openings") {
        let mut holes = array(openings, "openings")?;
        if openings[0][0].is_number() {
            holes = std::slice::from_ref(openings);
        }
        let mut count = contours[0].len();
        for (i, hole) in holes.iter().enumerate() {
            let key = format!("openings[{i}]");
            let p = polygon(read(hole, &key)?, &key)?;
            count += p.len();
            if count > 512 {
                return Err(limit(
                    "openings",
                    "use at most 512 contour points including openings",
                ));
            }
            contours.push(p);
        }
    }
    let (mut points, mut cap) = cap(&contours)?;
    let rim = boundary(&mut points, &mut cap);
    let n = points.len();
    capacity(2 * n, 2 * (cap.len() + rim.len()))?;
    let mut m = Mesh::default();
    for z in [-h, h] {
        m.vertices.extend(points.iter().map(|&p| insert(k, z, p)));
    }
    m.faces.extend(cap.iter().map(|&[a, b, c]| [c, b, a]));
    m.faces
        .extend(cap.iter().map(|&[a, b, c]| [a + n, b + n, c + n]));
    for (a, b) in rim {
        m.faces.extend([[a, b, b + n], [a, b + n, a + n]])
    }
    if k == 1 {
        for face in &mut m.faces {
            face.reverse()
        }
    }
    finish(a, m.solid(a.xyz("at")?)?)
}
