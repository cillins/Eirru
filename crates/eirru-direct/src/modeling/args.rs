use super::*;
use eirru_core::MAX_INPUT_BYTES;
use serde::de::DeserializeOwned;

pub(super) fn invalid(path: impl Into<String>, message: impl Into<String>) -> Issue {
    Issue::new("INVALID_FIELD", path, message)
}
pub(super) fn limit(path: &str, msg: &str) -> Issue {
    Issue::new("INPUT_LIMIT", path, msg)
}
pub(super) fn at(mut err: Issue, prefix: &str) -> Issue {
    err.path = if err.path.is_empty() {
        prefix.to_string()
    } else if err.path.starts_with('[') {
        format!("{prefix}{}", err.path)
    } else {
        format!("{prefix}.{}", err.path)
    };
    err
}
pub(super) fn check_size(v: &Value, path: &str) -> Result<usize> {
    // Measure the compact encoding. A bounded writer avoids a second copy of a mesh.
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            if self.0 > MAX_INPUT_BYTES {
                return Err(std::io::Error::other("too large"));
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut len = Counter(0);
    serde_json::to_writer(&mut len, v).map_err(|_| {
        limit(
            path,
            "model value exceeds 8 MiB, reduce copies or subdivisions",
        )
    })?;
    Ok(len.0)
}

pub(super) fn read<T: DeserializeOwned>(v: &Value, key: &str) -> Result<T> {
    serde_path_to_error::deserialize(v).map_err(|e| {
        let p = e.path().to_string();
        let suffix = if p == "." {
            String::new()
        } else if p.starts_with('[') {
            p
        } else {
            format!(".{p}")
        };
        invalid(format!("{key}{suffix}"), e.inner().to_string())
    })
}

pub(super) fn positive(n: f64, key: &str) -> Result<f64> {
    if n.is_finite() && n > 0.0 {
        Ok(n)
    } else {
        Err(invalid(key, "expected a positive number"))
    }
}
pub(super) fn vector(v: &Value, key: &str) -> Result<V3> {
    let p: V3 = read(v, key)?;
    if !p.as_vec3().is_finite() {
        return Err(invalid(key, "coordinates exceed finite scene range"));
    }
    Ok(p)
}
pub(super) fn valid_size(v: V3) -> Result<V3> {
    if v.min_element() <= 0.0 || !v.as_vec3().is_finite() {
        return Err(invalid("size", "dimensions must be finite and positive"));
    }
    Ok(v)
}
pub(super) fn unit(v: V3, key: &str) -> Result<V3> {
    let length = v.length();
    if !length.is_finite() || length < 1e-10 {
        return Err(invalid(key, "expected a nonzero direction"));
    }
    Ok(v / length)
}
pub(super) fn axis(s: &str, key: &str) -> Result<usize> {
    match s {
        "x" => Ok(0),
        "y" => Ok(1),
        "z" => Ok(2),
        _ => Err(invalid(key, "expected x, y or z")),
    }
}
pub(super) fn cross_axes(k: usize) -> (usize, usize) {
    [(1, 2), (0, 2), (0, 1)][k]
}
pub(super) fn insert(k: usize, n: f64, p: V2) -> V3 {
    let (a, b) = cross_axes(k);
    let mut v = V3::ZERO;
    v[k] = n;
    v[a] = p.x;
    v[b] = p.y;
    v
}
pub(super) fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.trim() == *s && !s.chars().any(char::is_control))
        .ok_or_else(|| invalid(k, "expected a nonempty trimmed string"))
}
pub(super) fn array<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid(k, "expected an array"))
}

