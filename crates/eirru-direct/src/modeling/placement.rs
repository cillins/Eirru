use super::*;
use geometry::{rotation, validate_asset};
use std::collections::{HashMap, HashSet};

struct Pose {
    at: V3,
    yaw: f64,
}

fn place(a: Args<'_>, poses: Vec<Pose>, default: &'static str) -> Result<Value> {
    if poses
        .iter()
        .any(|p| !p.at.as_vec3().is_finite() || !(p.yaw as f32).is_finite())
    {
        return Err(invalid("center", "placement exceeds scene range"));
    }
    let Some(template) = a.get("template") else {
        return Ok(Value::Array(
            poses
                .iter()
                .map(|p| json!({"at":p.at,"yaw_deg":p.yaw}))
                .collect(),
        ));
    };
    let prefix = a.string("prefix", default)?;
    if prefix.len() > 128 {
        return Err(invalid("prefix", "use at most 128 bytes"));
    }
    let items = flat(template, "template")?;
    let mut ids = HashSet::new();
    let mut count = 0;
    let mut bytes = 0;
    for &item in &items {
        let id = text(Args(item).req("id")?, "template.id")?;
        if !ids.insert(id) {
            return Err(invalid("template.id", "provide distinct template IDs"));
        }
        let asset = if item["schema"] == eirru_core::ASSET_SCHEMA {
            Some(item)
        } else {
            item.get("asset")
        };
        if let Some(asset) = asset {
            validate_asset(asset)?;
            count += Args(asset).list("parts")?.len();
            bytes += check_size(asset, "template")?;
        } else {
            count += 1;
            for key in ["mesh", "surface"] {
                if let Some(data) = item.get(key) {
                    bytes += check_size(data, "template")?;
                }
            }
        }
    }
    if count * poses.len() > eirru_core::MAX_OBJECTS
        || bytes * poses.len() > eirru_core::MAX_INPUT_BYTES
    {
        return Err(limit(
            "template",
            "array exceeds 4096 expanded parts or 8 MiB, reduce copies or omit template for poses",
        ));
    }
    let mut result = Group::default();
    for (i, p) in poses.into_iter().enumerate() {
        let key = format!("{prefix}{i}");
        for &item in &items {
            let obj = if item["schema"] == eirru_core::ASSET_SCHEMA {
                let id = if items.len() == 1 {
                    key.clone()
                } else {
                    format!("{}_{}", key, Args(item).id("")?)
                };
                json!({"id":id,"asset":item,"at":p.at,"yaw_deg":p.yaw,"scale":1.})
            } else {
                layout::moved(item, p.at, p.yaw, &format!("{key}_"))?
            };
            result.push(obj)?;
        }
    }
    Ok(Value::Array(result.items))
}

pub(super) fn along(a: Args<'_>) -> Result<Value> {
    let (p, _) = paths::path(a, "path", false)?;
    let closed = p.first() == p.last();
    let lengths: Vec<_> = p.windows(2).map(|w| w[0].distance(w[1])).collect();
    let total = lengths.iter().sum::<f64>();
    let yaw_offset = a.num("yaw_offset", 0.)?;
    if a.get("count").is_some() == a.get("spacing").is_some() {
        return Err(invalid("count", "specify either spacing or count"));
    }
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-12 * x.abs().max(y.abs());
    let (count, step) = if a.get("count").is_some() {
        let n = a.integer("count", 1, 1, 4096)?;
        let intervals = if closed { n } else { (n - 1).max(1) };
        (n, total / intervals as f64)
    } else {
        let step = a.pos("spacing")?;
        let mut ratio = total / step;
        if close(ratio, ratio.round()) {
            ratio = ratio.round();
        }
        let n = if closed {
            ratio.ceil()
        } else {
            ratio.floor() + 1.
        };
        if !(1.0..=4096.).contains(&n) {
            return Err(invalid("spacing", "use spacing for 1..4096 placements"));
        }
        (n as usize, step)
    };
    let mut poses = Vec::with_capacity(count);
    let (mut index, mut start) = (0, 0.);
    for i in 0..count {
        let distance = i as f64 * step;
        while index + 1 < lengths.len()
            && (distance >= start + lengths[index] || close(distance, start + lengths[index]))
        {
            start += lengths[index];
            index += 1;
        }
        let delta = p[index + 1] - p[index];
        let t = ((distance - start) / lengths[index]).max(0.);
        let at = if close(t, 1.) {
            p[index + 1]
        } else {
            p[index] + delta * t
        };
        let yaw = if delta.x == 0. && delta.z == 0. {
            0.
        } else {
            delta.x.atan2(delta.z).to_degrees()
        };
        poses.push(Pose {
            at,
            yaw: yaw + yaw_offset,
        });
    }
    place(a, poses, "along_")
}

