//! Shared entry point for the Eirru CLI and the design document's director command.
mod export;
mod library;
mod mcp;
mod model;
mod project;
mod prompt;
mod reference;
mod sampling;
mod video;
use sampling::Selection;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use eirru_core::{Appearance, Document, MAX_INPUT_BYTES, Scene, SceneError};
use eirru_render::{RenderError, Renderer};
use serde::Serialize;
use serde_json::{Value, json};
use tempfile::NamedTempFile;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(
    name = "Eirru",
    version,
    about = "Eirru — direct, edit and render 3D motion references from Chinese or JSON"
)]
struct Args {
    /// Write one machine-readable JSON receipt to stdout
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Model geometry natively with single commands or a JSON batch
    Model(model::Options),
    /// Check, publish and place versioned procedural assets
    Asset(library::AssetArgs),
    /// Archive screenplays, shot snapshots and prompts, or replay one shot
    Story(library::StoryArgs),
    /// Export a motion reference or compare all six appearance modes
    Reference(reference::Options),
    /// Generate a Chinese video prompt from a project or scene without rendering
    Prompt(prompt::Options),
    /// Build a revisioned 3D project from Chinese instructions or an agent intent
    Build {
        #[command(flatten)]
        description: project::Instruction,
        /// New or empty project directory
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value = "shot")]
        name: String,
        #[command(flatten)]
        options: project::Options,
    },
    /// Apply a follow-up instruction, preserving all earlier revisions
    Edit {
        project: PathBuf,
        #[command(flatten)]
        description: project::Instruction,
        #[command(flatten)]
        guard: project::Guard,
        #[command(flatten)]
        options: project::Options,
    },
    /// Atomically apply a JSON list of local changes to an existing project
    Patch {
        project: PathBuf,
        /// JSON array of typed scene operations
        changes: PathBuf,
        #[command(flatten)]
        guard: project::Guard,
        #[command(flatten)]
        options: project::Options,
    },
    /// Restore an earlier revision as a new one
    Restore {
        project: PathBuf,
        revision: u64,
        #[command(flatten)]
        guard: project::Guard,
        #[command(flatten)]
        options: project::Options,
    },
    /// Inspect a project, its history or one object without a GPU
    Query {
        project: PathBuf,
        #[arg(long)]
        revision: Option<u64>,
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        history: bool,
        #[arg(long)]
        full: bool,
    },
    /// Serve local Agent tools using JSON-RPC on stdin/stdout
    Mcp {
        /// Directory containing the named projects accessible to the client
        #[arg(long)]
        root: PathBuf,
    },
    /// List available assets, spatial relations and camera options
    Capabilities,
    /// Request a graphics device and verify a small off-screen pixel readback
    Doctor,
    /// Check scene data and project head and foot landmarks without using the GPU
    Validate {
        scene: PathBuf,
        /// Examine the full shot for camera intersections, occlusion and framing
        #[arg(long)]
        all_frames: bool,
        #[command(flatten)]
        selection: Selection,
    },
    /// Change one path speed around a fixed event, keeping other actions and camera locked
    Retime {
        scene: PathBuf,
        /// ID of a move or walk clip
        #[arg(long)]
        clip: String,
        /// Speed multiplier, for example 1.2 for a 20 percent increase
        #[arg(long)]
        factor: f64,
        /// Seconds at which the object must keep its original position
        #[arg(long, value_name = "SECONDS")]
        anchor: f64,
        /// New JSON revision. Existing files are never replaced
        #[arg(long, value_name = "SCENE.json")]
        out: PathBuf,
    },
    /// Export a timeline, PNG references, trajectory and a verified MP4
    Animate {
        scene: PathBuf,
        /// New or empty shot directory
        #[arg(long, value_name = "DIRECTORY")]
        out: PathBuf,
        #[command(flatten)]
        options: export::Options,
    },
    /// Render an off-screen frame to a PNG
    Render {
        scene: PathBuf,
        #[command(flatten)]
        selection: Selection,
        /// Appearance: pose, minimal, structure, clay, director (default for v0.3) or action
        #[arg(long, visible_alias = "detail")]
        appearance: Option<Appearance>,
        /// Destination PNG path
        #[arg(long, value_name = "IMAGE.png")]
        out: PathBuf,
    },
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Model(_) => "model",
            Self::Asset(_) => "asset",
            Self::Story(_) => "story",
            Self::Reference(_) => "reference",
            Self::Prompt(_) => "prompt",
            Self::Build { .. } => "build",
            Self::Edit { .. } => "edit",
            Self::Patch { .. } => "patch",
            Self::Restore { .. } => "restore",
            Self::Query { .. } => "query",
            Self::Mcp { .. } => "mcp",
            Self::Capabilities => "capabilities",
            Self::Doctor => "doctor",
            Self::Validate { .. } => "validate",
            Self::Animate { .. } => "animate",
            Self::Retime { .. } => "retime",
            Self::Render { .. } => "render",
        }
    }
}

