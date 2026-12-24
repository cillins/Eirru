//! Compile one validated camera take to a prompt. The text depends on the
//! resolved motion and the selected render, never on a user's edit history.
mod composition;
mod events;
mod shots;
pub(crate) use shots::{ShotPrompt, still_cue};

use crate::{Failure, export, project, read_scene, reference, sampling::Selection};
use eirru_core::{Animation, Appearance, Document, Duel, Scene};
use eirru_direct::Intent;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Options {
    /// Scene JSON or project directory
    source: PathBuf,
    /// Project revision (default latest)
    #[arg(long)]
    revision: Option<u64>,
    /// Match an appearance override, otherwise use the project selection or director
    #[arg(long, visible_alias = "detail")]
    appearance: Option<Appearance>,
    /// Generate guidance for just one reference image
    #[arg(long, conflicts_with = "time")]
    frame: Option<u32>,
    /// Generate guidance for just one sampled time
    #[arg(long, allow_negative_numbers = true)]
    time: Option<f64>,
    /// Select a one-based camera shot. Event times start at zero for this shot.
    #[arg(long, conflicts_with_all=["frame","time"])]
    shot: Option<usize>,
    /// Print the short version without time ranges
    #[arg(long)]
    short: bool,
    /// Optional creative direction appended verbatim to both versions
    #[arg(long)]
    note: Option<String>,
    /// Save the selected text to a new UTF-8 file
    #[arg(long)]
    out: Option<PathBuf>,
}

pub(crate) struct Source {
    pub doc: Document,
    pub bytes: Vec<u8>,
    pub appearance: Appearance,
    pub intent: Option<Intent>,
    pub note: Option<String>,
}

