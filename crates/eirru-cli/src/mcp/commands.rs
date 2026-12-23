use crate::{
    Failure,
    project::{self, Guard, Options, Request, Source},
};
use eirru_direct::{Draft, Intent};
use serde_json::{Value, json};
use std::path::Path;

pub(super) type Output = Result<(Value, Option<Vec<u8>>), Failure>;

fn source(input: &Value) -> Result<Source, Failure> {
    if let Some(changes) = input.get("changes") {
        Ok(Source::Changes(eirru_direct::parse_changes(
            &serde_json::to_vec(changes).unwrap(),
        )?))
    } else if let Some(text) = input["text"].as_str() {
        Ok(Source::Text(text.into()))
    } else if input.get("intent").is_none()
        && (input.get("appearance").is_some() || input.get("note").is_some())
    {
        Ok(Source::Text(String::new()))
    } else {
        let data = serde_json::to_vec(&input["intent"]).unwrap();
        Ok(Source::Intent(Box::new(Intent::parse(&data)?)))
    }
}

pub(super) fn call(root: &Path, tool: &str, input: &Value) -> Output {
    let flag = |key: &str| input[key] == true;
    let revision = input["revision"].as_u64();
    let mut appearance = input
        .get("appearance")
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| Failure::input("INVALID_ARGUMENTS", "appearance", e.to_string()))?;
    let seed = input["seed"].as_u64().unwrap_or(42);
    let name = input["project"].as_str().unwrap_or("shot");
    if name.is_empty()
        || name.len() > 80
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err(Failure::input(
            "INVALID_PROJECT",
            "project",
            "请用 1 到 80 个英文字母、数字、下划线或短横线命名项目",
        ));
    }
    let project = root.join(name);
    let result = match tool {
        "capabilities" => eirru_direct::capabilities(),
        "asset_search" => {
            let key = input["query"].as_str().unwrap_or_default().to_lowercase();
            let mut assets = eirru_direct::capabilities()["assets"].take();
            assets.as_array_mut().unwrap().retain(|asset| {
                ["kind", "name"]
                    .iter()
                    .any(|field| asset[field].as_str().unwrap().contains(&key))
            });
            json!({"assets":assets,"procedural":crate::library::search(root,&key)?})
        }
        "layout_solve" => {
            let mut draft = match source(input)? {
                Source::Text(text) => {
                    let (command, level) = eirru_direct::split_appearance(&text, appearance)?;
                    appearance = level;
                    eirru_direct::create(&command, name, seed)?
                }
                Source::Intent(intent) => Draft {
                    intent: *intent,
                    assumptions: vec![],
                },
                Source::Restore(_) | Source::Changes(_) => unreachable!(),
            };
            let solved = eirru_direct::solve(&mut draft.intent)?;
            let level = appearance.unwrap_or_else(|| draft.intent.default_appearance());
            let doc = eirru_core::Document::parse(&serde_json::to_vec(&solved.scene).unwrap())?;
            let prompt = crate::prompt::Prompt::document(&doc, level, Some(&draft.intent))
                .with_note(input["note"].as_str())?;
            json!({"appearance":level,"prompt":prompt.text,"prompt_short":prompt.short_text,"intent":draft.intent,"assumptions":draft.assumptions,"layout":solved.layout,"validation":solved.validation})
        }
        "scene_query" => project::query(
            &project,
            revision,
            input["id"].as_str(),
            flag("history"),
            flag("full"),
        )?,
        "scene_validate" | "preview_render" => {
            return project::inspect(
                &project,
                revision,
                input["frame"].as_u64().map(|n| n as u32),
                input["time_s"].as_f64(),
                tool == "preview_render",
                flag("plan_view"),
                appearance,
            );
        }
        "video_export" => project::video_export(&project, revision, appearance)?,
        "scene_create" | "scene_patch" | "scene_restore" => {
            let guard = Guard {
                base_revision: input["base_revision"].as_u64(),
                locked: input["locked"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|s| s.as_str().unwrap().to_owned())
                    .collect(),
            };
            let options = Options {
                appearance,
                note: input["note"].as_str().map(str::to_owned),
                request_id: input["request_id"].as_str().map(str::to_owned),
                no_preview: flag("no_preview"),
                video: flag("video"),
            };
            let req = match tool {
                "scene_restore" => Request::restore(revision.unwrap(), guard, options),
                "scene_create" => Request {
                    op: "build",
                    source: source(input)?,
                    seed,
                    scene_id: name.into(),
                    guard,
                    options,
                },
                _ => Request {
                    op: "edit",
                    source: source(input)?,
                    seed: 0,
                    scene_id: String::new(),
                    guard,
                    options,
                },
            };
            project::apply(&project, req)?
        }
        _ => unreachable!("tool list checked before dispatch"),
    };
    Ok((result, None))
}