#[derive(Serialize)]
struct Failure {
    #[serde(skip)]
    exit: u8,
    #[serde(flatten)]
    detail: Option<Box<Value>>,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    message: String,
}

impl Failure {
    fn input(code: &'static str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            exit: 2,
            detail: None,
            code,
            path: Some(path.into()),
            message: message.into(),
        }
    }

    fn file(code: &'static str, path: &Path, error: impl std::fmt::Display) -> Self {
        Self {
            exit: 4,
            detail: None,
            code,
            path: Some(path.display().to_string()),
            message: error.to_string(),
        }
    }
}

impl From<SceneError> for Failure {
    fn from(e: SceneError) -> Self {
        Self {
            exit: 2,
            detail: None,
            code: e.code,
            path: Some(e.path),
            message: e.message,
        }
    }
}

impl From<RenderError> for Failure {
    fn from(e: RenderError) -> Self {
        Self {
            exit: 3,
            detail: None,
            code: e.code(),
            path: None,
            message: e.to_string(),
        }
    }
}

fn read_scene(path: &Path) -> Result<(Document, Vec<u8>), Failure> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_INPUT_BYTES as u64 + 1).read_to_end(&mut data))
        .map_err(|e| Failure::file("READ_ERROR", path, e))?;
    Ok((Document::parse(&data)?, data))
}

fn instance_summary(scene: &Scene) -> Value {
    Value::Array(scene.instances().iter().map(|i|json!({
        "id":i.id,"asset":i.asset.id,"label":i.label(),"version":i.asset.version,
        "parts":i.asset.part_count(),"parameters":i.asset.parameters,
        "at":i.at,"yaw_deg":i.yaw_deg,"scale":i.scale,"anchors":i.anchors(),
        "asset_crc32":format!("{:08x}",crc32fast::hash(&serde_json::to_vec(&i.asset).unwrap()))
    })).collect())
}

fn summary(scene: &Scene) -> Value {
    let mut result = json!({
        "schema": scene.schema(),
        "scene_id": scene.id(),
        "revision": scene.revision(),
        "seed": scene.seed(),
        "object_count": scene.objects().len(),
        "output": scene.output(),
        "projections": scene.projections()
    });
    if !scene.instances().is_empty() {
        result["instances"] = instance_summary(scene);
    }
    result
}

fn prepare_output(input: &Path, out: &Path) -> Result<NamedTempFile, Failure> {
    if let Ok(existing) = fs::canonicalize(out) {
        if fs::canonicalize(input).is_ok_and(|src| src == existing) {
            return Err(Failure {
                exit: 2,
                detail: None,
                code: "OUTPUT_CONFLICT",
                path: Some("--out".into()),
                message: "output would overwrite the input scene".into(),
            });
        }
        if !existing.is_file() {
            return Err(Failure::file("WRITE_ERROR", out, "expected a regular file"));
        }
    }
    let dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)
        .and_then(|_| NamedTempFile::new_in(dir))
        .map_err(|e| Failure::file("WRITE_ERROR", out, e))
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_micros() as f64 / 1000.0
}