#[derive(Clone, Copy)]
pub(super) struct Args<'a>(pub &'a Value);
impl<'a> Args<'a> {
    pub fn get(self, k: &str) -> Option<&'a Value> {
        self.0.get(k)
    }
    pub fn req(self, k: &str) -> Result<&'a Value> {
        self.get(k)
            .ok_or_else(|| Issue::new("MISSING_FIELD", k, "missing required parameter"))
    }
    pub fn val<T: DeserializeOwned>(self, k: &str) -> Result<T> {
        read(self.req(k)?, k)
    }
    pub fn opt<T: DeserializeOwned>(self, k: &str, d: T) -> Result<T> {
        self.get(k).map_or(Ok(d), |v| read(v, k))
    }
    pub fn string(self, k: &str, d: &'a str) -> Result<&'a str> {
        self.get(k).map_or(Ok(d), |v| text(v, k))
    }
    pub fn num(self, k: &str, d: f64) -> Result<f64> {
        let n = self.opt(k, d)?;
        if n.abs() > f32::MAX as f64 {
            return Err(invalid(k, "number exceeds scene range"));
        }
        Ok(n)
    }
    pub fn number(self, k: &str) -> Result<f64> {
        self.req(k)?;
        self.num(k, 0.)
    }
    pub fn pos(self, k: &str) -> Result<f64> {
        positive(self.number(k)?, k)
    }
    pub fn integer(self, k: &str, d: usize, min: usize, max: usize) -> Result<usize> {
        let n = self.opt(k, d)?;
        if !(min..=max).contains(&n) {
            return Err(invalid(k, format!("expected an integer in {min}..={max}")));
        }
        Ok(n)
    }
    pub fn v(self, k: &str) -> Result<V3> {
        vector(self.req(k)?, k)
    }
    pub fn xyz(self, k: &str) -> Result<V3> {
        self.get(k).map_or(Ok(V3::ZERO), |v| vector(v, k))
    }
    pub fn size(self) -> Result<V3> {
        valid_size(self.v("size")?)
    }
    pub fn axis(self, default: &'static str) -> Result<usize> {
        axis(self.string("axis", default)?, "axis")
    }
    pub fn list(self, k: &str) -> Result<&'a [Value]> {
        array(self.req(k)?, k)
    }
    pub fn id(self, default: &'a str) -> Result<&'a str> {
        let s = self.string("id", default)?;
        if s.len() > 192 {
            return Err(invalid("id", "use at most 192 bytes"));
        }
        Ok(s)
    }
}

pub(super) fn copy_fields(dst: &mut Value, source: &Value, keys: &[&str]) {
    for k in keys {
        if let Some(v) = source.get(k) {
            dst[*k] = v.clone();
        }
    }
}

// Bound materialized groups while they grow. A small template can expand
// to hundreds of megabytes before serialization if multiplied unchecked.
#[derive(Default)]
pub(super) struct Group {
    pub items: Vec<Value>,
    bytes: usize,
}
impl Group {
    pub fn push(&mut self, item: Value) -> Result<()> {
        self.bytes += check_size(&item, "result")? + 1;
        if self.bytes >= MAX_INPUT_BYTES || self.items.len() >= eirru_core::MAX_OBJECTS {
            return Err(limit(
                "result",
                "group exceeds 8 MiB or 4096 items, reduce copies or subdivisions",
            ));
        }
        self.items.push(item);
        Ok(())
    }
}
pub(super) fn flat<'a>(v: &'a Value, key: &str) -> Result<Vec<&'a Value>> {
    let mut items = Vec::new();
    fn visit<'a>(v: &'a Value, key: &str, items: &mut Vec<&'a Value>) -> Result<()> {
        match v {
            Value::Array(array) => {
                for entry in array {
                    visit(entry, key, items)?
                }
            }
            Value::Object(_) => {
                if items.len() >= eirru_core::MAX_OBJECTS {
                    return Err(limit(key, "use at most 4096 items"));
                }
                items.push(v);
            }
            _ => {
                return Err(invalid(
                    key,
                    "expected a part, asset, instance or group of objects",
                ));
            }
        }
        Ok(())
    }
    visit(v, key, &mut items)?;
    if items.is_empty() {
        return Err(invalid(key, "empty group"));
    }
    Ok(items)
}