pub(super) fn grid(a: Args<'_>) -> Result<Value> {
    let (rows, columns, layers) = (
        a.integer("rows", 1, 1, 4096)?,
        a.integer("columns", 1, 1, 4096)?,
        a.integer("layers", 1, 1, 4096)?,
    );
    if rows.saturating_mul(columns).saturating_mul(layers) > 4096 {
        return Err(limit("rows", "use at most 4096 placements"));
    }
    let spacing = if layers == 1 && a.list("spacing")?.len() == 2 {
        let [x, z] = a.val("spacing")?;
        V3::new(x, 0., z)
    } else {
        a.v("spacing")?
    };
    let dims = [columns, layers, rows];
    let mut half = V3::ZERO;
    for (i, n) in dims.into_iter().enumerate() {
        if spacing[i] < 0. || (n > 1 && spacing[i] == 0.) {
            return Err(invalid(
                "spacing",
                "use positive spacing on each repeated axis",
            ));
        }
        half[i] = (n - 1) as f64 * 0.5;
    }
    let center = a.xyz("center")?;
    let yaw = a.num("yaw_deg", 0.)?;
    let rot = rotation(V3::Y * yaw);
    let mut poses = Vec::new();
    for y in 0..layers {
        for z in 0..rows {
            for x in 0..columns {
                let local = (V3::new(x as f64, y as f64, z as f64) - half) * spacing;
                poses.push(Pose {
                    at: center + rot * local,
                    yaw,
                });
            }
        }
    }
    place(a, poses, "grid_")
}

pub(super) fn radial(a: Args<'_>) -> Result<Value> {
    let count = a.integer("count", 1, 1, 4096)?;
    let radius = a.pos("radius")?;
    let center = a.xyz("center")?;
    let start = a.num("start_deg", 0.)?;
    let sweep = a.num("sweep_deg", 360.)?;
    let facing = a.string("facing", "out")?;
    if sweep == 0. || sweep.abs() > 360. {
        return Err(invalid(
            "sweep_deg",
            "use a nonzero arc of at most 360 degrees",
        ));
    }
    let offset = a.num("yaw_offset", 0.)?
        + match facing {
            "in" => 180.,
            "out" | "fixed" => 0.,
            "tangent" => 90_f64.copysign(sweep),
            _ => return Err(invalid("facing", "expected out, in, tangent or fixed")),
        };
    let spans = if sweep.abs() == 360. {
        count
    } else {
        (count - 1).max(1)
    };
    let step = sweep / spans as f64;
    let poses = (0..count)
        .map(|i| {
            let angle = start + i as f64 * step;
            let (s, c) = angle.to_radians().sin_cos();
            Pose {
                at: center + radius * V3::new(s, 0., c),
                yaw: if facing == "fixed" {
                    offset
                } else {
                    angle + offset
                },
            }
        })
        .collect();
    place(a, poses, "radial_")
}

// Match the SDK's random.Random(integer) placement stream. MT19937 with
// the magnitude's low word first and 53-bit uniform samples. No global
// state, so inserting other steps never changes a seeded grove.
struct PlacementRng {
    state: [u32; 624],
    cursor: usize,
}