fn execute(command: &Command, start: Instant) -> Result<(Value, String), Failure> {
    match command {
        Command::Model(opts) => model::run(opts),
        Command::Asset(opts) => library::asset(opts),
        Command::Story(opts) => library::story(opts),
        Command::Reference(opts) => reference::run(opts, start),
        Command::Prompt(opts) => prompt::run(opts),
        Command::Build {
            description,
            out,
            seed,
            name,
            options,
        } => project::run(
            out,
            project::Request::from_cli(
                "build",
                description,
                *seed,
                name,
                Default::default(),
                options.clone(),
            )?,
        ),
        Command::Edit {
            project,
            description,
            guard,
            options,
        } => project::run(
            project,
            project::Request::from_cli("edit", description, 0, "", guard.clone(), options.clone())?,
        ),
        Command::Patch {
            project,
            changes,
            guard,
            options,
        } => project::run(
            project,
            project::Request::patch(changes, guard.clone(), options.clone())?,
        ),
        Command::Restore {
            project,
            revision,
            guard,
            options,
        } => project::run(
            project,
            project::Request::restore(*revision, guard.clone(), options.clone()),
        ),
        Command::Query {
            project,
            revision,
            id,
            history,
            full,
        } => {
            let value = project::query(project, *revision, id.as_deref(), *history, *full)?;
            let text = serde_json::to_string_pretty(&value).unwrap();
            Ok((value, text))
        }
        Command::Mcp { .. } => unreachable!("stdio has its own event loop"),
        Command::Capabilities => {
            let value = eirru_direct::capabilities();
            let text = serde_json::to_string_pretty(&value).unwrap();
            Ok((value, text))
        }
        Command::Retime {
            scene: path,
            clip,
            factor,
            anchor,
            out,
        } => {
            let Document::Animated(a) = read_scene(path)?.0 else {
                return Err(sampling::animation_required());
            };
            let updated = a.retime(clip, *factor, *anchor)?;
            let index = a.clips().iter().position(|c| c.id == *clip).unwrap();
            let before = &a.clips()[index];
            let after = &updated.clips()[index];
            let mut file = prepare_output(path, out)?;
            let mut bytes = serde_json::to_vec_pretty(&updated)
                .map_err(|e| Failure::file("WRITE_ERROR", out, e))?;
            bytes.push(b'\n');
            if bytes.len() > MAX_INPUT_BYTES {
                return Err(Failure {
                    exit: 2,
                    detail: None,
                    code: "INPUT_LIMIT",
                    path: Some("--out".into()),
                    message: "new revision exceeds 8 MiB".into(),
                });
            }
            file.write_all(&bytes)
                .map_err(|e| Failure::file("WRITE_ERROR", out, e))?;
            file.persist_noclobber(out)
                .map_err(|e| Failure::file("WRITE_ERROR", out, e.error))?;
            let receipt = json!({"path":out.display().to_string(),"scene_id":updated.base().id(),"revision":updated.base().revision(),
                "factor":factor,"anchor_s":anchor,"before":before,"after":after,"other_tracks_locked":true});
            let msg = format!(
                "{} · {:.2} → {:.2} m/s, anchor {anchor} s → {}",
                clip,
                before.peak_speed_m_s,
                after.peak_speed_m_s,
                out.display()
            );
            Ok((receipt, msg))
        }
        Command::Animate {
            scene: path,
            out,
            options,
        } => {
            let (document, source) = read_scene(path)?;
            let Document::Animated(animation) = document else {
                return Err(sampling::animation_required());
            };
            export::run(&animation, &source, out, options, start)
        }
        Command::Doctor => {
            let renderer = Renderer::new()?;
            let info = renderer.info();
            let message = format!(
                "{} / {} — off-screen readback verified",
                info.backend, info.adapter
            );
            Ok((json!(info), message))
        }
        Command::Validate {
            scene: path,
            selection,
            all_frames,
        } => {
            let (doc, _) = read_scene(path)?;
            let review = match (&doc, *all_frames) {
                (Document::Animated(a), true) => Some(a.review()?),
                (Document::Still(_), true) => return Err(sampling::animation_required()),
                _ => None,
            };
            let (scene, mut result) = selection.resolve(doc)?;
            let mut message = format!(
                "{} rev {}: {} objects, {}×{} clay",
                scene.id(),
                scene.revision(),
                scene.objects().len(),
                scene.output().width,
                scene.output().height
            );
            if let Some(track) = result.get("timeline") {
                message.push_str(&format!(
                    "\n  {} frames at {} fps, sampling {} s",
                    track["frame_count"], track["fps"], result["sample"]["time_s"]
                ));
            }
            if let Some(review) = review {
                message.push_str(&format!(
                    "\n  Checked {} frames, {} warnings",
                    review.frame_count,
                    review.warnings.len()
                ));
                for (actor, g) in &review.grounding {
                    message.push_str(&format!(
                        "\n  {actor} · {} supported frames · max plant drift {:.4} mm · contact error {:.4} mm · penetration {:.4} mm",
                        g.supported_frames,g.max_locked_drift_mm,g.max_support_error_mm,g.max_landmark_penetration_mm
                    ));
                }
                for w in &review.warnings {
                    message.push_str(&format!(
                        "\n  {} · {} · frame {} · {} frames affected",
                        w.code, w.target, w.first_frame, w.affected_frames
                    ));
                }
                result["review"] = json!(review);
            }
            for p in scene.projections() {
                if let (Some(head), Some(feet)) = (p.head_px, p.feet_px) {
                    message.push_str(&format!(
                        "\n  {}: head ({:.2}, {:.2}), feet ({:.2}, {:.2}) px, in frame: {}",
                        p.id, head[0], head[1], feet[0], feet[1], p.in_frame
                    ));
                } else {
                    message.push_str(&format!("\n  {}: outside the camera view", p.id));
                }
            }
            Ok((result, message))
        }
        Command::Render {
            scene: path,
            out,
            selection,
            appearance,
        } => {
            let doc = read_scene(path)?.0;
            let appearance = appearance.unwrap_or(match &doc {
                Document::Animated(a) => a.base().render_appearance(),
                Document::Still(s) => s.render_appearance(),
            });
            let (scene, mut result) = selection.resolve(doc)?;
            let mut tmp = prepare_output(path, out)?;
            let init = Instant::now();
            let renderer = Renderer::new()?;
            let device_ms = elapsed_ms(init);
            let draw = Instant::now();
            let image = renderer.render_with(&scene, appearance)?;
            let draw_ms = elapsed_ms(draw);
            let export = Instant::now();
            let write_error = |e| Failure::file("WRITE_ERROR", out, e);
            {
                let mut writer = BufWriter::new(tmp.as_file_mut());
                image
                    .write_png(&mut writer)
                    .map_err(|e| Failure::file("PNG_ERROR", out, e))?;
                writer.flush().map_err(write_error)?;
            }
            let bytes = tmp.as_file().metadata().map_err(write_error)?.len();
            tmp.persist(out).map_err(|e| write_error(e.error))?;
            let export_ms = elapsed_ms(export);
            let total = elapsed_ms(start);
            result["path"] = json!(out.display().to_string());
            result["bytes"] = json!(bytes);
            result["appearance"] = json!(appearance);
            result["gpu"] = json!(renderer.info());
            result["row_pitch_bytes"] = json!(image.row_pitch_bytes);
            result["msaa_samples"] = json!(image.samples);
            result["timing_ms"] = json!({
                "device_and_probe": device_ms, "draw_and_readback": draw_ms, "png_and_write": export_ms, "total": total
            });
            let message = format!(
                "{}×{} PNG · {appearance} → {} ({} / {:.1} ms)",
                image.width,
                image.height,
                out.display(),
                renderer.info().backend,
                total
            );
            Ok((result, message))
        }
    }
}

