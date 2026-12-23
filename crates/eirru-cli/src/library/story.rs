//! A screenplay can precede its set. Attached shots are copied by value, and
//! remain editable after checkout even when the original project is gone.
use super::{
    Kind, Result,
    storage::{self, Bundle},
};
use crate::{Failure, export, prompt::Prompt};
use eirru_core::{Appearance, Document, valid_key};
use eirru_render::Renderer;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    time::Instant,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Story {
    schema: String,
    id: String,
    version: u32,
    title: String,
    text: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    characters: BTreeMap<String, String>,
    #[serde(default)]
    shots: Vec<Shot>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    id: String,
    name: String,
    direction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    scene: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    appearance: Option<Appearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt: Option<String>,
}

fn bad(field: &str, why: impl Into<String>) -> Failure {
    Failure::input("INVALID_STORY", field, why)
}
fn parse(bytes: &[u8]) -> Result<Story> {
    let doc: Story = serde_json::from_slice(bytes).map_err(|e| bad("story", e.to_string()))?;
    if doc.schema != "eirru.story/1" || !valid_key(&doc.id) || doc.version == 0 {
        return Err(bad(
            "story",
            "expected eirru.story/1, a stable ID and positive version",
        ));
    }
    if doc.title.trim().is_empty() || doc.text.trim().is_empty() || doc.shots.len() > 128 {
        return Err(bad(
            "story",
            "provide a title, original text and at most 128 shots",
        ));
    }
    let mut ids = HashSet::new();
    for (i, s) in doc.shots.iter().enumerate() {
        if !valid_key(&s.id)
            || !ids.insert(s.id.to_ascii_lowercase())
            || s.name.trim().is_empty()
            || s.direction.trim().is_empty()
            || s.prompt.as_ref().is_some_and(|v| v.trim().is_empty())
        {
            return Err(bad(
                &format!("shots[{i}]"),
                "each shot needs a unique ID, name and direction, and nonempty prompt if provided",
            ));
        }
    }
    Ok(doc)
}

pub(super) fn draft(path: &Path, id: &str, title: &str, version: u32, out: &Path) -> Result<Value> {
    let text =
        String::from_utf8(storage::read(path)?).map_err(|_| bad("text", "use UTF-8 text"))?;
    let value = json!({"schema":"eirru.story/1","id":id,"title":title,"version":version,
                           "text":text,"characters":{},"tags":[],"shots":[]});
    let bytes = serde_json::to_vec_pretty(&value).unwrap();
    if bytes.len() > eirru_core::MAX_INPUT_BYTES {
        return Err(bad("story", "document exceeds 8 MiB"));
    }
    parse(&bytes)?;
    super::write_new(out, &bytes)?;
    Ok(json!({"out":out,"id":id,"version":version,"title":title}))
}

pub(super) fn matches(bytes: &[u8], key: &str) -> Result<bool> {
    let story = parse(bytes)?;
    let has = |s: &str| s.to_lowercase().contains(key);
    Ok(has(&story.text)
        || story.characters.values().any(|v| has(v))
        || story
            .shots
            .iter()
            .any(|s| has(&s.name) || has(&s.direction)))
}

