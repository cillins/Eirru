use crate::Failure;
use eirru_direct::Solved;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Compare semantic IDs, not draw order. A lamp moved with a table counts as
/// changed even though its own placement relation has not been edited.
fn index(data: &Solved) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    for e in data.layout["entities"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap().to_owned();
        map.insert(
            id,
            json!({"kind":e["kind"],"position":e["position"],"forward":e["forward"],
            "size_m":e["size_m"],"place":e["place"],"facing":e["facing"]}),
        );
    }
    for (id, a) in data.layout["world_anchors"].as_object().unwrap() {
        map.insert(
            id.to_owned(),
            json!({"position":a["position"],"size_m":a["size_m"]}),
        );
    }
    if let Some(clips) = data.validation["clips"].as_array() {
        for clip in clips {
            let target = clip["target"].as_str().unwrap();
            if let Some(entry) = map.get_mut(target) {
                // The gate timestamp may change without moving the person.
                let mut motion = clip.clone();
                motion.as_object_mut().unwrap().remove("clearance_s");
                motion.as_object_mut().unwrap().remove("requested_start_s");
                entry["motion"][clip["id"].as_str().unwrap()] = motion;
            }
        }
    }
    let track = &data.scene["timeline"]["camera"];
    let track = if track["mode"] == "fixed" {
        &Value::Null
    } else {
        track
    };
    let mut camera =
        json!({"camera":data.layout["camera"],"output":data.layout["output"],"track":track});
    if track["mode"] == "dolly" || track["mode"] == "orbit" {
        camera["duration_s"] = data.scene["timeline"]["duration_s"].clone();
    }
    if let Some(id) = track["subject"].as_str()
        && let Some(poses) = map.get(id)
    {
        // A flat follow camera uses the displacement from the initial root.
        // Turning, swapping the gait or shifting an entire path sideways does
        // not change the camera. Keep the full track on non-linear terrain.
        camera["subject_track"] =
            if track["mode"] == "follow" && data.scene.get("terrain").is_none() {
                let path = poses["motion"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .filter(|m| m["length_m"].as_f64().is_some_and(|n| n > 0.))
                    .map(|clip| {
                        let delta = [0, 1, 2].map(|i| {
                            clip["to"][i].as_f64().unwrap() - clip["from"][i].as_f64().unwrap()
                        });
                        json!([clip["start_s"], clip["end_s"], clip["ramp_s"], delta])
                    })
                    .collect::<Vec<_>>();
                json!(path)
            } else {
                poses["motion"].clone()
            };
    }
    map.insert("camera".into(), camera);
    map.insert("world".into(), json!({"world":data.layout["world"]}));
    map
}

pub(super) fn compare(
    previous: Option<&Solved>,
    new: &Solved,
    locked: &[String],
    speed_edit: bool,
) -> Result<Value, Failure> {
    let old = previous.map(index).unwrap_or_default();
    let current = index(new);
    let ids = old.keys().chain(current.keys()).collect::<BTreeSet<_>>();
    for id in locked {
        let (name, field) = id
            .split_once('.')
            .map_or((id.as_str(), None), |(k, v)| (k, Some(v)));
        if old
            .get(name)
            .is_none_or(|e| field.is_some_and(|key| e.get(key).is_none()))
        {
            return Err(Failure::input(
                "UNKNOWN_TARGET",
                "locked",
                format!("不能锁定不存在的对象 {id}"),
            ));
        }
    }
    let mut changed = Vec::new();
    let mut same = Vec::new();
    let mut changes = Vec::new();
    for id in ids {
        let (status, fields) = match (old.get(id), current.get(id)) {
            (None, Some(_)) => ("added", vec![]),
            (Some(_), None) => ("removed", vec![]),
            (Some(a), Some(b)) if a != b => {
                let keys = a
                    .as_object()
                    .unwrap()
                    .keys()
                    .chain(b.as_object().unwrap().keys())
                    .collect::<BTreeSet<_>>();
                (
                    "modified",
                    keys.into_iter().filter(|key| a[*key] != b[*key]).collect(),
                )
            }
            _ => {
                same.push(id);
                continue;
            }
        };
        if locked.contains(id)
            || locked.iter().any(|rule| {
                rule.split_once('.').is_some_and(|(name, key)| {
                    name == id && (status == "removed" || fields.iter().any(|k| k.as_str() == key))
                })
            })
            || (speed_edit && current.get(id).is_none_or(|entry| entry["kind"] != "car"))
        {
            return Err(Failure::input(
                "LOCK_CONFLICT",
                "locked",
                format!("{id} 已锁定，但此次操作会改变它。请调整位置、车速或锁定范围"),
            ));
        }
        changed.push(id);
        changes.push(json!({"id":id,"op":status,"fields":fields}));
    }
    Ok(
        json!({"changed_ids":changed,"changes":changes,"unchanged_ids":same,"locked":locked,"camera_changed":changed.iter().any(|s|s.as_str()=="camera")}),
    )
}