fn emit(op: &str, json_mode: bool, result: Result<(Value, String), Failure>) -> ExitCode {
    let mut receipt = json!({"op": op, "version": VERSION, "ok": result.is_ok()});
    let (code, text) = match result {
        Ok((data, message)) => {
            receipt["result"] = data;
            (0, message)
        }
        Err(e) => {
            let location = e
                .path
                .as_ref()
                .map(|s| format!(" at {s}"))
                .unwrap_or_default();
            let message = format!("{}{location}: {}", e.code, e.message);
            receipt["error"] = json!(e);
            (e.exit, message)
        }
    };
    let written = if json_mode {
        writeln!(io::stdout().lock(), "{receipt}")
    } else if code == 0 {
        writeln!(io::stdout().lock(), "{text}")
    } else {
        writeln!(io::stderr().lock(), "{text}")
    };
    if written.is_err() {
        ExitCode::from(4)
    } else {
        ExitCode::from(code)
    }
}

pub fn run() -> ExitCode {
    let start = Instant::now();
    let argv: Vec<OsString> = std::env::args_os().collect();
    match Args::try_parse_from(&argv) {
        Ok(Args {
            command: Command::Mcp { root },
            ..
        }) => match mcp::serve(&root) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("MCP I/O: {e}");
                ExitCode::from(4)
            }
        },
        Ok(args) => emit(
            args.command.name(),
            args.json,
            execute(&args.command, start),
        ),
        Err(e) => {
            let json = argv
                .iter()
                .take_while(|a| *a != "--")
                .any(|a| a == "--json");
            if !json {
                let _ = e.print();
                return ExitCode::from(e.exit_code() as u8);
            }
            let op = argv
                .iter()
                .skip(1)
                .filter_map(|s| s.to_str())
                .find(|arg| {
                    matches!(
                        *arg,
                        "doctor"
                            | "model"
                            | "asset"
                            | "story"
                            | "reference"
                            | "prompt"
                            | "validate"
                            | "render"
                            | "animate"
                            | "retime"
                            | "build"
                            | "edit"
                            | "restore"
                            | "patch"
                            | "query"
                            | "capabilities"
                            | "mcp"
                    )
                })
                .unwrap_or("cli");
            if e.exit_code() == 0 {
                emit(
                    op,
                    true,
                    Ok((json!({"text": e.to_string()}), String::new())),
                )
            } else {
                emit(
                    op,
                    true,
                    Err(Failure {
                        exit: 2,
                        detail: None,
                        code: "INVALID_ARGUMENTS",
                        path: None,
                        message: e.to_string(),
                    }),
                )
            }
        }
    }
}