pub(super) fn prepare(path: &Path) -> Result<Bundle> {
    let mut story = parse(&storage::read(path)?)?;
    let mut bundle = Bundle::new(
        Kind::Story,
        &story.id,
        story.version,
        &story.title,
        &story.tags,
        Value::Null,
    );
    let parent = path.parent().unwrap_or(Path::new("."));
    let mut shots = Vec::new();
    let mut total = 0.;
    for shot in &mut story.shots {
        let mut receipt = json!({"id":shot.id,"name":shot.name,"ready":shot.scene.is_some()});
        if let Some(file) = &shot.scene {
            if shot.direction.chars().count() > eirru_direct::MAX_PROMPT
                || shot
                    .direction
                    .chars()
                    .any(|c| c.is_control() && !c.is_whitespace())
            {
                return Err(bad(
                    &format!("shots.{}.direction", shot.id),
                    "invalid direction or exceeds 4096 characters",
                ));
            }
            let source = storage::child(parent, file)?;
            let bytes = storage::read(&source)?;
            let doc = Document::parse(&bytes).map_err(|mut e| {
                e.path = format!("shots.{}.{}", shot.id, e.path);
                e
            })?;
            let (scene, seconds) = match &doc {
                Document::Still(s) => (s.as_ref(), None),
                Document::Animated(a) => (a.base(), Some(a.duration_s())),
            };
            let appearance = shot.appearance.unwrap_or(Appearance::PRIMARY);
            shot.appearance = Some(appearance);
            let prompt = match &shot.prompt {
                Some(p) => p.clone(),
                None => {
                    Prompt::document(&doc, appearance, None)
                        .with_note(Some(&shot.direction))?
                        .short_text
                }
            };
            let name = format!("scenes/{}.json", shot.id);
            receipt["scene"] = json!(name);
            receipt["seconds"] = json!(seconds);
            receipt["instances"] = crate::instance_summary(scene);
            total += seconds.unwrap_or_default();
            bundle.add(&name, bytes)?;
            bundle.add(
                &format!("prompts/{}.txt", shot.id),
                format!("{prompt}\n").into_bytes(),
            )?;
            shot.scene = Some(name);
        }
        shots.push(receipt);
    }
    bundle.manifest.details =
        json!({"shots":shots,"attached_video_s":total,"characters":story.characters});
    bundle.add(
        Kind::Story.file(),
        serde_json::to_vec_pretty(&story).unwrap(),
    )?;
    Ok(bundle)
}

fn from_bundle(b: &Bundle) -> Result<Story> {
    let s = parse(&b.files[Kind::Story.file()])?;
    if s.id != b.manifest.id || s.version != b.manifest.version {
        return Err(bad("story", "record ID or version mismatch"));
    }
    Ok(s)
}
pub(super) fn document(b: &Bundle) -> Result<Value> {
    Ok(json!(from_bundle(b)?))
}

pub(super) fn replay(b: Bundle, id: &str, dest: &Path, video: bool) -> Result<Value> {
    let story = from_bundle(&b)?;
    let shot = story
        .shots
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| bad("shot", "unknown shot ID"))?;
    let name = shot
        .scene
        .as_ref()
        .ok_or_else(|| Failure::input("UNSTAGED_SHOT", "shot", "no scene attached to this shot"))?;
    let input = b
        .files
        .get(name)
        .ok_or_else(|| bad("scene", "missing scene"))?;
    let text = b
        .files
        .get(&format!("prompts/{id}.txt"))
        .ok_or_else(|| bad("prompt", "missing prompt"))?;
    let doc = Document::parse(input)?;
    let appearance = shot.appearance.unwrap_or(Appearance::PRIMARY);
    storage::publish_dir(dest, |dir| {
        if video {
            let Document::Animated(a) = &doc else {
                return Err(crate::sampling::animation_required());
            };
            let prompt = Prompt::movie(a, appearance, None).with_note(Some(&shot.direction))?;
            export::shot(
                a,
                input,
                dir,
                &export::Options::video(appearance),
                Instant::now(),
                None,
                &prompt,
            )?;
        } else {
            let scene = match doc {
                Document::Still(s) => *s,
                Document::Animated(a) => a.sample_frame(a.preview_frame())?.scene,
            };
            let frame = Renderer::new()?.render_with(&scene, appearance)?;
            export::png(&dir.join("preview.png"), &frame)?;
            storage::write(&dir.join("scene.json"), input)?;
        }
        storage::write(&dir.join("director.txt"), text)?;
        Ok(
            json!({"story":story.id,"version":story.version,"shot":id,"appearance":appearance,"out":dest,
            "file":if video{"reference.mp4"}else{"preview.png"},"prompt":"director.txt"}),
        )
    })
}
