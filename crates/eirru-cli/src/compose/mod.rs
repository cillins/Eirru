//! A composition is an edit list over validated Eirru documents. Camera and
//! animation sampling stay in eirru-core. The master clock is in output frames.
mod blend;
mod plan;
mod render;

use crate::{Failure, VERSION, elapsed_ms, export, reference};
use eirru_core::Appearance;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

const SCHEMA: &str = "eirru.compose/1";

#[derive(clap::Args)]
#[command(
    after_help = "Shots use hard cuts unless the incoming shot explicitly requests dissolve or fade_black in its transition field.\nPreview the first frame after a cut: eirru compose examples/agent/arrival.compose.json --frame 72 --out after-cut.png"
)]
pub struct Options {
    /// JSON composition file, or - for stdin. Relative sources resolve beside the file.
    #[arg(value_name = "PLAN.json")]
    input: PathBuf,
    /// New or empty film directory, or a new PNG file when using --frame
    #[arg(short, long, required_unless_present = "dry_run")]
    out: Option<PathBuf>,
    /// Preview one zero-based master frame, including transitions, without encoding video
    #[arg(long, value_name="N", conflicts_with_all = ["dry_run","frames_only","keep_frames","split_shots"])]
    frame: Option<u32>,
    /// Check sources, edit boundaries and subject framing without a GPU or file writes
    #[arg(long, visible_alias="check", conflicts_with_all = ["out","keep_frames","split_shots"])]
    dry_run: bool,
    /// Override the film's appearance (default director)
    #[arg(long, visible_alias = "detail")]
    appearance: Option<Appearance>,
    /// Force hard cuts even for a plan with explicit transitions, keeping full shot lengths
    #[arg(long)]
    cuts_only: bool,
    /// Save lossless frames alongside the film
    #[arg(long, conflicts_with = "frames_only")]
    keep_frames: bool,
    /// Render a PNG sequence without FFmpeg or ffprobe
    #[arg(long)]
    frames_only: bool,
    /// Also output independent, unblended shots and their prompts
    #[arg(long)]
    split_shots: bool,
}

pub fn capabilities() -> Value {
    json!({
        "native": true, "schema": SCHEMA, "command":"compose", "check":"--dry-run",
        "example":"examples/agent/arrival.compose.json", "guide":"docs/compose.zh-CN.md",
        "scenes":["director.scene/*","director.animation/*",eirru_direct::modeling::BATCH_SCHEMA,eirru_direct::INTENT_SCHEMA],
        "sources":["inline","file"], "shot_numbering":1, "default_fps":24,
        "default_transition":"cut", "transitions":["cut","dissolve","fade_black"],
        "transition_position":"incoming", "manual_transitions":["dissolve","fade_black"],
        "transition_example":"examples/agent/arrival-transitions.compose.json",
        "duration":"sum(shots) - sum(overlaps)",
        "shot_fields":["scene","id","shot","in_s","duration_s","speed","transition","intent"],
        "example_shot":{"scene":"station","shot":2,"in_s":0.5,"duration_s":2},
        "default_appearance": Appearance::PRIMARY, "default_still_duration_s":2,
        "frame_ranges":"[start_frame, end_frame)",
        "framing":{"field":"framing_warnings","clock":"master","advisory":true},
        "outputs":["reference.mp4","composition.json","manifest.json","prompt.txt"],
        "preview":{"flag":"--frame","frame_numbering":0,"clock":"master","format":"png",
            "suggestions":"shots[].transition.preview_frames","example_frame":72,
            "example_png":"examples/agent/arrival-cut-72.png","requires_encoder":false},
        "options":["--dry-run","--cuts-only","--frame","--frames-only","--keep-frames","--split-shots","--appearance"],
        "limits":{"scenes":plan::MAX_SCENES,"shots":plan::MAX_SHOTS,"frames":plan::MAX_FRAMES,"pixels":plan::MAX_PIXELS,"input_bytes":eirru_core::MAX_INPUT_BYTES,"fps":[1,120]}
    })
}

pub fn run(options: &Options, start: Instant) -> Result<(Value, String), Failure> {
    let film = plan::Film::load(options)?;
    if let (Some(frame), Some(path)) = (options.frame, options.out.as_deref()) {
        return render::preview(&film, frame, path, start);
    }
    let mut manifest = film.manifest();
    manifest["version"] = json!(VERSION);
    let summary = format!(
        "{} shots · {} frames at {} fps · {:.3} s",
        film.shots.len(),
        film.frames(),
        film.format.fps,
        film.seconds(film.frames())
    );
    let Some(out) = options.out.as_deref() else {
        manifest["dry_run"] = json!(true);
        let mut text = summary;
        for shot in manifest["shots"].as_array().unwrap() {
            text.push_str(&format!(
                "\n  {}  [{}..{})  {} · {} ({} frames)",
                shot["index"],
                shot["start_frame"],
                shot["end_frame"],
                shot["scene"],
                shot["transition"]["type"],
                shot["transition"]["frames"]
            ));
            let suggested = &shot["transition"]["preview_frames"];
            if suggested
                .as_array()
                .is_some_and(|frames| !frames.is_empty())
            {
                text.push_str(&format!(" · preview frames {suggested}"));
            }
        }
        let warnings = render::review(&film)?;
        crate::sampling::framing_summary(&mut text, &warnings);
        manifest["framing_warnings"] = json!(warnings);
        return Ok((manifest, text));
    };

    // Stage alongside the target. Even a failed final probe must not expose
    // partial shots, stale files or an apparently finished film.
    reference::protect_history(out)?;
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if out.is_symlink() || (out.exists() && !out.is_dir()) {
        return Err(Failure::input(
            "OUTPUT_CONFLICT",
            "--out",
            "expected a new or empty directory",
        ));
    }
    if out.exists() {
        export::prepare(out)?;
    }
    let err = |e| Failure::file("WRITE_ERROR", out, e);
    fs::create_dir_all(parent).map_err(err)?;
    let stage = tempfile::Builder::new()
        .prefix(".compose-")
        .tempdir_in(parent)
        .map_err(err)?;
    let warnings = render::write(&film, options, stage.path(), &mut manifest)?;
    manifest["framing_warnings"] = json!(warnings);
    export::report(&stage.path().join("manifest.json"), &manifest)?;
    fs::rename(stage.path(), out).map_err(err)?;
    manifest["directory"] = json!(out);
    manifest["total_ms"] = json!(elapsed_ms(start));
    let target = if options.frames_only {
        "frames"
    } else {
        "reference.mp4"
    };
    let mut text = format!("{summary} → {}", out.join(target).display());
    crate::sampling::framing_summary(&mut text, &warnings);
    Ok((manifest, text))
}
