use super::*;
use geometry::{Mesh, angles, orientation, rotation, validate_asset};
use glam::DMat3 as Mat;

pub(super) struct Frame {
    pub min: V3,
    pub max: V3,
}

impl Frame {
    pub fn size(&self) -> V3 {
        self.max - self.min
    }
    pub fn center(&self) -> V3 {
        self.min + self.size() * 0.5
    }

    fn include(&mut self, p: V3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    fn collect(&mut self, v: &Value, m: Mat, at: V3) -> Result<()> {
        let a = Args(v);
        if let Some(items) = v.as_array() {
            for (i, item) in items.iter().enumerate() {
                self.collect(item, m, at)
                    .map_err(|e| args::at(e, &format!("[{i}]")))?;
            }
        } else if let Some(asset) = a.get("asset") {
            if asset["schema"] != eirru_core::ASSET_SCHEMA {
                return Err(invalid("asset", "expected an eirru.asset/1 snapshot"));
            }
            let scale = positive(a.num("scale", 1.)?, "scale")?;
            self.collect(asset, m * orientation(a)? * scale, at + m * a.v("at")?)?;
        } else if v["schema"] == eirru_core::ASSET_SCHEMA {
            self.collect(a.req("parts")?, m, at)?;
        } else if v["kind"] == "mannequin" {
            let h = a.pos("height")?;
            let feet = a.v("feet")?;
            let f = a.v("forward")?;
            let head = feet + (V3::Y + 0.03 * unit(V3::new(f.x, 0., f.z), "forward")?) * h;
            for d in [-1., 1.] {
                let delta = d * h * V3::new(1., 0., 1.);
                self.include(feet + delta * 0.133);
                self.include(head + delta * 0.11);
            }
        } else if v["kind"] == "car" {
            let size = a.size()?;
            let center = a.v("ground")? + 0.5 * size.y * V3::Y;
            let f = a.v("forward")?;
            self.collect(
                &json!({"center":center,"size":size,"yaw_deg":f.x.atan2(f.z).to_degrees()}),
                m,
                at,
            )?;
        } else if a.get("center").is_some() {
            for p in Mesh::part(v)?.vertices {
                self.include(at + m * p);
            }
        } else {
            return Err(invalid(
                "obj",
                "expected a local part, asset, instance, car or mannequin",
            ));
        }
        Ok(())
    }
}

pub(super) fn measure(v: &Value) -> Result<Frame> {
    let mut frame = Frame {
        min: V3::INFINITY,
        max: V3::NEG_INFINITY,
    };
    frame.collect(v, Mat::IDENTITY, V3::ZERO)?;
    if !frame.min.as_vec3().is_finite()
        || !frame.max.as_vec3().is_finite()
        || !frame.size().as_vec3().is_finite()
    {
        return Err(invalid(
            "obj",
            "cannot measure empty geometry or non-finite extent",
        ));
    }
    Ok(frame)
}

pub(super) fn bounds(a: Args<'_>) -> Result<Value> {
    let f = measure(a.req("obj")?)?;
    Ok(json!({"min":f.min,"max":f.max,"center":f.center(),"size":f.size()}))
}

struct Transform {
    rot: Mat,
    yaw: f64,
    scale: f64,
    pivot: V3,
    shift: V3,
    tilted: bool,
}

impl Transform {
    fn move_point(&self, v: V3) -> Result<V3> {
        let p = self.pivot + self.shift + self.rot * (v - self.pivot) * self.scale;
        if !p.as_vec3().is_finite() {
            return Err(invalid("translate", "result exceeds scene range"));
        }
        Ok(p)
    }

