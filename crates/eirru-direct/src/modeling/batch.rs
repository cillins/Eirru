//! One ordered, non-executable JSON document. References only read earlier
//! results in memory. No expressions, external paths or implicit file I/O.
use super::*;
use eirru_core::MAX_INPUT_BYTES;
use std::collections::HashMap;

pub const BATCH_SCHEMA: &str = "eirru.model/1";

fn fields(v: &Value, allowed: &[&str]) -> Result<()> {
    let map = v
        .as_object()
        .ok_or_else(|| invalid("", "expected an object"))?;
    for k in map.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(invalid(k, "unexpected field"));
        }
    }
    Ok(())
}

fn check_depth(v: &Value, n: usize) -> Result<()> {
    if n > 64 {
        return Err(limit("steps", "model values may nest at most 64 levels"));
    }
    match v {
        Value::Array(list) => {
            for item in list {
                check_depth(item, n + 1)?;
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                check_depth(item, n + 1)?;
            }
        }
        _ => (),
    }
    Ok(())
}

type Results = HashMap<String, Value>;

// Charge every occurrence before copying it. Repeated references may
// otherwise expand a tiny input to an arbitrarily large intermediate.
fn copy(v: &Value, budget: &mut usize) -> Result<Value> {
    *budget = budget
        .checked_sub(check_size(v, "$ref")?)
        .ok_or_else(|| limit("$ref", "expanded references exceed 8 MiB"))?;
    Ok(v.clone())
}

fn resolve(v: &Value, values: &Results, budget: &mut usize) -> Result<Value> {
    if let Some(key) = v.get("$ref") {
        fields(v, &["$ref", "pluck"])?;
        let key = text(key, "$ref")?;
        let name = key.split('/').next().unwrap_or_default();
        let target = values.get(name).ok_or_else(|| {
            Issue::new(
                "UNKNOWN_REFERENCE",
                "$ref",
                format!("no earlier step {name:?}, references must point backwards"),
            )
        })?;
        let value = target.pointer(&key[name.len()..]).ok_or_else(|| {
            Issue::new("UNKNOWN_REFERENCE", "$ref", format!("missing path {key:?}"))
        })?;
        if let Some(field) = v.get("pluck") {
            let field = text(field, "pluck")?;
            let mut out = Vec::new();
            for (i, row) in array(value, "pluck")?.iter().enumerate() {
                let entry = row
                    .get(field)
                    .ok_or_else(|| invalid("pluck", format!("row {i} has no field {field:?}")))?;
                out.push(copy(entry, budget)?);
            }
            return Ok(Value::Array(out));
        }
        return copy(value, budget);
    }
    match v {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, item)| resolve(item, values, budget).map_err(|e| at(e, &format!("[{i}]"))))
            .collect::<Result<Vec<_>>>()
            .map(Value::Array),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                out.insert(
                    k.clone(),
                    resolve(val, values, budget).map_err(|e| at(e, k))?,
                );
            }
            Ok(Value::Object(out))
        }
        _ => Ok(v.clone()),
    }
}

fn expanded(v: &Value, values: &Results) -> Result<Value> {
    let mut budget = MAX_INPUT_BYTES;
    let resolved = resolve(v, values, &mut budget)?;
    check_depth(&resolved, 0)?;
    check_size(&resolved, "args")?;
    Ok(resolved)
}

fn step(step: &Value, id: &str, values: &Results) -> Result<Value> {
    let op = text(Args(step).req("op")?, "op")?;
    let spec = operation(op)?;
    let nested = step.get("args").is_some();
    let mut args = if nested {
        fields(step, &["op", "id", "args"])?;
        expanded(&step["args"], values).map_err(|e| at(e, "args"))?
    } else {
        let mut args = step.clone();
        let map = args.as_object_mut().expect("step with op");
        map.remove("id");
        map.remove("op");
        expanded(&args, values)?
    };
    if spec.parameters().any(|param| param == "id") && args.is_object() && args.get("id").is_none()
    {
        args["id"] = json!(id);
    }
    run(op, &args).map_err(|mut e| {
        if nested {
            e = at(e, "args");
        }
        e.message = format!("{op} ({id}): {}", e.message);
        e
    })
}

pub fn batch(input: &Value) -> Result<Value> {
    check_size(input, "batch")?;
    check_depth(input, 0)?;
    let steps = if input.is_array() {
        array(input, "steps")?
    } else {
        fields(input, &["schema", "steps", "output"])?;
        if input.get("schema").is_some_and(|v| v != BATCH_SCHEMA) {
            return Err(invalid("schema", format!("expected {BATCH_SCHEMA}")));
        }
        Args(input).list("steps")?
    };
    if !(1..=4096).contains(&steps.len()) {
        return Err(invalid("steps", "expected 1..4096 steps"));
    }
    let mut values = Results::new();
    let mut last = String::new();
    let mut total = 0;
    for (i, v) in steps.iter().enumerate() {
        let here = format!("steps[{i}]");
        let default = format!("step_{}", i + 1);
        let id = Args(v).id(&default).map_err(|e| at(e, &here))?;
        if id.contains('/') || values.contains_key(id) {
            return Err(invalid(
                format!("{here}.id"),
                "step IDs must be unique and contain no slash",
            ));
        }
        let result = step(v, id, &values).map_err(|e| at(e, &here))?;
        total += check_size(&result, &here)?;
        if total > 4 * MAX_INPUT_BYTES {
            return Err(limit(
                &here,
                "stored steps exceed 32 MiB, split the batch or reduce subdivisions",
            ));
        }
        last = id.to_owned();
        values.insert(last.clone(), result);
    }
    match input.get("output") {
        None => Ok(values.remove(&last).expect("nonempty steps")),
        Some(output) => expanded(output, &values).map_err(|e| at(e, "output")),
    }
}
