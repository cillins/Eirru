//! Read-only reference export. A project input always resolves to one immutable
//! scene snapshot. A comparison never re-solves its layout or edits its history.
mod contact;
use crate::{Failure, VERSION, elapsed_ms, export, prompt, sampling::Selection};
use eirru_core::{Animation, Appearance, Document, Scene};
use eirru_render::{Frame, Renderer};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(clap::Args)]
pub struct Options {
    /// Scene JSON or a revisioned Eirru project
    source: PathBuf,
    /// New or empty output directory
    #[arg(long, required_unless_present = "reuse")]
    out: Option<PathBuf>,
    /// Reuse or create a verified project video for this revision and appearance
    #[arg(long,requires="video", conflicts_with_all=["out","all","note","split_shots"])]
    reuse: bool,
    /// Project revision to read (default latest)
    #[arg(long)]
    revision: Option<u64>,
    /// Appearance: director by default, or the saved project selection
    #[arg(long, visible_alias = "detail", conflicts_with = "all")]
    appearance: Option<Appearance>,
    /// Append creative direction to the generated text without changing the scene
    #[arg(long)]
    note: Option<String>,
    /// Render all six modes with a comparison PNG and an offline switcher
    #[arg(long)]
    all: bool,
    /// Embed the images and optional MP4s in compare.html for sharing one file
    #[arg(long, requires = "all")]
    portable: bool,
    /// Export the entire verified MP4 and its trajectory instead of one still
    #[arg(long, conflicts_with_all=["frame","time"])]
    video: bool,
    /// Also export every camera shot as a separate video and prompt
    #[arg(long, requires = "video")]
    split_shots: bool,
    /// Still frame, zero based (default is the animation's preview frame)
    #[arg(long, conflicts_with = "time")]
    frame: Option<u32>,
    /// Still time in seconds
    #[arg(long, allow_negative_numbers = true)]
    time: Option<f64>,
}

/// Keep the review sheet bounded even when the individual frames are 8K.
/// Equal tiles follow shortcut order, with the two coloured modes adjacent.
struct Sheet {
    frame: Frame,
    step: u32,
    tile: (u32, u32),
    columns: u32,
}

impl Sheet {
    fn new(image: &Frame) -> Self {
        let step = image.width.div_ceil(1280).max(image.height.div_ceil(1080));
        let columns = if image.width >= image.height { 2 } else { 3 };
        let tile = (image.width.div_ceil(step), image.height.div_ceil(step));
        let width = columns * tile.0;
        let height = (Appearance::ALL.len() as u32).div_ceil(columns) * tile.1;
        Self {
            step,
            tile,
            columns,
            frame: Frame {
                width,
                height,
                samples: 1,
                row_pitch_bytes: width * 4,
                rgba: vec![255; (width * height * 4) as usize],
            },
        }
    }

    fn put(&mut self, mode: Appearance, image: &Frame) {
        let (tile_w, tile_h) = self.tile;
        let i = Appearance::ALL.iter().position(|&a| a == mode).unwrap() as u32;
        let (x0, y0) = (i % self.columns * tile_w, i / self.columns * tile_h);
        for y in 0..tile_h {
            for x in 0..tile_w {
                let mut sum = [0u32; 3];
                let mut count = 0;
                for iy in y * self.step..((y + 1) * self.step).min(image.height) {
                    for ix in x * self.step..((x + 1) * self.step).min(image.width) {
                        let offset = ((iy * image.width + ix) * 4) as usize;
                        for (c, channel) in sum.iter_mut().enumerate() {
                            *channel += u32::from(image.rgba[offset + c]);
                        }
                        count += 1;
                    }
                }
                let rgb = sum.map(|channel| ((channel + count / 2) / count) as u8);
                let offset = (((y0 + y) * self.frame.width + x0 + x) * 4) as usize;
                self.frame.rgba[offset..offset + 3].copy_from_slice(&rgb);
            }
        }
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    use std::io::Write;
    fs::File::create_new(path)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| Failure::file("WRITE_ERROR", path, e))
}