    fn apply(&self, item: &mut Value, prefix: &str) -> Result<()> {
        if let Some(items) = item.as_array_mut() {
            for (i, v) in items.iter_mut().enumerate() {
                self.apply(v, prefix)
                    .map_err(|e| at(e, &format!("obj[{i}]")))?;
            }
            return Ok(());
        }
        if !item.is_object() {
            return Err(invalid("obj", "expected a local part, asset or instance"));
        }
        if !prefix.is_empty() {
            let id = Args(item).id("")?;
            if id.is_empty() || prefix.len() + id.len() > 192 {
                return Err(invalid(
                    "prefix",
                    "need an existing ID and at most 192 bytes including prefix",
                ));
            }
            item["id"] = json!(format!("{prefix}{id}"));
        }
        let a = Args(item);
        if a.get("asset").is_some() {
            let pos = self.move_point(a.v("at")?)?;
            let scale = positive(a.num("scale", 1.)? * self.scale, "scale")?;
            let yaw = a.num("yaw_deg", 0.)?;
            if self.tilted {
                // Instances carry only yaw. Bake the combined orientation
                // into the private asset, preserving its part identifiers.
                let rot = self.rot * orientation(a)?;
                let bake = Self {
                    rot,
                    yaw: 0.,
                    scale: 1.,
                    pivot: V3::ZERO,
                    shift: V3::ZERO,
                    tilted: true,
                };
                bake.apply(&mut item["asset"], "")?;
                item["yaw_deg"] = json!(0.);
            } else {
                item["yaw_deg"] = json!(yaw + self.yaw);
            }
            item["at"] = json!(pos);
            item["scale"] = json!(scale);
        } else if item["schema"] == eirru_core::ASSET_SCHEMA {
            a.list("parts")?;
            self.apply(&mut item["parts"], prefix)?;
            if let Some(anchors) = item.get_mut("anchors") {
                for anchor in anchors
                    .as_object_mut()
                    .ok_or_else(|| invalid("anchors", "expected a map"))?
                    .values_mut()
                {
                    let p = self.move_point(Args(anchor).v("position")?)?;
                    let (s, c) = Args(anchor).num("yaw_deg", 0.)?.to_radians().sin_cos();
                    let d = self.rot * V3::new(s, 0., c);
                    anchor["position"] = json!(p);
                    anchor["yaw_deg"] = json!(if d.x.hypot(d.z) > 1e-10 {
                        d.x.atan2(d.z).to_degrees()
                    } else {
                        0.
                    });
                }
            }
        } else if item["kind"] == "mannequin" || item["kind"] == "car" {
            if self.tilted {
                return Err(invalid(
                    "rotation_deg",
                    "cars and mannequins must remain upright",
                ));
            }
            let actor = item["kind"] == "mannequin";
            let key = if actor { "feet" } else { "ground" };
            let pos = self.move_point(a.v(key)?)?;
            let forward = self.rot * a.v("forward")?;
            if actor {
                item["height"] = json!(a.pos("height")? * self.scale)
            } else {
                item["size"] = json!(valid_size(a.size()? * self.scale)?)
            }
            item[key] = json!(pos);
            item["forward"] = json!(forward);
        } else {
            let center = self.move_point(a.v("center")?)?;
            let size = valid_size(a.size()? * self.scale)?;
            if self.tilted {
                item["rotation_deg"] = json!(angles(self.rot * orientation(a)?));
                item.as_object_mut()
                    .expect("checked object")
                    .remove("yaw_deg");
            } else if self.yaw != 0. {
                item["yaw_deg"] = json!(a.num("yaw_deg", 0.)? + self.yaw);
            }
            item["center"] = json!(center);
            item["size"] = json!(size);
        }
        Ok(())
    }
}

pub(super) fn moved(v: &Value, shift: V3, yaw: f64, prefix: &str) -> Result<Value> {
    let mut out = v.clone();
    Transform {
        rot: rotation(V3::Y * yaw),
        yaw,
        scale: 1.,
        pivot: V3::ZERO,
        shift,
        tilted: false,
    }
    .apply(&mut out, prefix)?;
    Ok(out)
}

pub(super) fn transform(a: Args<'_>) -> Result<Value> {
    let mut obj = a.req("obj")?.clone();
    let angles = a.xyz("rotation_deg")? + a.num("yaw_deg", 0.)? * V3::Y;
    let prefix = a.opt::<String>("prefix", String::new())?;
    let change = Transform {
        rot: rotation(angles),
        yaw: angles.y,
        scale: positive(a.num("scale", 1.)?, "scale")?,
        pivot: a.xyz("pivot")?,
        shift: a.xyz("translate")?,
        tilted: angles.x != 0. || angles.z != 0.,
    };
    change.apply(&mut obj, &prefix)?;
    if obj["schema"] == eirru_core::ASSET_SCHEMA {
        validate_asset(&obj)?;
    }
    Ok(obj)
}

pub(super) fn align(a: Args<'_>) -> Result<Value> {
    let obj = a.req("obj")?;
    let source = measure(obj)?;
    let target = measure(a.req("target")?).map_err(|e| at(e, "target"))?;
    let gap = a.num("gap", 0.)?;
    let outside = a.opt("outside", false)?;
    let side = a.string("side", "center")?;
    let mut shift = V3::ZERO;
    if side == "center" {
        let axes = a.string("axes", "xyz")?;
        if gap != 0. || outside || !axes.chars().all(|c| "xyz".contains(c)) {
            return Err(invalid(
                "axes",
                "center accepts axes like xz, without gap or outside",
            ));
        }
        for (k, c) in "xyz".chars().enumerate() {
            if axes.contains(c) {
                shift[k] = target.center()[k] - source.center()[k];
            }
        }
    } else {
        let sides = ["left", "right", "bottom", "top", "back", "front"];
        let i = sides
            .iter()
            .position(|s| *s == side)
            .filter(|_| a.get("axes").is_none())
            .ok_or_else(|| {
                invalid(
                    "side",
                    "use center with axes, or left/right/bottom/top/back/front",
                )
            })?;
        let (k, high) = (i / 2, i % 2 == 1);
        let dst = if high { target.max[k] } else { target.min[k] };
        shift[k] = if high != outside {
            dst - source.max[k] - gap
        } else {
            dst - source.min[k] + gap
        };
    }
    moved(obj, shift, 0., "")
}

pub(super) fn mirror(a: Args<'_>) -> Result<Value> {
    let k = a.axis("x")?;
    let about = a.num("about", 0.)?;
    let prefix = a.string("prefix", "mirror_")?;
    let mut result = Group::default();
    for part in flat(a.req("parts")?, "parts")? {
        let p = Args(part);
        if p.string("kind", "box")? != "box" {
            return Err(invalid("parts", "mirror expects local box parts"));
        }
        let mut center = p.v("center")?;
        center[k] = 2. * about - center[k];
        let id = text(p.req("id")?, "id")?;
        if prefix.len() + id.len() > 192 {
            return Err(invalid("prefix", "mirrored ID is too long"));
        }
        let mut v = part.clone();
        v["id"] = json!(format!("{prefix}{id}"));
        v["center"] = json!(center);
        let yaw = p.num("yaw_deg", 0.)?;
        let r = p.xyz("rotation_deg")?;
        // Reflect in local X and compensate with a proper rotation.
        if k == 1 {
            v["rotation_deg"] = json!([-r.x, r.y, 180. - r.z]);
        } else {
            if yaw != 0. || k == 2 {
                v["yaw_deg"] = json!((if k == 2 { 180. } else { 0. }) - yaw);
            }
            if p.get("rotation_deg").is_some() {
                v["rotation_deg"] = json!([r.x, -r.y, -r.z]);
            }
        }
        if let Some(surface) = p.get("surface") {
            let mut rings: Vec<Vec<V3>> = Args(surface).val("rings")?;
            for ring in &mut rings {
                ring.reverse();
                for q in ring {
                    q.x = -q.x;
                }
            }
            v["surface"]["rings"] = json!(rings);
        }
        if let Some(mesh) = p.get("mesh") {
            let mut vertices: Vec<V3> = Args(mesh).val("vertices")?;
            for q in &mut vertices {
                q.x = -q.x;
            }
            let mut triangles: Vec<[usize; 3]> = Args(mesh).val("triangles")?;
            for tri in &mut triangles {
                tri.reverse();
            }
            v["mesh"]["vertices"] = json!(vertices);
            v["mesh"]["triangles"] = json!(triangles);
        }
        if p.get("kind").is_none() {
            geometry::validate_part(&v)?;
        }
        result.push(v)?;
    }
    Ok(Value::Array(result.items))
}

fn terrain_height(a: Args<'_>, p: V3) -> Result<f64> {
    let delta = V2::new(p.x, p.z) - a.opt("origin_xz", V2::ZERO)?;
    let dir = a
        .opt("direction_xz", V2::X)?
        .try_normalize()
        .ok_or_else(|| invalid("direction_xz", "expected a nonzero direction"))?;
    let run = delta.dot(dir);
    let points: Vec<V2> = a.val("profile_m")?;
    if points.len() < 2 || points.windows(2).any(|w| w[1].x <= w[0].x) {
        return Err(invalid("profile_m", "terrain distances must increase"));
    }
    if dir.perp_dot(delta).abs() <= a.pos("width_m")? / 2. + 1e-9 {
        for w in points.windows(2) {
            let (lo, hi) = (w[0], w[1]);
            if lo.x - 1e-9 <= run && run <= hi.x + 1e-9 {
                return Ok(lo.y + (run - lo.x) * (hi.y - lo.y) / (hi.x - lo.x));
            }
        }
    }
    Err(invalid("surface", "origin falls outside the terrain"))
}

fn height(v: &Value, p: V3, part: Option<&str>) -> Result<f64> {
    let a = Args(v);
    if let Some(asset) = a.get("asset") {
        validate_asset(asset)?;
        let pieces = Args(asset).list("parts")?;
        let chosen = if part.is_none() && pieces.len() == 1 {
            &pieces[0]
        } else {
            pieces
                .iter()
                .find(|v| v["id"].as_str() == part)
                .ok_or_else(|| invalid("part", "select the supporting part by its ID"))?
        };
        let at = a.v("at")?;
        let scale = positive(a.num("scale", 1.)?, "scale")?;
        let local = Mat::from_rotation_y(-a.num("yaw_deg", 0.)?.to_radians()) * (p - at) / scale;
        return Ok(at.y + scale * height(chosen, local, None)?);
    }
    if part.is_some() {
        return Err(invalid("part", "part selects a surface inside an instance"));
    }
    if let Some(y) = v.as_f64() {
        return Ok(y);
    }
    if a.get("profile_m").is_some() {
        return terrain_height(a, p);
    }
    if a.string("kind", "box")? != "box" {
        return Err(invalid(
            "surface",
            "expected a height, terrain, box or mesh",
        ));
    }
    if a.get("mesh").is_none() && a.get("surface").is_none() {
        let r = a.xyz("rotation_deg")?;
        if r.x != 0. || r.z != 0. || a.get("profile").is_some() {
            return Err(invalid(
                "surface",
                "use a level box, mesh, section surface, terrain or height",
            ));
        }
        let center = a.v("center")?;
        let half = a.size()? * 0.5;
        let q = orientation(a)?.transpose() * (p - center);
        if q.x.abs() > half.x + 1e-9 || q.z.abs() > half.z + 1e-9 {
            return Err(invalid(
                "surface",
                "origin falls outside the supporting box",
            ));
        }
        return Ok(center.y + half.y);
    }
    // Intersect the vertical ray with actual faces, including holes.
    let mesh = Mesh::part(v)?;
    let mut hit = None;
    for [i, j, k] in mesh.faces {
        let a = mesh.vertices[i];
        let (b, c) = (mesh.vertices[j] - a, mesh.vertices[k] - a);
        let det = b.x * c.z - b.z * c.x;
        if det == 0. {
            continue;
        }
        let q = p - a;
        let (s, t) = ((q.x * c.z - q.z * c.x) / det, (q.z * b.x - q.x * b.z) / det);
        if s.min(t).min(1. - s - t) >= -1e-9 {
            let y = a.y + s * b.y + t * c.y;
            hit = Some(hit.map_or(y, |prev: f64| prev.max(y)));
        }
    }
    hit.ok_or_else(|| {
        invalid(
            "surface",
            "origin falls outside the supporting surface or in a hole",
        )
    })
}

pub(super) fn place_on(a: Args<'_>) -> Result<Value> {
    let obj = a.req("obj")?;
    let key = if obj.get("asset").is_some() {
        "at"
    } else {
        match obj["kind"].as_str() {
            Some("mannequin") => "feet",
            Some("car") => "ground",
            _ => "center",
        }
    };
    let mut p = Args(obj).v(key)?;
    // Vehicle and actor pivots already denote ground contact. A layout
    // author can place the pivot before specifying height and facing.
    let low = match key {
        "feet" | "ground" => 0.,
        _ => measure(obj)?.min.y - p.y,
    };
    let part = a.get("part").map(|v| text(v, "part")).transpose()?;
    p.y = height(a.req("surface")?, p, part)? + a.num("gap", 0.)? - low;
    if !p.as_vec3().is_finite() {
        return Err(invalid("surface", "result exceeds scene range"));
    }
    let mut out = obj.clone();
    out[key] = json!(p);
    Ok(out)
}
