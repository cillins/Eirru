use serde_json::{Value, json};

/// The same top-level schemas drive both tool discovery and input validation.
/// Intent itself is checked by the shared strict Rust decoder and solver.
pub(super) fn tools() -> Vec<Value> {
    let mut tools = vec![];
    let mut add = |name: &str,
                   description: &str,
                   required: &[&str],
                   fields: &[&str],
                   read_only: bool| {
        let mut properties = json!({});
        for &field in fields.iter().chain(required) {
            properties[field] = match field {
                "project" => {
                    json!({"type":"string","pattern":"^[a-zA-Z0-9_-]{1,80}$","description":"Project name under the configured root, without slashes."})
                }
                "appearance" => json!({"type":"string","enum":eirru_core::Appearance::ALL,
                    "description":"Use director for a rigid ball and column, action for colour-coded articulated figures in a duel, or pose, minimal, structure, clay. Defaults to the project setting. Preview and export overrides are read-only."}),
                "note" => {
                    json!({"type":"string","maxLength":4096,"description":"Optional style, casting or acting direction for the video prompt. Inherited on edits, empty string clears it."})
                }
                "request_id" => {
                    json!({"type":"string","description":"Unique idempotency key. Reuse only for identical retries."})
                }
                "base_revision" | "revision" => json!({"type":"integer","minimum":1}),
                "text" => {
                    json!({"type":"string","description":"Chinese instruction. Use as the sole source of a request."})
                }
                "intent" => {
                    json!({"type":"object","description":"Complete director.intent/0.3. See capabilities for an example. Retain the camera and stable IDs on edits." ,
                    "required":["schema","id","entities"],
                    "properties":{"schema":{"const":"director.intent/0.3"},"id":{"type":"string"},
                        "world":{"type":"object"},"entities":{"type":"array","maxItems":64,"items":{"type":"object","required":["id","kind"]}},
                        "sequence":{"type":"object"},"shot":{"type":"object"},"resolution":{"type":"array"}}})
                }
                "seed" | "frame" => json!({"type":"integer","minimum":0}),
                "time_s" => json!({"type":"number","minimum":0}),
                "query" | "id" => json!({"type":"string"}),
                "changes" => {
                    json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"object","required":["op"],
                    "properties":{"op":{"enum":["add","remove","place","move","face","resize","retime","shot","sequence"]}}},"description":"Local changes. Example: [{\"op\":\"move\",\"id\":\"chair\",\"offset_m\":[0.2,0]}]"})
                }
                "locked" => {
                    json!({"type":"array","items":{"type":"string"},"description":"Semantic IDs to freeze, including camera, door or actor."})
                }
                "history" | "full" | "plan_view" | "no_preview" | "video" => {
                    json!({"type":"boolean"})
                }
                _ => unreachable!(),
            };
        }
        let mut schema = json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        if fields.contains(&"text") {
            schema["oneOf"] = json!([{"required":["text"]},{"required":["intent"]}]);
            if fields.contains(&"changes") {
                schema["oneOf"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"required":["changes"]}));
                schema["oneOf"].as_array_mut().unwrap().push(json!({
                    "anyOf":[{"required":["appearance"]},{"required":["note"]}],
                    "not":{"anyOf":[{"required":["text"]},{"required":["intent"]},{"required":["changes"]}]}
                }));
            }
        }
        tools.push(json!({"name":name,"description":description,"inputSchema":schema,
            "annotations":{"readOnlyHint":read_only,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}}));
    };
    add(
        "capabilities",
        "Inspect installed scene templates, assets, relations, supported motion and intent format.",
        &[],
        &[],
        true,
    );
    add(
        "asset_search",
        "Search built-in shapes and saved procedural assets in the eirru-library directory under the MCP root by ID, label or tag.",
        &[],
        &["query"],
        true,
    );
    add(
        "layout_solve",
        "Dry-run a Chinese description or a complete agent-authored intent. Return a Chinese video prompt, camera, anchors, layout and checks without saving.",
        &[],
        &["text", "intent", "seed", "appearance", "note"],
        true,
    );
    add(
        "scene_create",
        "Create revision 1 from a Chinese description or a complete intent. Returns video prompt variants and images by default. Use no_preview for CPU-only work, video for an MP4.",
        &["project", "request_id"],
        &[
            "text",
            "intent",
            "seed",
            "no_preview",
            "video",
            "appearance",
            "note",
        ],
        false,
    );
    add(
        "scene_query",
        "Get the current revision, one object by id, or history. Set full for editable intent and validation.",
        &["project"],
        &["revision", "id", "history", "full"],
        true,
    );
    add(
        "scene_patch",
        "Apply a Chinese follow-up, a changes array, a video prompt note, an appearance selection or a full intent at base_revision. Report changed and unchanged IDs. A conflict requires a new query.",
        &["project", "base_revision", "request_id"],
        &[
            "text",
            "intent",
            "changes",
            "locked",
            "no_preview",
            "video",
            "appearance",
            "note",
        ],
        false,
    );
    add(
        "scene_restore",
        "Restore revision as a new revision without erasing history.",
        &["project", "base_revision", "request_id", "revision"],
        &["locked", "no_preview", "video", "appearance", "note"],
        false,
    );
    add(
        "scene_validate",
        "Check placement, framing and animation. Optionally sample one animation frame or time in seconds.",
        &["project"],
        &["revision", "frame", "time_s"],
        true,
    );
    add(
        "preview_render",
        "Return a rendered PNG to review. Default is the shot preview. Select a frame or time_s. Use plan_view for a top-down image.",
        &["project"],
        &["revision", "frame", "time_s", "plan_view", "appearance"],
        true,
    );
    add(
        "video_export",
        "Render or reuse the verified local MP4 for a published animated revision. Returns prompts, the directory and asset manifest.",
        &["project"],
        &["revision", "appearance"],
        false,
    );
    tools
}