impl PlacementRng {
    fn new(seed: u64) -> Self {
        let words = [seed as u32, (seed >> 32) as u32];
        let len = if words[1] == 0 { 1 } else { 2 };
        let mut state = [0u32; 624];
        state[0] = 19650218;
        let mix = |v: u32, mult: u32| (v ^ (v >> 30)).wrapping_mul(mult);
        for i in 1..624 {
            state[i] = mix(state[i - 1], 1812433253).wrapping_add(i as u32)
        }
        let mut i = 1;
        for n in 0..1247 {
            let prev = state[i - 1];
            if n < 624 {
                let j = n % len;
                state[i] = (state[i] ^ mix(prev, 1664525))
                    .wrapping_add(words[j])
                    .wrapping_add(j as u32);
            } else {
                state[i] = (state[i] ^ mix(prev, 1566083941)).wrapping_sub(i as u32);
            }
            i += 1;
            if i == 624 {
                state[0] = state[623];
                i = 1;
            }
        }
        state[0] = 0x80000000;
        Self { state, cursor: 624 }
    }
    fn next(&mut self) -> u32 {
        if self.cursor == 624 {
            let s = &mut self.state;
            for i in 0..624 {
                let v = (s[i] & 0x80000000) | (s[(i + 1) % 624] & 0x7fffffff);
                s[i] = s[(i + 397) % 624] ^ (v >> 1) ^ if v & 1 != 0 { 0x9908b0df } else { 0 };
            }
            self.cursor = 0;
        }
        let mut x = self.state[self.cursor];
        self.cursor += 1;
        x ^= x >> 11;
        x ^= (x << 7) & 0x9d2c5680;
        x ^= (x << 15) & 0xefc60000;
        x ^ (x >> 18)
    }
    fn uniform(&mut self, min: f64, max: f64) -> f64 {
        let u =
            ((self.next() >> 5) as f64 * 67108864. + (self.next() >> 6) as f64) / 9007199254740992.;
        min + (max - min) * u
    }
}

pub(super) fn scatter(a: Args<'_>) -> Result<Value> {
    let count = a.integer("count", 1, 1, 4096)?;
    let size: V2 = a.val("size")?;
    let center = a.xyz("center")?;
    let gap = a.pos("min_distance")?;
    let [lo, hi] = a.opt("yaw_range", [0., 360.])?;
    if size.min_element() <= 0. || !size.as_vec2().is_finite() || count > 1 && size.length() < gap {
        return Err(invalid(
            "size",
            "increase area dimensions or decrease min_distance",
        ));
    }
    let seed = match a.get("seed") {
        None => 0,
        Some(v) => v
            .as_u64()
            .or_else(|| v.as_i64().map(i64::unsigned_abs))
            .ok_or_else(|| invalid("seed", "expected a 64-bit integer"))?,
    };
    let mut rng = PlacementRng::new(seed);
    let mut cells = HashMap::<(i64, i64), Vec<V2>>::new();
    let mut poses = Vec::new();
    let half = size * 0.5;
    'candidate: for _ in 0..100 * count {
        let p = V2::new(rng.uniform(-half.x, half.x), rng.uniform(-half.y, half.y));
        let cell = (p / gap).floor().as_i64vec2();
        for i in -1..=1 {
            for j in -1..=1 {
                let key = (cell.x.saturating_add(i), cell.y.saturating_add(j));
                if cells
                    .get(&key)
                    .is_some_and(|points| points.iter().any(|q| q.distance(p) < gap))
                {
                    continue 'candidate;
                }
            }
        }
        cells.entry((cell.x, cell.y)).or_default().push(p);
        poses.push(Pose {
            at: center + V3::new(p.x, 0., p.y),
            yaw: rng.uniform(lo, hi),
        });
        if poses.len() == count {
            return place(a, poses, "scatter_");
        }
    }
    Err(invalid(
        "min_distance",
        format!(
            "placed only {}/{count}, increase size or decrease min_distance",
            poses.len()
        ),
    ))
}