impl Source {
    pub fn read(path: &Path, revision: Option<u64>) -> Result<Self, Failure> {
        if path.is_dir() {
            return project::snapshot(path, revision);
        }
        if revision.is_some() {
            return Err(Failure::input(
                "INVALID_ARGUMENTS",
                "--revision",
                "指定版本时请传入项目目录",
            ));
        }
        let (doc, bytes) = read_scene(path)?;
        Ok(Self {
            doc,
            bytes,
            appearance: Appearance::PRIMARY,
            intent: None,
            note: None,
        })
    }
    pub fn parse(bytes: Vec<u8>) -> Result<Self, Failure> {
        Ok(Self {
            doc: Document::parse(&bytes)?,
            bytes,
            appearance: Appearance::PRIMARY,
            intent: None,
            note: None,
        })
    }
    pub fn scene(&self) -> &Scene {
        match &self.doc {
            Document::Still(s) => s,
            Document::Animated(a) => a.base(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Role {
    id: String,
    label: String,
    color: Option<&'static str>,
    initial_position: &'static str,
}

#[derive(Serialize)]
pub(crate) struct Segment {
    start_s: f64,
    end_s: f64,
    text: String,
    #[serde(skip)]
    brief: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct Prompt {
    schema: &'static str,
    language: &'static str,
    scene_id: String,
    revision: u64,
    pub appearance: Appearance,
    medium: &'static str,
    duration_s: Option<f64>,
    sample_time_s: Option<f64>,
    camera: String,
    roles: Vec<Role>,
    segments: Vec<Segment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<ShotPrompt>,
    pub text: String,
    pub short_text: String,
}

pub(crate) fn number(v: f64) -> String {
    format!("{v:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

impl Prompt {
    pub fn document(doc: &Document, appearance: Appearance, intent: Option<&Intent>) -> Self {
        match doc {
            Document::Still(s) => Self::still(s, appearance, intent, None, None, None),
            Document::Animated(a) => Self::movie(a, appearance, intent),
        }
    }

    pub fn movie(a: &Animation, appearance: Appearance, intent: Option<&Intent>) -> Self {
        Self::compose(a.base(), Some(a), appearance, intent, None, a.duel(), None)
    }

    pub fn still(
        scene: &Scene,
        appearance: Appearance,
        intent: Option<&Intent>,
        time: Option<f64>,
        pair: Option<&Duel>,
        cue: Option<&str>,
    ) -> Self {
        Self::compose(scene, None, appearance, intent, time, pair, cue)
    }

    fn compose(
        scene: &Scene,
        a: Option<&Animation>,
        appearance: Appearance,
        intent: Option<&Intent>,
        time: Option<f64>,
        pair: Option<&Duel>,
        cue: Option<&str>,
    ) -> Self {
        let color = matches!(appearance, Appearance::Director | Appearance::Action);
        let roles = composition::roles(scene, pair, color);
        let camera = composition::camera(scene, a, &roles);
        let layout = if let Some(cue) = cue {
            format!("{cue}。")
        } else if a.is_some_and(|anim| anim.shots().iter().any(|s| s.cue.is_some())) {
            String::new()
        } else {
            composition::layout(scene, intent, &roles, time.is_none(), a)
        };
        let identity = composition::identity(&roles, a.is_some());
        let direction = if cue.is_some() {
            "保留主体姿态、位置与遮挡关系，按成片设定补全外观，忽略白模造型和配色。".to_owned()
        } else {
            composition::guidance(scene, appearance, &roles, a)
        };
        let (segments, shots) = a
            .map(|a| shots::compile(a, &roles, &direction, color))
            .unwrap_or_default();
        let intro = if let Some(anim) = a {
            let views = shots.len().max(1);
            if views > 1 {
                format!(
                    "{} 秒，{views} 个镜头。{camera}。",
                    number(anim.duration_s())
                )
            } else {
                format!("{} 秒，一镜到底。{camera}。", number(anim.duration_s()))
            }
        } else {
            format!("以参考图为构图依据，{camera}。")
        };
        let header = format!("{intro}{identity}{layout}");
        let mut lines = vec![header.clone()];
        for e in &segments {
            lines.push(format!(
                "{}–{} 秒，{}。",
                number(e.start_s),
                number(e.end_s),
                e.text
            ));
        }
        lines.push(direction.clone());
        let summary = segments
            .iter()
            .map(|s| s.brief.as_deref().unwrap_or(&s.text))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("。");
        let brief = match (roles.is_empty(), appearance, a.is_some()) {
            (false, Appearance::Director, true) if a.is_some_and(|a| a.duel().is_some()) => {
                "走位只作大致参考，两人进退有先后。补全自然动作，忽略白模的造型、配色和滑动感。"
            }
            (false, Appearance::Director, true) => {
                "参考运镜和走位，自然补全动作，忽略白模的造型、配色和滑动感。"
            }
            (false, _, true) => "参考走位和动作节奏，按成片要求生成外观。",
            (false, _, false) => "保留人物的位置和朝向，忽略白模外形与配色。",
            (true, _, _) => "按成片要求生成外观，保留构图与遮挡关系。",
        };
        let header = if shots.len() > 1 {
            format!("{intro}{identity}")
        } else {
            header
        };
        let short_text = if summary.is_empty() {
            format!("{header}{brief}")
        } else {
            format!("{header}{summary}。{brief}")
        };
        Self {
            schema: "eirru.prompt/0.8",
            language: "zh-CN",
            scene_id: scene.id().to_owned(),
            revision: scene.revision(),
            appearance,
            medium: if a.is_some() { "video" } else { "image" },
            duration_s: a.map(Animation::duration_s),
            sample_time_s: time,
            camera,
            roles,
            segments,
            shots,
            text: lines.join("\n"),
            short_text,
        }
    }

    pub fn with_note(mut self, note: Option<&str>) -> Result<Self, Failure> {
        if let Some(s) = note.map(str::trim).filter(|s| !s.is_empty()) {
            if s.chars().count() > eirru_direct::MAX_PROMPT
                || s.chars().any(|c| c.is_control() && !c.is_whitespace())
            {
                return Err(Failure::input(
                    "INVALID_PROMPT",
                    "--note",
                    "补充要求须为不超过 4096 字符的有效文本",
                ));
            }
            for text in [&mut self.text, &mut self.short_text].into_iter().chain(
                self.shots
                    .iter_mut()
                    .flat_map(|g| [&mut g.text, &mut g.short_text]),
            ) {
                text.push('\n');
                text.push_str(s);
            }
        }
        Ok(self)
    }

    pub(crate) fn for_shot(&self, index: usize) -> Result<Value, Failure> {
        if self.medium != "video" {
            return Err(crate::sampling::animation_required());
        }
        if self.shots.is_empty() && index == 1 {
            return Ok(json!(self));
        }
        let Some(shot) = index.checked_sub(1).and_then(|i| self.shots.get(i)) else {
            return Err(Failure::input(
                "SHOT_OUT_OF_RANGE",
                "--shot",
                "请使用从 1 开始、在当前剪辑范围内的镜头编号",
            ));
        };
        let mut result = json!(shot);
        result["schema"] = json!("eirru.shot-prompt/1");
        result["scene_id"] = json!(self.scene_id);
        result["revision"] = json!(self.revision);
        result["appearance"] = json!(self.appearance);
        result["language"] = json!(self.language);
        result["medium"] = json!(self.medium);
        Ok(result)
    }

    pub fn write_shot(&self, dir: &Path, index: usize) -> Result<(), Failure> {
        let guide = self.for_shot(index)?;
        for (name, key) in [("prompt.txt", "text"), ("prompt-short.txt", "short_text")] {
            write_text(&dir.join(name), guide[key].as_str().expect("shot text"))?;
        }
        export::report(&dir.join("prompt.json"), &guide)
    }

    pub fn write(&self, dir: &Path) -> Result<(), Failure> {
        write_text(&dir.join("prompt.txt"), &self.text)?;
        write_text(&dir.join("prompt-short.txt"), &self.short_text)?;
        export::report(&dir.join("prompt.json"), &json!(self))
    }

    pub fn paths(prefix: &str) -> Value {
        json!({"prompt":format!("{prefix}prompt.txt"),"prompt_short":format!("{prefix}prompt-short.txt"),"prompt_data":format!("{prefix}prompt.json")})
    }
    pub fn add_paths(paths: &mut Value, prefix: &str) {
        paths
            .as_object_mut()
            .expect("path object")
            .extend(Self::paths(prefix).as_object().unwrap().clone());
    }
}

fn write_text(file: &Path, text: &str) -> Result<(), Failure> {
    export::write_file(file, |out| {
        writeln!(out, "{text}").map_err(|e| Failure::file("WRITE_ERROR", file, e))
    })
}

pub fn run(o: &Options) -> Result<(Value, String), Failure> {
    let source = Source::read(&o.source, o.revision)?;
    let appearance = o.appearance.unwrap_or(source.appearance);
    let intent = source.intent.as_ref();
    let prompt = if o.frame.is_some() || o.time.is_some() {
        let cue = still_cue(&source.doc, o.frame, o.time);
        let pair = match &source.doc {
            Document::Animated(a) => a.duel().cloned(),
            Document::Still(_) => None,
        };
        let (scene, receipt) = Selection::at(o.frame, o.time)?.resolve(source.doc)?;
        Prompt::still(
            &scene,
            appearance,
            intent,
            receipt["sample"]["time_s"].as_f64(),
            pair.as_ref(),
            cue.as_deref(),
        )
    } else {
        Prompt::document(&source.doc, appearance, intent)
    }
    .with_note(o.note.as_deref().or(source.note.as_deref()))?;
    let mut result = match o.shot {
        Some(i) => prompt.for_shot(i)?,
        None => json!(prompt),
    };
    let selected = if o.short { "short_text" } else { "text" };
    let text = result[selected].as_str().expect("prompt text").to_owned();
    if let Some(out) = &o.out {
        reference::protect_history(out)?;
        if out
            .try_exists()
            .map_err(|e| Failure::file("WRITE_ERROR", out, e))?
        {
            return Err(Failure::input(
                "OUTPUT_CONFLICT",
                "--out",
                "请选择新的提示词文件",
            ));
        }
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| Failure::file("WRITE_ERROR", parent, e))?;
        }
        write_text(out, &text)?;
    }
    result["selected"] = json!(selected);
    result["out"] = json!(o.out);
    Ok((result, text))
}
