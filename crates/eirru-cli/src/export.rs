mod split;
use crate::{Failure, VERSION, elapsed_ms, prompt::Prompt, sampling, video::Encoder};
use eirru_core::{Action, Animation, Appearance};
use eirru_render::{Frame, Renderer};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};
use tempfile::NamedTempFile;

#[derive(clap::Args, Default)]
pub struct Options {
    /// Appearance: pose, minimal, structure, clay, director (default for v0.3) or action
    #[arg(long, visible_alias = "detail")]
    pub appearance: Option<Appearance>,
    /// Keep the lossless PNG sequence alongside the verified MP4
    #[arg(long, conflicts_with = "frames_only")]
    keep_frames: bool,
    /// Write PNG frames without requiring FFmpeg or ffprobe
    #[arg(long)]
    frames_only: bool,
    /// Also export each camera shot with its own prompts, boundary PNGs and verified video
    #[arg(long)]
    pub split_shots: bool,
    /// Creative direction applied to the film and each independent shot
    #[arg(long)]
    note: Option<String>,
}

impl Options {
    pub fn video(appearance: Appearance) -> Self {
        Self {
            appearance: Some(appearance),
            ..Default::default()
        }
    }
}
pub(crate) fn prepare(dir: &Path) -> Result<(), Failure> {
    let err = |e| Failure::file("WRITE_ERROR", dir, e);
    fs::create_dir_all(dir).map_err(err)?;
    if fs::read_dir(dir)
        .map_err(err)?
        .next()
        .transpose()
        .map_err(err)?
        .is_some()
    {
        return Err(Failure {
            exit: 2,
            detail: None,
            code: "OUTPUT_CONFLICT",
            path: Some(dir.display().to_string()),
            message: "choose a new or empty directory for this shot".into(),
        });
    }
    Ok(())
}

pub(crate) fn write_file(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<&mut std::fs::File>) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let err = |e| Failure::file("WRITE_ERROR", path, e);
    let mut file = NamedTempFile::new_in(path.parent().unwrap()).map_err(err)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        write(&mut writer)?;
        writer.flush().map_err(err)?;
    }
    file.persist_noclobber(path).map_err(|e| err(e.error))?;
    Ok(())
}

pub(crate) fn png(path: &Path, image: &Frame) -> Result<(), Failure> {
    write_file(path, |w| {
        image
            .write_png(w)
            .map_err(|e| Failure::file("PNG_ERROR", path, e))
    })
}

pub(crate) fn report(path: &Path, value: &Value) -> Result<(), Failure> {
    write_file(path, |w| {
        serde_json::to_writer_pretty(&mut *w, value)
            .map_err(|e| Failure::file("WRITE_ERROR", path, e))?;
        writeln!(w).map_err(|e| Failure::file("WRITE_ERROR", path, e))
    })
}

/// This is a second valid input document. It can be re-rendered even if a
/// later solver changes the default ramps or contact scheduling policy.
fn resolved(a: &Animation) -> Value {
    let mut data = json!(a);
    for (index, clip) in a.clips().iter().enumerate() {
        let entry = &mut data["timeline"]["clips"][index];
        entry["start_s"] = json!(clip.start_s);
        if matches!(clip.action, Action::Walk | Action::Shuffle | Action::Move) {
            entry["ramp_s"] = json!(clip.ramp_s);
        }
        entry.as_object_mut().unwrap().remove("after_clear");
    }
    data
}

pub(crate) fn check_video_dimensions(a: &Animation) -> Result<(), Failure> {
    let size = a.base().output();
    if !size.width.is_multiple_of(2) || !size.height.is_multiple_of(2) {
        return Err(Failure {
            exit: 2,
            detail: None,
            code: "VIDEO_DIMENSIONS",
            path: Some("output".into()),
            message: "H.264 yuv420p needs even width and height. Use --frames-only for odd sizes"
                .into(),
        });
    }
    Ok(())
}

pub fn run(
    a: &Animation,
    source: &[u8],
    dir: &Path,
    opts: &Options,
    start: Instant,
) -> Result<(Value, String), Failure> {
    let appearance = opts
        .appearance
        .unwrap_or_else(|| a.base().render_appearance());
    let prompt = Prompt::movie(a, appearance, None).with_note(opts.note.as_deref())?;
    let (result, text, _) = shot(a, source, dir, opts, start, None, &prompt)?;
    Ok((result, text))
}

