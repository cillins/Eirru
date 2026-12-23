//! Local, revisioned scene projects. The CLI and the stdio adapter call the
//! same functions. The text of an instruction never supplies a filesystem path.
mod diff;
mod inspection;
pub(crate) use inspection::{inspect, snapshot, video_export};
mod preview;
mod storage;

use crate::{Failure, VERSION, prompt};
use eirru_core::Appearance;
use eirru_direct::{Draft, Intent, Solved};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use storage::{load, load_intent, path, read, revisions, write};

impl From<eirru_direct::Issue> for Failure {
    fn from(e: eirru_direct::Issue) -> Self {
        Self::input(e.code, e.path, e.message)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Text(String),
    Intent(Box<Intent>),
    Changes(Vec<eirru_direct::Change>),
    Restore(u64),
}

#[derive(Debug, Default, clap::Args)]
#[group(multiple = false)]
pub struct Instruction {
    /// A Chinese scene description or follow-up instruction
    #[arg(value_name = "TEXT")]
    text: Option<String>,
    /// Read a UTF-8 description from a file instead
    #[arg(long)]
    prompt_file: Option<PathBuf>,
    /// Submit a complete director.intent/0.3 from an agent
    #[arg(long)]
    intent: Option<PathBuf>,
}

impl Instruction {
    fn source(&self) -> Result<Source, Failure> {
        if let Some(path) = &self.intent {
            return Ok(Source::Intent(Box::new(Intent::parse(&read(path)?)?)));
        }
        if let Some(path) = &self.prompt_file {
            return Ok(Source::Text(
                String::from_utf8(read(path)?).map_err(|e| Failure::file("READ_ERROR", path, e))?,
            ));
        }
        Ok(Source::Text(self.text.clone().unwrap_or_default()))
    }
}

#[derive(Debug, Clone, Default, clap::Args, Serialize)]
pub struct Options {
    /// Appearance: pose, minimal, structure, clay, director, action (new project: director, edit: inherit)
    #[arg(long, visible_alias = "detail")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Appearance>,
    /// Creative direction for the video prompt only. Edits inherit it, --note "" clears it
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Unique request key. Repeating the same operation returns its original receipt
    #[arg(long)]
    pub request_id: Option<String>,
    /// Compile and check without requesting a GPU
    #[arg(long, conflicts_with = "video")]
    pub no_preview: bool,
    /// Also export a verified MP4 for a motion shot
    #[arg(long)]
    pub video: bool,
}

#[derive(Debug, Clone, Default, clap::Args, Serialize)]
pub struct Guard {
    /// Reject the change if a different revision is current
    #[arg(long)]
    pub base_revision: Option<u64>,
    /// Keep these semantic IDs unchanged, including objects which depend on them
    #[arg(long = "lock", value_delimiter = ',')]
    pub locked: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Request {
    pub op: &'static str,
    pub source: Source,
    pub seed: u64,
    pub scene_id: String,
    pub guard: Guard,
    pub options: Options,
}

impl Request {
    pub fn from_cli(
        op: &'static str,
        description: &Instruction,
        seed: u64,
        scene_id: &str,
        guard: Guard,
        options: Options,
    ) -> Result<Self, Failure> {
        if description.text.is_none()
            && description.prompt_file.is_none()
            && description.intent.is_none()
            && !(op == "edit" && (options.appearance.is_some() || options.note.is_some()))
        {
            return Err(Failure::input(
                "INVALID_ARGUMENTS",
                "TEXT",
                "请提供描述、--prompt-file 或 --intent。编辑时也可只选 --appearance 或 --note",
            ));
        }
        Ok(Self {
            op,
            source: description.source()?,
            seed,
            scene_id: scene_id.to_string(),
            guard,
            options,
        })
    }
    pub fn patch(path: &Path, guard: Guard, options: Options) -> Result<Self, Failure> {
        Ok(Self {
            op: "edit",
            source: Source::Changes(eirru_direct::parse_changes(&read(path)?)?),
            seed: 0,
            scene_id: String::new(),
            guard,
            options,
        })
    }
    pub fn restore(revision: u64, guard: Guard, options: Options) -> Self {
        Self {
            op: "restore",
            source: Source::Restore(revision),
            seed: 0,
            scene_id: String::new(),
            guard,
            options,
        }
    }
}

fn draft(
    root: &Path,
    base: Option<&Intent>,
    req: &Request,
    command: Option<&str>,
) -> Result<Draft, Failure> {
    let mut draft = match (&req.source, base) {
        (Source::Text(_), None) => {
            eirru_direct::create(command.unwrap_or_default(), &req.scene_id, req.seed)?
        }
        (Source::Text(_), Some(p)) => match command {
            Some(instruction) => eirru_direct::edit(p, instruction)?,
            None => Draft {
                intent: p.clone(),
                assumptions: vec![],
            },
        },
        (Source::Changes(changes), Some(p)) => eirru_direct::patch(p, changes)?,
        (Source::Intent(plan), _) => {
            if let Some(prev) = base
                && plan.id != prev.id
            {
                return Err(Failure::input(
                    "SCENE_CONFLICT",
                    "id",
                    "替换意图不能改变项目 ID",
                ));
            }
            Draft {
                intent: (**plan).clone(),
                assumptions: vec![],
            }
        }
        (Source::Restore(n), Some(p)) if *n > 0 && *n <= p.revision => {
            let old = load_intent(root, *n)?;
            Draft {
                intent: old,
                assumptions: vec![format!("恢复第 {n} 版，保留原有历史")],
            }
        }
        _ => {
            return Err(Failure::input(
                "UNKNOWN_REVISION",
                "revision",
                "要恢复的版本不存在",
            ));
        }
    };
    draft.intent.revision = base.map_or(1, |p| p.revision + 1);
    if let Some(base) = base {
        // Restoring earlier decisions must not recycle an ID used in a later take.
        for (kind, &count) in &base.counters {
            let value = draft.intent.counters.entry(kind.clone()).or_default();
            *value = (*value).max(count);
        }
    }
    Ok(draft)
}

fn lookup(root: &Path, versions: &[u64], request: &Request) -> Result<Option<Value>, Failure> {
    let Some(id) = request.options.request_id.as_deref() else {
        return Ok(None);
    };
    if id.trim().is_empty() || id.len() > 160 || id.chars().any(char::is_control) {
        return Err(Failure::input(
            "INVALID_REQUEST_ID",
            "request_id",
            "请求 ID 须为 1–160 字节的有效文本",
        ));
    }
    // Match the f32 decimal representation used in the stored request.
    let wanted: Value = serde_json::from_slice(&serde_json::to_vec(request).unwrap()).unwrap();
    for &n in versions.iter().rev() {
        let dir = path(root, n);
        let stored = load(&dir.join("request.json"))?;
        if stored["options"]["request_id"] == id {
            if stored != wanted {
                return Err(Failure::input(
                    "REQUEST_CONFLICT",
                    "request_id",
                    format!("请求 ID {id} 已用于第 {n} 版的另一条请求"),
                ));
            }
            return Ok(Some(load(&dir.join("receipt.json"))?));
        }
    }
    Ok(None)
}

/// A receipt without this field was produced before appearance selection.
fn saved_appearance(receipt: &Value) -> Result<Appearance, Failure> {
    match receipt.get("appearance") {
        None => Ok(Appearance::Clay),
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| {
            Failure::input("INVALID_PROJECT", "appearance", "项目记录中的外观档位无效")
        }),
    }
}

fn at_revision(root: &Path, n: u64) -> Result<Appearance, Failure> {
    saved_appearance(&load(&path(root, n).join("receipt.json"))?)
}

pub fn apply(root: &Path, req: Request) -> Result<Value, Failure> {
    let creating = req.op == "build";
    let _writer = storage::writer(root, creating)?;
    let versions = revisions(root)?;
    if let Some(receipt) = lookup(root, &versions, &req)? {
        return Ok(receipt);
    }
    let head = versions.last().copied().unwrap_or_default();
    if creating && head != 0 {
        return Err(Failure::input(
            "OUTPUT_CONFLICT",
            "out",
            format!("项目已有 {head} 个版本，请使用 edit 或选择新目录"),
        ));
    }
    if !creating && head == 0 {
        return Err(Failure::input(
            "UNKNOWN_REVISION",
            "project",
            "项目还没有成功的版本",
        ));
    }
    if let Some(n) = req.guard.base_revision
        && n != head
    {
        let diff = load(&path(root, head).join("receipt.json"))?;
        let mut failure = Failure::input(
            "REVISION_CONFLICT",
            "base_revision",
            format!(
                "指定第 {n} 版，当前第 {head} 版，最近变化 {}。请先 query",
                diff["diff"]["changed_ids"]
            ),
        );
        failure.detail = Some(Box::new(
            json!({"current_revision":head,"base_revision":n,"last_diff":diff["diff"]}),
        ));
        return Err(failure);
    }
    let mut base = if head == 0 {
        None
    } else {
        Some(load_intent(root, head)?)
    };
    let previous = base.as_mut().map(eirru_direct::solve).transpose()?;
    let previous_receipt = if head > 0 {
        Some(load(&path(root, head).join("receipt.json"))?)
    } else {
        None
    };
    let old_level = previous_receipt
        .as_ref()
        .map(saved_appearance)
        .transpose()?;
    let old_note = previous_receipt
        .as_ref()
        .and_then(|r| r["prompt_note"].as_str());

    let (command, requested) = if let Source::Text(text) = &req.source {
        let (command, level) = eirru_direct::split_appearance(text, req.options.appearance)?;
        let appearance_only =
            (level.is_some() || req.options.note.is_some()) && command.trim().is_empty();
        ((!appearance_only).then_some(command), level)
    } else {
        (None, req.options.appearance)
    };
    let mut locked = req.guard.locked.clone();
    if let (Some(base), Some(s)) = (&base, command.as_deref()) {
        locked.extend(eirru_direct::requested_locks(base, s)?);
    }
    locked.sort();
    locked.dedup();
    let mut draft = draft(root, base.as_ref(), &req, command.as_deref())?;
    let default_level = draft.intent.default_appearance();
    let appearance = match (requested, &req.source) {
        (Some(level), _) => level,
        (_, Source::Restore(n)) => at_revision(root, *n)?,
        _ => old_level.unwrap_or(default_level),
    };
    let inherited = match &req.source {
        Source::Restore(n) => load(&path(root, *n).join("receipt.json"))?["prompt_note"]
            .as_str()
            .map(str::to_owned),
        _ => old_note.map(str::to_owned),
    };
    let note = req
        .options
        .note
        .as_deref()
        .or(inherited.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let solved = eirru_direct::solve(&mut draft.intent)?;
    let speed_edit = base.as_ref().is_some_and(|p| {
        (matches!(req.source, Source::Text(_)) || matches!(&req.source,Source::Changes(ops) if matches!(&ops[..],[eirru_direct::Change::Retime{..}])))
            && p.sequence.as_ref().and_then(|s| s.car_speed_m_s)
                != draft.intent.sequence.as_ref().and_then(|s| s.car_speed_m_s)
    });
    let mut changes = diff::compare(previous.as_ref(), &solved, &locked, speed_edit)?;
    changes["appearance_changed"] = json!(old_level.is_some_and(|old| old != appearance));
    changes["previous_appearance"] = json!(old_level);
    changes["prompt_note_changed"] = json!(head > 0 && old_note != note);
    if req.options.video && draft.intent.sequence.is_none() {
        return Err(Failure::input(
            "ANIMATION_REQUIRED",
            "video",
            "请指定运动和时长，或省略 --video 创建静帧",
        ));
    }
    let dir = path(root, head + 1);
    let stage = tempfile::Builder::new()
        .prefix(".draft-")
        .tempdir_in(root)
        .map_err(|e| Failure::file("WRITE_ERROR", root, e))?;
    let tmp = stage.path();
    write(&tmp.join("request.json"), &req)?;
    write(&tmp.join("intent.json"), &draft.intent)?;
    write(&tmp.join("scene.json"), &solved.scene)?;
    write(&tmp.join("layout.json"), &solved.layout)?;
    write(&tmp.join("validation.json"), &solved.validation)?;
    let source = prompt::Source::parse(read(&tmp.join("scene.json"))?)?;
    let guide =
        prompt::Prompt::document(&source.doc, appearance, Some(&draft.intent)).with_note(note)?;
    guide.write(tmp)?;
    let render = if req.options.no_preview {
        Value::Null
    } else {
        preview::render(
            tmp,
            &draft.intent,
            &solved,
            req.options.video,
            &source,
            &guide,
        )?
    };
    let mut result = receipt(&dir, &req, &draft, &solved, changes, render, appearance);
    prompt::Prompt::add_paths(&mut result["paths"], &format!("rev-{:06}/", head + 1));
    result["prompt"] = json!(guide.text);
    result["prompt_short"] = json!(guide.short_text);
    if let Some(extra) = note {
        result["prompt_note"] = json!(extra);
    }
    write(&tmp.join("receipt.json"), &result)?;
    fs::rename(tmp, &dir).map_err(|e| Failure::file("WRITE_ERROR", &dir, e))?;
    Ok(result)
}

fn receipt(
    dir: &Path,
    req: &Request,
    draft: &Draft,
    solved: &Solved,
    changes: Value,
    render: Value,
    appearance: Appearance,
) -> Value {
    let p = &draft.intent;
    let timeline=p.sequence.as_ref().map(|s|json!({"story":s.story,"duration_s":s.duration_s,"fps":s.fps,"frame_count":solved.validation["frame_count"]}));
    let name = dir.file_name().unwrap().to_string_lossy();
    let file = |s: &str| format!("{name}/{s}");
    let preview = !req.options.no_preview;
    json!({
        "scene_id":p.id,"revision":p.revision,"version":VERSION,"seed":p.seed,
        "request_id":req.options.request_id,"template":p.world.template,"timeline":timeline,
        "entity_ids":p.entities.iter().map(|e|&e.id).collect::<Vec<_>>(),
        "assumptions":draft.assumptions,"warnings":solved.validation["warnings"],
        "diff":changes,"render":render,"appearance":appearance,
        "paths":{"intent":file("intent.json"),"scene":file("scene.json"),"layout":file("layout.json"),
            "validation":file("validation.json"),"preview":preview.then(||file("preview.png")),
            "plan":preview.then(||file("plan.png")),"video":req.options.video.then(||file("video/reference.mp4"))}
    })
}

pub fn query(
    root: &Path,
    revision: Option<u64>,
    id: Option<&str>,
    history: bool,
    full: bool,
) -> Result<Value, Failure> {
    let versions = revisions(root)?;
    let latest = versions.last().copied().unwrap_or_default();
    let n = revision.unwrap_or(latest);
    if !versions.contains(&n) {
        return Err(Failure::input(
            "UNKNOWN_REVISION",
            "revision",
            format!("找不到第 {n} 版，当前第 {latest} 版"),
        ));
    }
    let dir = path(root, n);
    let mut result = load(&dir.join("receipt.json"))?;
    result["appearance"] = json!(saved_appearance(&result)?);
    result["current_revision"] = json!(latest);
    let layout = load(&dir.join("layout.json"))?;
    result["camera"] = layout["camera"].clone();
    if let Some(id) = id {
        result["object"] = if id == "camera" {
            layout["camera"].clone()
        } else if let Some(e) = layout["entities"]
            .as_array()
            .and_then(|v| v.iter().find(|e| e["id"] == id))
        {
            e.clone()
        } else if let Some(anchor) = layout["world_anchors"].get(id) {
            anchor.clone()
        } else {
            return Err(Failure::input(
                "UNKNOWN_TARGET",
                "id",
                format!("没有找到 {id}"),
            ));
        };
    } else {
        result["entities"] = layout["entities"].clone();
    }
    if full {
        result["intent"] = load(&dir.join("intent.json"))?;
        result["validation"] = load(&dir.join("validation.json"))?;
    }
    if history {
        let mut items = vec![];
        for version in versions {
            let p = path(root, version);
            let receipt = load(&p.join("receipt.json"))?;
            let request = load(&p.join("request.json"))?;
            items.push(json!({"revision":version,"op":request["op"],"request_id":receipt["request_id"],
                "text":request["source"]["text"],"appearance":saved_appearance(&receipt)?,"restored_from":request["source"]["restore"],"changed_ids":receipt["diff"]["changed_ids"]}));
        }
        result["history"] = json!(items);
    }
    Ok(result)
}

pub fn run(root: &Path, request: Request) -> Result<(Value, String), Failure> {
    let result = apply(root, request)?;
    let paths = &result["paths"];
    let out = ["video", "preview", "scene"]
        .into_iter()
        .find_map(|key| paths[key].as_str())
        .ok_or_else(|| {
            Failure::input("INVALID_PROJECT", "receipt.paths", "项目回执缺少输出路径")
        })?;
    let mut text = format!(
        "{} · 第 {} 版 · {} → {}",
        result["scene_id"].as_str().unwrap_or("Eirru"),
        result["revision"],
        saved_appearance(&result)?.label(),
        root.join(out).display()
    );
    if let Some(file) = paths["prompt"].as_str() {
        text.push_str(&format!("\n  提示词 → {}", root.join(file).display()));
    }
    text.push_str(&format!("\n  变动对象 {}", result["diff"]["changed_ids"]));
    for note in result["assumptions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        text.push_str(&format!("\n  {note}"));
    }
    if result["warnings"].as_array().is_some_and(|w| !w.is_empty()) {
        text.push_str(&format!("\n  取景提示 {}", result["warnings"]));
    }
    Ok((result, text))
}