/// Embed only the generated, fixed-name assets. Stream the base64 payload one
/// file at a time and keep user-controlled metadata out of executable script.
fn write_viewer(out: &Path, opts: &Options, template: &str, record: &Value) -> Result<(), Failure> {
    use base64::{Engine, engine::general_purpose::STANDARD, write::EncoderWriter};
    use std::io::{self, Write};
    let path = out.join("compare.html");
    let (before, after) = template
        .split_once("{{ARCHIVE}}")
        .expect("viewer template archive slot");
    export::write_file(&path, |writer| {
        let err = |e| Failure::file("WRITE_ERROR", &path, e);
        writer.write_all(before.as_bytes()).map_err(err)?;
        if opts.portable {
            let mut bytes = serde_json::to_vec_pretty(record).unwrap();
            bytes.push(b'\n');
            write!(
                writer,
                "{{\"reference.json\":\"{}\"",
                STANDARD.encode(bytes)
            )
            .map_err(err)?;
            let mut files = vec!["comparison.png".to_string()];
            for level in Appearance::ALL {
                files.push(format!("{level}/preview.png"));
                if opts.video {
                    files.push(format!("{level}/reference.mp4"));
                }
            }
            for name in files {
                write!(writer, ",\"{name}\":\"").map_err(err)?;
                let source = out.join(&name);
                let mut file =
                    fs::File::open(&source).map_err(|e| Failure::file("READ_ERROR", &source, e))?;
                let mut encoded = EncoderWriter::new(&mut *writer, &STANDARD);
                io::copy(&mut file, &mut encoded).map_err(err)?;
                encoded
                    .finish()
                    .map_err(err)?
                    .write_all(b"\"")
                    .map_err(err)?;
            }
            writer.write_all(b"}").map_err(err)?;
        } else {
            writer.write_all(b"null").map_err(err)?;
        }
        writer.write_all(after.as_bytes()).map_err(err)
    })
}

enum Reference {
    Still { scene: Box<Scene>, receipt: Value },
    Movie(Box<Animation>),
}

impl Reference {
    fn select(doc: Document, opts: &Options) -> Result<Self, Failure> {
        let default_frame = match &doc {
            Document::Animated(a) if opts.time.is_none() => Some(a.preview_frame()),
            _ => None,
        };
        match doc {
            Document::Animated(a) if opts.video => {
                export::check_video_dimensions(&a)?;
                Ok(Self::Movie(a))
            }
            Document::Still(_) if opts.video => Err(crate::sampling::animation_required()),
            d => {
                let (scene, receipt) =
                    Selection::at(opts.frame.or(default_frame), opts.time)?.resolve(d)?;
                Ok(Self::Still {
                    scene: Box::new(scene),
                    receipt,
                })
            }
        }
    }

    fn render(
        &self,
        dir: &Path,
        bytes: &[u8],
        guide: &prompt::Prompt,
        renderer: &Renderer,
        split_shots: bool,
    ) -> Result<Frame, Failure> {
        let appearance = guide.appearance;
        match self {
            Self::Movie(a) => {
                let mut options = export::Options::video(appearance);
                options.split_shots = split_shots;
                let (_, _, preview) = export::shot(
                    a,
                    bytes,
                    dir,
                    &options,
                    Instant::now(),
                    Some(renderer),
                    guide,
                )?;
                Ok(preview)
            }
            Self::Still { scene, receipt } => {
                let image = renderer.render_with(scene, appearance)?;
                write(&dir.join("scene.json"), bytes)?;
                export::png(&dir.join("preview.png"), &image)?;
                let mut manifest = receipt.clone();
                manifest["version"] = json!(VERSION);
                manifest["appearance"] = json!(appearance);
                manifest["source_crc32"] = json!(format!("{:08x}", crc32fast::hash(bytes)));
                manifest["camera"] = json!(scene.camera());
                manifest["gpu"] = json!(renderer.info());
                manifest["msaa_samples"] = json!(image.samples);
                manifest["paths"] = json!({"preview":"preview.png","scene":"scene.json"});
                guide.write(dir)?;
                prompt::Prompt::add_paths(&mut manifest["paths"], "");
                export::report(&dir.join("manifest.json"), &manifest)?;
                Ok(image)
            }
        }
    }
}