pub(crate) fn shot(
    a: &Animation,
    source: &[u8],
    dir: &Path,
    opts: &Options,
    start: Instant,
    shared: Option<&Renderer>,
    prompt: &Prompt,
) -> Result<(Value, String, Frame), Failure> {
    let appearance = prompt.appearance;
    let scene = a.base();
    let size = scene.output();
    let save_frames = opts.keep_frames || opts.frames_only;
    let video = !opts.frames_only;
    if video {
        check_video_dimensions(a)?;
    }
    prepare(dir)?;
    let review = a.review_with(appearance)?;
    let source_path = dir.join("scene.json");
    write_file(&source_path, |w| {
        w.write_all(source)
            .map_err(|e| Failure::file("WRITE_ERROR", &source_path, e))
    })?;
    report(&dir.join("resolved.json"), &resolved(a))?;
    // Preserve a usable preview even if the encoder cannot be started.
    let owned;
    let renderer = match shared {
        Some(r) => r,
        None => {
            owned = Renderer::new()?;
            &owned
        }
    };
    let preview = renderer.render_with(&a.sample_frame(a.preview_frame())?.scene, appearance)?;
    png(&dir.join("preview.png"), &preview)?;
    let mut encoder = video.then(|| Encoder::start(dir, a.into())).transpose()?;
    let mut split = opts
        .split_shots
        .then(|| split::Split::new(dir, a, prompt, video));
    let frames = dir.join("frames");
    if save_frames {
        fs::create_dir(&frames).map_err(|e| Failure::file("WRITE_ERROR", &frames, e))?;
    }
    let trajectory = dir.join("trajectory.jsonl");
    let poses = dir.join("poses.jsonl");
    write_file(&trajectory, |writer| {
        write_file(&poses, |joints| {
            for i in 0..a.frame_count() {
                let s = a.sample_frame(i)?;
                let rendered;
                let image = if i == a.preview_frame() {
                    &preview
                } else {
                    rendered = renderer.render_with(&s.scene, appearance)?;
                    &rendered
                };
                if i == 0 {
                    png(&dir.join("first.png"), image)?;
                }
                if i + 1 == a.frame_count() {
                    png(&dir.join("last.png"), image)?;
                }
                if save_frames {
                    png(&frames.join(format!("frame_{i:06}.png")), image)?;
                }
                if let Some(encoder) = &mut encoder {
                    encoder.write(&image.rgba)?;
                }
                if let Some(split) = &mut split {
                    split.push(i, image)?;
                }
                writeln!(writer, "{}", sampling::row(&s))
                    .map_err(|e| Failure::file("WRITE_ERROR", &trajectory, e))?;
                writeln!(joints, "{}", sampling::poses(&s))
                    .map_err(|e| Failure::file("WRITE_ERROR", &poses, e))?;
            }
            Ok(())
        })
    })?;
    let encoding = encoder.map(|e| e.finish(a.frame_count())).transpose()?;
    let adjusted: Vec<_> = a
        .clips()
        .iter()
        .filter(|c| c.start_s != c.requested_start_s)
        .map(|c| c.id.as_str())
        .collect();
    let all_in_frame = review.all_landmarks_in_frame;
    let mut validation = json!({
        "timeline":sampling::schedule(a),"delayed_clips":adjusted,
        "grounding":review.grounding,
        "framing":review.framing,"camera_subject":review.camera_subject,"warnings":review.warnings,"all_landmarks_in_frame":all_in_frame,
        "landmarks":"Head and feet projections; occlusion warnings use rays to the tracked subject and box or car bounds.",
        "video_verified":encoding.as_ref().map(|_|true),
        "decoded_stream":encoding.as_ref().map(|v|&v["probe"]),
    });
    // Keep clean validation files byte-compatible with archived references.
    // The manifest and CLI receipt always carry the complete list.
    if !review.framing_warnings.is_empty() {
        validation["framing_warnings"] = json!(review.framing_warnings);
    }
    report(&dir.join("validation.json"), &validation)?;
    prompt.write(dir)?;
    let mut paths = json!({
        "scene":"scene.json","resolved":"resolved.json","preview":"preview.png","first":"first.png",
        "last":"last.png","trajectory":"trajectory.jsonl","poses":"poses.jsonl","validation":"validation.json",
        "video":video.then_some("reference.mp4"),"frames":save_frames.then_some("frames/frame_%06d.png")
    });
    Prompt::add_paths(&mut paths, "");
    let mut manifest = json!({
        "version":VERSION,"schema":scene.schema(),"scene_id":scene.id(),"revision":scene.revision(),
        "walk_model":eirru_core::WALK_MODEL,
        "seed":scene.seed(),"source_crc32":format!("{:08x}",crc32fast::hash(source)),
        "assets":{"procedural":true,"external":[],"object_count":scene.objects().len()},
        "output":size, "appearance":appearance,"fps":a.fps(),"duration_s":a.duration_s(),"frame_count":a.frame_count(),
        "preview_frame":a.preview_frame(),"last_frame":a.frame_count()-1,
        "framing_warnings":review.framing_warnings,
        "last_time_s":f64::from(a.frame_count()-1)/f64::from(a.fps()),
        "gpu":renderer.info(),"msaa_samples":preview.samples,"encoding":encoding,"paths":paths,
    });
    if !scene.instances().is_empty() {
        manifest["assets"]["instances"] = crate::instance_summary(scene);
    }
    if let Some(split) = split {
        manifest["shots"] = Value::Array(split.entries);
    }
    // The manifest is the success marker, published only after every check.
    report(&dir.join("manifest.json"), &manifest)?;
    let mut result = manifest;
    result["prompt"] = json!(prompt.text);
    result["prompt_short"] = json!(prompt.short_text);
    result["directory"] = json!(dir.display().to_string());
    result["total_ms"] = json!(elapsed_ms(start));
    result["all_landmarks_in_frame"] = json!(all_in_frame);
    result["delayed_clips"] = json!(adjusted);
    result["warnings"] = json!(review.warnings);
    let mut message = format!(
        "{} frames at {} fps · {} s · {appearance} → {} ({:.2} s)",
        a.frame_count(),
        a.fps(),
        a.duration_s(),
        dir.display(),
        start.elapsed().as_secs_f64()
    );
    for c in a
        .clips()
        .iter()
        .filter(|c| c.start_s != c.requested_start_s)
    {
        message.push_str(&format!(
            "\n  {} delayed from {:.3} s to {:.3} s · peak speed {:.3} m/s",
            c.id, c.requested_start_s, c.start_s, c.peak_speed_m_s
        ));
    }
    sampling::framing_summary(&mut message, &review.framing_warnings);
    if !review.warnings.is_empty() {
        message.push_str(&format!(
            "\n  {} geometric warnings · see validation.json",
            review.warnings.len()
        ));
    }
    message.push_str(&format!(
        "\n  提示词 → {}",
        dir.join("prompt.txt").display()
    ));
    Ok((result, message, preview))
}
