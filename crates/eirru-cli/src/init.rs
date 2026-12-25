//! Check the bundle before publishing a user skill. Only previews need a GPU.
mod skill;
use crate::{Command, Failure, Selection, execute, library, model, read_scene, success_receipt};
use eirru_core::Document;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

const EXAMPLE: &str = "examples/agent/sliding-doors.model.json";
const FRAMES: u32 = 96;

#[derive(clap::Args)]
pub struct Options {
    /// Extracted Eirru directory or source checkout (auto-detected beside the CLI)
    #[arg(long)]
    root: Option<PathBuf>,
    /// Also render a local PNG using a graphics adapter
    #[arg(long)]
    preview: bool,
    /// Current agent's user skills directory (default: EIRRU_SKILLS_DIR or ~/.agents/skills)
    #[arg(long, value_name = "DIR", conflicts_with = "no_skill")]
    skills_dir: Option<PathBuf>,
    /// Only check the bundle, without writing to the user's skills directory
    #[arg(long)]
    no_skill: bool,
}

pub fn capabilities() -> Value {
    json!({
        "native": true, "command": "init", "example": EXAMPLE,
        "frames": FRAMES, "preview": "--preview",
        "skill": {"name": skill::NAME, "default": true, "scope": "user",
                  "directory_flag": "--skills-dir", "skip_flag": "--no-skill"}
    })
}

fn required(path: PathBuf) -> Result<PathBuf, Failure> {
    if !path.is_file() {
        return Err(Failure::file(
            "READ_ERROR",
            &path,
            "missing Eirru file; check --root",
        ));
    }
    Ok(path)
}

pub fn run(options: &Options) -> Result<(Value, String), Failure> {
    let bin = env::current_exe().map_err(|e| Failure::file("READ_ERROR", Path::new("eirru"), e))?;
    let root = options
        .root
        .as_deref()
        .or_else(|| {
            // A partial bundle inside a checkout must fail its own check, not use
            // examples from the enclosing checkout.
            bin.ancestors().skip(1).find(|dir| {
                dir.join(EXAMPLE).is_file() || dir.join("docs/cli-modeling.zh-CN.md").is_file()
            })
        })
        .unwrap_or(Path::new("."));
    let root = fs::canonicalize(root).map_err(|e| Failure::file("READ_ERROR", root, e))?;
    let guide = required(if root.join("SKILL.md").is_file() {
        root.join("SKILL.md")
    } else {
        root.join("skills/SKILL.md")
    })?;
    let cli_modeling = required(root.join("docs/cli-modeling.zh-CN.md"))?;
    let modeling = required(root.join("docs/modeling.zh-CN.md"))?;
    let sdk = root.join("sdk/python");
    let example = root.join(EXAMPLE);
    let value = model::batch_file(&example)?;
    let out = env::current_dir()
        .map_err(|e| Failure::file("READ_ERROR", Path::new("."), e))?
        .join("out");
    fs::create_dir_all(&out).map_err(|e| Failure::file("WRITE_ERROR", &out, e))?;
    // Keep the run only after the complete check succeeds. Never reuse a prior run.
    let dir = tempfile::Builder::new()
        .prefix("init.")
        .tempdir_in(&out)
        .map_err(|e| Failure::file("WRITE_ERROR", &out, e))?;
    let scene = dir.path().join("shot.json");
    library::write_new(&scene, &serde_json::to_vec(&value).expect("JSON value"))?;
    let Document::Animated(animation) = read_scene(&scene)?.0 else {
        return Err(crate::sampling::animation_required());
    };
    if animation.base().id() != "sliding-doors" {
        return Err(Failure::input(
            "INIT_CHECK_FAILED",
            example.display().to_string(),
            "expected the bundled sliding-doors scene",
        ));
    }
    let review = animation.review_with(animation.base().render_appearance())?;
    if review.frame_count != FRAMES
        || !review.warnings.is_empty()
        || !review.framing_warnings.is_empty()
    {
        return Err(Failure::input(
            "INIT_CHECK_FAILED",
            example.display().to_string(),
            format!(
                "expected {FRAMES} frames without warnings, got {} frames and {} warnings",
                review.frame_count,
                review.warnings.len() + review.framing_warnings.len()
            ),
        ));
    }
    let preview = if options.preview {
        let image = dir.path().join("preview.png");
        execute(
            &Command::Render {
                scene: scene.clone(),
                revision: None,
                plan_view: false,
                selection: Selection::at(Some(FRAMES / 2), None)?,
                appearance: None,
                out: image.clone(),
            },
            Instant::now(),
        )?;
        Some(image)
    } else {
        None
    };
    let skill = if options.no_skill {
        None
    } else {
        Some(skill::prepare(
            options.skills_dir.as_deref(),
            &root,
            &guide,
            &bin,
        )?)
    };
    let receipt = dir.path().join("receipt.json");
    let result = json!({
        "root": root, "bin": bin, "guide": guide, "cli_modeling": cli_modeling, "modeling": modeling,
        "sdk": sdk.join("eirru.py").is_file().then_some(sdk),
        "scene": scene, "preview": preview, "frames": review.frame_count, "warnings": review.warnings,
        "framing_warnings": review.framing_warnings, "receipt": receipt,
        "skill": skill.as_ref().map(skill::Install::report)
    });
    let record = success_receipt("init", result.clone());
    library::write_new(
        &receipt,
        &serde_json::to_vec(&record).expect("JSON receipt"),
    )?;
    if let Some(skill) = skill {
        skill.publish()?;
    }
    let _ = dir.keep();
    Ok((result, "Eirru 初始化成功".to_owned()))
}
