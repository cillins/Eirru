//! Bridge between modeling values and the existing asset/scene formats.
use super::*;
use eirru_core::{ASSET_SCHEMA, Document, LAYOUT_SCHEMA};
use geometry::{finish, rotation, validate_asset};

pub(super) fn box_part(a: Args<'_>) -> Result<Value> {
    let mut part = json!({"center":a.xyz("center")?,"size":a.size()?});
    copy_fields(&mut part, a.0, &["profile", "rotation_deg", "yaw_deg"]);
    finish(a, part)
}

pub(super) fn rod(a: Args<'_>) -> Result<Value> {
    let (u, v) = (a.v("start")?, a.v("end")?);
    let d = a.pos("diameter")?;
    let delta = v - u;
    let length = positive(delta.length(), "end")?;
    let pitch = delta.x.hypot(delta.z).atan2(delta.y).to_degrees();
    let yaw = delta.x.atan2(delta.z).to_degrees();
    finish(
        a,
        json!({"center":(u+v)*0.5,"size":[d,length,d],"profile":"cylinder","rotation_deg":[pitch,yaw,0]}),
    )
}

pub(super) fn asset(a: Args<'_>) -> Result<Value> {
    let parts = flat(a.req("parts")?, "parts")?;
    if parts
        .iter()
        .any(|p| p.get("center").is_none() || p.get("size").is_none() || p.get("kind").is_some())
    {
        return Err(invalid(
            "parts",
            "asset requires local parts, provide a template to turn poses into geometry",
        ));
    }
    let id = a.id("model")?;
    let mut value = json!({"schema":ASSET_SCHEMA,"id":id,"label":a.string("label",id)?,
        "version":a.opt("version",1u32)?,"anchors":{},"parameters":{},"tags":[],"parts":parts});
    copy_fields(&mut value, a.0, &["anchors", "parameters", "tags"]);
    validate_asset(&value)?;
    Ok(value)
}

pub(super) fn instance(a: Args<'_>) -> Result<Value> {
    let asset = a.req("asset")?;
    validate_asset(asset)?;
    let mut at = a.xyz("at")?;
    let yaw = a.num("yaw_deg", 0.)?;
    let scale = positive(a.num("scale", 1.)?, "scale")?;
    if let Some(key) = a.get("anchor") {
        let name = text(key, "anchor")?;
        let p = asset["anchors"].get(name).ok_or_else(|| {
            Issue::new(
                "UNKNOWN_ANCHOR",
                "anchor",
                format!("unknown anchor {name:?}"),
            )
        })?;
        at -= rotation(V3::Y * yaw) * Args(p).v("position")? * scale;
    }
    if !at.as_vec3().is_finite() {
        return Err(invalid("at", "position exceeds scene range"));
    }
    let mut value = json!({"id":a.id(Args(asset).id("model")?)?,"asset":asset,"at":at,"yaw_deg":yaw,"scale":scale});
    if let Some(label) = a.get("label") {
        text(label, "label")?;
    }
    copy_fields(&mut value, a.0, &["label", "detail"]);
    read::<eirru_core::Instance>(&value, "instance")?;
    Ok(value)
}

fn fitted_camera(items: &Value, output: &Value) -> Result<Value> {
    let frame = layout::measure(items)?;
    let target = frame.center();
    let half = frame.size() * 0.5;
    let aspect = Args(output).pos("width")? / Args(output).pos("height")?;
    let view = V3::new(0.48, 0.37, 1.).normalize();
    let right = V3::Y.cross(view).normalize();
    let up = view.cross(right);
    let tan = 21_f64.to_radians().tan();
    // Project the eight corners at their own depths, with a quiet margin.
    // This fits long, thin parts in portrait and landscape frames alike.
    let mut distance = 0_f64;
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            for z in [-1., 1.] {
                let p = half * V3::new(x, y, z);
                let span = (p.dot(right).abs() / aspect).max(p.dot(up).abs());
                distance = distance.max(p.dot(view) + 1.15 * span / tan);
            }
        }
    }
    let radius = half.length();
    distance = distance.max(1.1 * radius);
    Ok(
        json!({"eye":target+view*distance,"target":target,"up":V3::Y,"fov_y_deg":42.,
        "near":distance*0.01,"far":distance+radius*2.}),
    )
}

pub(super) fn scene(a: Args<'_>) -> Result<Value> {
    let items = a.req("items")?;
    let (mut parts, mut objects, mut instances) = (Vec::new(), Vec::new(), Vec::new());
    for item in flat(items, "items")? {
        if item.get("asset").is_some() {
            instances.push(item.clone())
        } else if item["schema"] == ASSET_SCHEMA {
            instances
                .push(json!({"id":item["id"],"asset":item,"at":V3::ZERO,"yaw_deg":0.,"scale":1.}));
        } else if item.get("kind").is_some() {
            objects.push(item)
        } else if item.get("center").is_some() && item.get("size").is_some() {
            parts.push(item)
        } else {
            return Err(invalid(
                "items",
                "expected geometry, use a template for poses and sweep or extrude for paths",
            ));
        }
    }
    if !parts.is_empty() {
        let mut id = "model".to_owned();
        while instances.iter().any(|v| v["id"] == id) || objects.iter().any(|v| v["id"] == id) {
            id.push('_');
        }
        let local = asset(Args(&json!({"id":"model","parts":parts})))?;
        instances.push(json!({"id":id,"asset":local,"at":V3::ZERO,"yaw_deg":0.,"scale":1.}));
    }
    let output = a
        .get("output")
        .cloned()
        .unwrap_or_else(|| json!({"width":1280,"height":720,"pass":"clay"}));
    let camera = match a.get("camera") {
        Some(camera) => camera.clone(),
        None => fitted_camera(items, &output)?,
    };
    let schema = if a.get("timeline").is_some() {
        eirru_core::SHOT_SCHEMA
    } else {
        LAYOUT_SCHEMA
    };
    let mut result = json!({"schema":schema,"id":a.id("model")?,"revision":a.opt("revision",1u64)?,
        "seed":a.opt("seed",42u64)?,"camera":camera,"output":output,"objects":objects,"instances":instances});
    copy_fields(&mut result, a.0, &["timeline", "terrain"]);
    check_size(&result, "scene")?;
    Document::parse(&serde_json::to_vec(&result).expect("JSON value"))?;
    Ok(result)
}

pub fn wrap(value: Value, format: &str) -> Result<Value> {
    match format {
        "value" => Ok(value),
        "asset" if value["schema"] == ASSET_SCHEMA => {
            validate_asset(&value)?;
            Ok(value)
        }
        "scene"
            if value["schema"] == LAYOUT_SCHEMA || value["schema"] == eirru_core::SHOT_SCHEMA =>
        {
            check_size(&value, "scene")?;
            Document::parse(&serde_json::to_vec(&value).expect("JSON value"))?;
            Ok(value)
        }
        "asset" => asset(Args(&json!({"parts":value}))),
        "scene" => scene(Args(&json!({"items":value}))),
        _ => Err(invalid("as", "expected value, asset or scene")),
    }
}
