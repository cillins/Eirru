//! Read only the published files of one revision. Preview frames are returned
//! in memory, and additional video exports live outside the revision history.
use super::{load, load_intent, path, preview, read, revisions, storage};
use crate::{Failure, export, prompt::Prompt, sampling::Selection};
use eirru_core::{Appearance, Document, WALK_MODEL};
use eirru_render::Renderer;
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};

fn select(root: &Path, revision: Option<u64>) -> Result<u64, Failure> {
    let versions = revisions(root)?;
    let n = revision
        .or_else(|| versions.last().copied())
        .unwrap_or_default();
    if !versions.contains(&n) {
        return Err(Failure::input(
            "UNKNOWN_REVISION",
            "revision",
            format!("找不到第 {n} 版"),
        ));
    }
    Ok(n)
}

pub(crate) fn snapshot(
    root: &Path,
    revision: Option<u64>,
) -> Result<crate::prompt::Source, Failure> {
    // Resolve latest once. An edit publishing while we read cannot mix two revisions.
    let n = select(root, revision)?;
    let dir = path(root, n);
    let bytes = read(&dir.join("scene.json"))?;
    let mut source = crate::prompt::Source::parse(bytes)?;
    if dir
        .join("receipt.json")
        .try_exists()
        .map_err(|e| Failure::file("READ_ERROR", &dir, e))?
    {
        let receipt = load(&dir.join("receipt.json"))?;
        source.note = receipt["prompt_note"].as_str().map(str::to_owned);
        if receipt.get("appearance").is_some() {
            source.appearance = super::saved_appearance(&receipt)?;
        }
    }
    if dir
        .join("intent.json")
        .try_exists()
        .map_err(|e| Failure::file("READ_ERROR", &dir, e))?
    {
        source.intent = Some(load_intent(root, n)?);
    }
    if source.scene().revision() != n
        || source
            .intent
            .as_ref()
            .is_some_and(|p| p.id != source.scene().id())
    {
        return Err(Failure::input(
            "INVALID_PROJECT",
            "revision",
            "场景与项目版本不一致",
        ));
    }
    Ok(source)
}

pub fn inspect(
    root: &Path,
    revision: Option<u64>,
    frame: Option<u32>,
    time: Option<f64>,
    picture: bool,
    plan_view: bool,
    override_level: Option<Appearance>,
) -> Result<(Value, Option<Vec<u8>>), Failure> {
    let n = select(root, revision)?;
    let dir = path(root, n);
    let doc = Document::parse(&read(&dir.join("scene.json"))?)?;
    let default_frame = match &doc {
        Document::Animated(a) if time.is_none() && frame.is_none() => Some(a.preview_frame()),
        _ => None,
    };
    let (scene, mut report) = Selection::at(frame.or(default_frame), time)?.resolve(doc)?;
    let appearance = override_level.unwrap_or(super::at_revision(root, n)?);
    report["appearance"] = json!(appearance);
    let intent = load_intent(root, n)?;
    if !picture {
        let mut current = intent;
        let check = eirru_direct::solve(&mut current)?;
        report["validation"] = check.validation;
        report["layout"] = check.layout;
        return Ok((report, None));
    }
    let view = if plan_view {
        preview::overhead(&intent, &scene, appearance)?
    } else {
        scene
    };
    let image = Renderer::new()?.render_with(&view, appearance)?;
    let mut data = Vec::new();
    image
        .write_png(&mut data)
        .map_err(|e| Failure::file("PNG_ERROR", &dir, e))?;
    report["view"] = json!(if plan_view { "plan" } else { "camera" });
    report["output"] = json!(view.output());
    report["projections"] = json!(view.projections());
    report["camera"] = json!(view.camera());
    Ok((report, Some(data)))
}

pub fn video_export(
    root: &Path,
    revision: Option<u64>,
    override_level: Option<Appearance>,
) -> Result<Value, Failure> {
    let _writer = storage::writer(root, false)?;
    let n = select(root, revision)?;
    let dir = path(root, n);
    let source = snapshot(root, Some(n))?;
    let bytes = source.bytes;
    let Document::Animated(a) = source.doc else {
        return Err(crate::sampling::animation_required());
    };
    let stored = super::at_revision(root, n)?;
    let appearance = override_level.unwrap_or(stored);
    let guide =
        Prompt::movie(&a, appearance, source.intent.as_ref()).with_note(source.note.as_deref())?;
    let existing = dir.join("video");
    let mut dest = if appearance == stored
        && existing
            .try_exists()
            .map_err(|e| Failure::file("READ_ERROR", &existing, e))?
    {
        existing
    } else if appearance == Appearance::Clay {
        root.join(format!("export-{n:06}"))
    } else {
        root.join(format!("export-{n:06}-{appearance}"))
    };
    // Never replace a published video. A valid older export supplies the
    // source identity, but must not mask a new walk on the same revision.
    let checksum = format!("{:08x}", crc32fast::hash(&bytes));
    storage::regular(&dest)?;
    if dest.exists() {
        let cached = checked_manifest(&dest, n, appearance, &checksum)?;
        if cached["walk_model"] == WALK_MODEL {
            return current_video(&dest, cached, &guide);
        }
        dest = root.join(format!("export-{n:06}-{appearance}-{WALK_MODEL}"));
        storage::regular(&dest)?;
    }
    if !dest.exists() {
        let stage = tempfile::Builder::new()
            .prefix(".export-")
            .tempdir_in(root)
            .map_err(|e| Failure::file("WRITE_ERROR", root, e))?;
        export::shot(
            &a,
            &bytes,
            stage.path(),
            &export::Options::video(appearance),
            Instant::now(),
            None,
            &guide,
        )?;
        fs::rename(stage.path(), &dest).map_err(|e| Failure::file("WRITE_ERROR", &dest, e))?;
    }
    let manifest = checked_manifest(&dest, n, appearance, &checksum)?;
    current_video(&dest, manifest, &guide)
}

fn checked_manifest(
    dest: &Path,
    n: u64,
    appearance: Appearance,
    checksum: &str,
) -> Result<Value, Failure> {
    let manifest = load(&dest.join("manifest.json"))?;
    let video = dest.join("reference.mp4");
    storage::regular(&video)?;
    if !video.is_file()
        || manifest["source_crc32"] != checksum
        || manifest["revision"] != n
        || super::saved_appearance(&manifest)? != appearance
    {
        return Err(Failure::input(
            "INVALID_EXPORT",
            "video",
            "导出记录与请求的版本不一致，请检查项目文件",
        ));
    }
    Ok(manifest)
}

fn current_video(dest: &Path, mut manifest: Value, guide: &Prompt) -> Result<Value, Failure> {
    let poses = dest.join("poses.jsonl");
    storage::regular(&poses)?;
    if manifest["walk_model"] != WALK_MODEL
        || manifest["paths"]["poses"] != "poses.jsonl"
        || !poses.is_file()
    {
        return Err(Failure::input(
            "INVALID_EXPORT",
            "video",
            "步态或关节数据与导出记录不一致，请检查项目文件",
        ));
    }
    // Old cached movies remain immutable. A fresh prompt is still returned
    // in the receipt, without advertising any file that was never written.
    manifest["prompt"] = json!(guide.text);
    manifest["prompt_short"] = json!(guide.short_text);
    manifest["appearance"] = json!(guide.appearance);
    manifest["directory"] = json!(dest);
    Ok(manifest)
}