// Creating rev-NNNNNN would publish an invalid project revision. Export folders
// may live in a project, but must stay outside its immutable revision trees.
pub(crate) fn protect_history(out: &Path) -> Result<(), Failure> {
    // Also check the existing part of the path after resolving directory
    // aliases. A new PNG may still have a parent inside a published revision.
    let resolved = out.ancestors().find_map(|p| {
        if p.as_os_str().is_empty() {
            std::env::current_dir().ok()
        } else {
            p.canonicalize().ok()
        }
    });
    for ancestor in out
        .ancestors()
        .chain(resolved.iter().flat_map(|p| p.ancestors()))
    {
        let Some(name) = ancestor.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let reserved = name == ".eirru"
            || name
                .strip_prefix("rev-")
                .is_some_and(|n| n.parse::<u64>().is_ok());
        if reserved
            && ancestor
                .parent()
                .is_some_and(|p| p.join(".eirru").is_file())
        {
            return Err(Failure::input(
                "OUTPUT_CONFLICT",
                "--out",
                "输出路径不能覆盖项目锁或写入已发布的版本目录",
            ));
        }
    }
    Ok(())
}

pub fn run(opts: &Options, start: Instant) -> Result<(Value, String), Failure> {
    let Some(out) = &opts.out else {
        if !opts.source.is_dir() {
            return Err(Failure::input(
                "INVALID_ARGUMENTS",
                "source",
                "--reuse 需要项目目录",
            ));
        }
        let manifest = crate::project::cached_video(&opts.source, opts.revision, opts.appearance)?;
        let text = Path::new(manifest["directory"].as_str().unwrap())
            .join("reference.mp4")
            .display()
            .to_string();
        return Ok((manifest, text));
    };
    let source = prompt::Source::read(&opts.source, opts.revision)?;
    let level = if opts.all {
        Appearance::PRIMARY
    } else {
        opts.appearance.unwrap_or(source.appearance)
    };
    let prompt::Source {
        doc, bytes, intent, ..
    } = source;
    let cue = prompt::still_cue(&doc, opts.frame, opts.time);
    let duel = match &doc {
        Document::Animated(a) => a.duel().cloned(),
        Document::Still(_) => None,
    };
    let target = Reference::select(doc, opts)?;
    let (scene, preview_frame, time_s, fps, count) = match &target {
        Reference::Still { scene, receipt } => (
            scene.as_ref(),
            receipt["sample"]["frame"].as_u64(),
            receipt["sample"]["time_s"].as_f64(),
            0,
            0,
        ),
        Reference::Movie(a) => (
            a.base(),
            Some(u64::from(a.preview_frame())),
            Some(f64::from(a.preview_frame()) / f64::from(a.fps())),
            a.fps(),
            a.frame_count(),
        ),
    };
    let levels = if opts.all {
        &Appearance::ALL[..]
    } else {
        std::slice::from_ref(&level)
    };
    let guides = levels
        .iter()
        .map(|&mode| {
            let p = match &target {
                Reference::Movie(a) => prompt::Prompt::movie(a, mode, intent.as_ref()),
                Reference::Still { .. } => prompt::Prompt::still(
                    scene,
                    mode,
                    intent.as_ref(),
                    time_s,
                    duel.as_ref(),
                    cue.as_deref(),
                ),
            };
            p.with_note(opts.note.as_deref().or(source.note.as_deref()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let primary = guides
        .iter()
        .find(|p| p.appearance == level)
        .expect("primary appearance");
    protect_history(out)?;
    export::prepare(out)?;
    let renderer = Renderer::new()?;
    let mut sheet: Option<Sheet> = None;
    let mut outputs = vec![];
    let checksum = format!("{:08x}", crc32fast::hash(&bytes));
    for guide in &guides {
        let appearance = guide.appearance;
        let prefix = if opts.all {
            format!("{appearance}/")
        } else {
            String::new()
        };
        let dir = out.join(&prefix);
        if opts.all && !opts.video {
            export::prepare(&dir)?;
        }
        let frame = target.render(&dir, &bytes, guide, &renderer, opts.split_shots)?;
        if opts.all {
            sheet
                .get_or_insert_with(|| Sheet::new(&frame))
                .put(appearance, &frame);
        }
        let mut output = json!({"appearance":appearance,"label":appearance.label(),
            "preview":format!("{prefix}preview.png"),"manifest":format!("{prefix}manifest.json"),
            "poses":opts.video.then(||format!("{prefix}poses.jsonl")),
            "video":opts.video.then(||format!("{prefix}reference.mp4"))});
        prompt::Prompt::add_paths(&mut output, &prefix);
        outputs.push(output);
    }
    let viewer = opts.all.then_some("compare.html");
    let guidance = if opts.all {
        "六档共享构图、机位、运镜、走位和时序。导演白模只标示走位，动作白模区分人物并保留关节、接触和闪避。白模配色仅用于区分角色。"
    } else if level == Appearance::Action {
        "请参考人物的相对位置、动作先后、重心转移、接触与闪避和脚底支撑。颜色仅区分人物，忽略球头、球拳、关节形状和配色。请按创作要求生成人物外观和服装。"
    } else if level == Appearance::Director {
        "请参考构图、机位、运镜、人物和车辆的路线、停留时机与前后遮挡。球头和柱身只标示人物位置，颜色只区分角色。请生成自然的人体、步态和服装，忽略白模的形状、滑移感和配色。"
    } else {
        "请参考构图、机位、运镜、动作节奏、脚底接触和前后遮挡。人物身份、服装、材质、配色与光照请按创作要求重新设计。"
    };
    let mut result = json!({
        "version":VERSION,"schema":"eirru.reference/0.4","scene_id":scene.id(),"revision":scene.revision(),
        "walk_model":(count > 0 || time_s.is_some()).then_some(eirru_core::WALK_MODEL),
        "source_crc32":checksum,"appearance":(!opts.all).then_some(level),
        "width":scene.output().width,"height":scene.output().height,
        "preview_frame":preview_frame,"time_s":time_s,"video":opts.video,
        "fps":opts.video.then_some(fps),"frame_count":opts.video.then_some(count),
        "duration_s":opts.video.then(||f64::from(count)/f64::from(fps)),
        "outputs":outputs,"comparison":opts.all.then_some("comparison.png"),"viewer":viewer,
        "portable":opts.portable,
        "guidance":guidance,"prompt":primary.text,"prompt_short":primary.short_text,
        "primary_appearance":level, "paths":prompt::Prompt::paths("")
    });
    let cast = duel.as_ref().map(|d| {
        let colors = eirru_render::cast_colors(scene);
        d.actors.each_ref().map(|id| colors[id.as_str()])
    });
    if let Some(d) = &duel {
        result["duel"] = json!(d);
        result["cast_linear_rgb"] = json!(cast);
    }
    if let Some(sheet) = sheet {
        primary.write(out)?;
        export::png(&out.join("comparison.png"), &sheet.frame)?;
        let (contacts, other) = match &target {
            Reference::Movie(a) => contact::tracks(a)?,
            Reference::Still { .. } => Default::default(),
        };
        // User-selected identifiers stay in the JSON receipt. The viewer
        // only embeds ordinals, numeric samples and typed choices.
        let mut exchanges = Vec::new();
        if let Some(d) = &duel
            && opts.video
        {
            for beat in &d.beats {
                let frame = (beat.at_s * f64::from(fps)).round() as u32;
                exchanges.push(json!({
                    "frame":frame.min(count-1),
                    "actor":u8::from(d.actors[1]==beat.attacker),
                    "hand":beat.hand, "response":beat.response, "target":beat.target
                }));
            }
        }
        // Text and optional user notes are data, never HTML or JavaScript.
        // Keep the editor usable directly from file:// without any fetch.
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut texts = json!({});
        for g in &guides {
            texts[g.appearance.key()] = json!({"text":g.text,"short_text":g.short_text});
        }
        let html = include_str!("reference.html")
            .replace(
                "{{PROMPTS}}",
                &STANDARD.encode(serde_json::to_vec(&texts).unwrap()),
            )
            .replace("{{CAST}}", &result["cast_linear_rgb"].to_string())
            .replace("{{EXCHANGES}}", &serde_json::to_string(&exchanges).unwrap())
            .replace("{{OTHER_FEET}}", &serde_json::to_string(&other).unwrap())
            .replace("{{CONTACTS}}", &serde_json::to_string(&contacts).unwrap())
            .replace("{{VIDEO}}", if opts.video { "true" } else { "false" })
            .replace("{{FPS}}", &fps.to_string())
            .replace("{{COUNT}}", &count.to_string())
            .replace("{{WIDTH}}", &scene.output().width.to_string())
            .replace("{{HEIGHT}}", &scene.output().height.to_string())
            .replace("{{REVISION}}", &scene.revision().to_string());
        write_viewer(out, opts, &html, &result)?;
    }
    export::report(&out.join("reference.json"), &result)?;
    result["directory"] = json!(out);
    result["total_ms"] = json!(elapsed_ms(start));
    let primary = viewer.unwrap_or(if opts.video {
        "reference.mp4"
    } else {
        "preview.png"
    });
    let text = format!(
        "{} · 第 {} 版 · {} → {}\n  提示词 → {}",
        scene.id(),
        scene.revision(),
        if opts.all {
            "六档对比"
        } else {
            level.label()
        },
        out.join(primary).display(),
        out.join("prompt.txt").display()
    );
    Ok((result, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_comparison_fits_six_modes_in_two_rows() {
        let mut input = Frame {
            width: 1,
            height: 2,
            samples: 1,
            row_pitch_bytes: 4,
            rgba: vec![255; 8],
        };
        let mut sheet = Sheet::new(&input);
        assert_eq!((sheet.frame.width, sheet.frame.height), (3, 4));
        for (i, mode) in Appearance::ALL.into_iter().enumerate() {
            input.rgba.fill(i as u8);
            sheet.put(mode, &input);
        }
        let pixels: Vec<_> = sheet
            .frame
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0])
            .collect();
        assert_eq!(pixels, [0, 1, 2, 0, 1, 2, 3, 4, 5, 3, 4, 5]);
    }

    #[test]
    fn sheet_keeps_partial_edge_tiles_and_never_downsamples_a_source_in_place() {
        let mut input = Frame {
            width: 1281,
            height: 3,
            samples: 4,
            row_pitch_bytes: 5376,
            rgba: vec![255; 1281 * 3 * 4],
        };
        let mut sheet = Sheet::new(&input);
        assert_eq!((sheet.frame.width, sheet.frame.height), (1282, 6));
        for (i, mode) in Appearance::ALL.into_iter().enumerate() {
            let color = (i * 30) as u8;
            for pixel in input.rgba.as_chunks_mut::<4>().0 {
                pixel[0..3].fill(color);
            }
            let end = input.rgba.len() - 4;
            input.rgba[end] = color + 1;
            sheet.put(mode, &input);
            assert_eq!(input.rgba[end], color + 1);
        }
        let at = |x: usize, y: usize| sheet.frame.rgba[(y * 1282 + x) * 4];
        assert_eq!(
            [
                at(640, 1),
                at(1281, 1),
                at(640, 3),
                at(1281, 3),
                at(640, 5),
                at(1281, 5)
            ],
            [1, 31, 61, 91, 121, 151]
        );
        assert_eq!(at(641, 0), 30);
        assert_eq!(at(641, 4), 150);
    }
}