pub(super) fn validate(schema: &Value, input: &Value) -> Result<(), String> {
    let args = input.as_object().ok_or("arguments must be an object")?;
    for field in schema["required"].as_array().unwrap() {
        if !args.contains_key(field.as_str().unwrap()) {
            return Err(format!("missing {field}"));
        }
    }
    for (name, value) in args {
        let rule = &schema["properties"][name];
        let valid = match rule["type"].as_str() {
            Some("string") => value.is_string(),
            Some("boolean") => value.is_boolean(),
            Some("object") => value.is_object(),
            Some("integer") => value
                .as_u64()
                .is_some_and(|n| n >= rule["minimum"].as_u64().unwrap_or(0)),
            Some("number") => value.as_f64().is_some_and(|n| n.is_finite() && n >= 0.),
            Some("array") if name == "changes" => value
                .as_array()
                .is_some_and(|v| v.iter().all(Value::is_object)),
            Some("array") => value
                .as_array()
                .is_some_and(|v| v.iter().all(Value::is_string)),
            _ => false,
        };
        if !valid
            || rule["enum"]
                .as_array()
                .is_some_and(|options| !options.contains(value))
        {
            return Err(format!("invalid or unknown argument {name}"));
        }
    }
    if schema.get("oneOf").is_some() {
        let count = ["text", "intent", "changes"]
            .iter()
            .filter(|&&key| args.contains_key(key))
            .count();
        let level_only = count == 0
            && (args.contains_key("appearance") || args.contains_key("note"))
            && schema["properties"].get("changes").is_some();
        if count != 1 && !level_only {
            return Err("provide exactly one instruction source".into());
        }
    }
    if let Some(n) = input["frame"].as_u64()
        && n > u32::MAX.into()
    {
        return Err("frame exceeds u32".into());
    }
    if input["video"] == true && input["no_preview"] == true {
        return Err("video conflicts with no_preview".into());
    }
    Ok(())
}
