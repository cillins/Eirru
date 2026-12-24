use super::{
    Options, blend,
    plan::{Film, Mix, Shot},
};
use crate::{Failure, VERSION, elapsed_ms, export, reference, video::Encoder};
use eirru_core::{Animation, Document, FramingReview, FramingWarning, Scene};
use eirru_render::{Frame, Renderer};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

fn save(path: &Path, data: &[u8]) -> Result<(), Failure> {
    export::write_file(path, |w| {
        w.write_all(data)
            .map_err(|e| Failure::file("WRITE_ERROR", path, e))
    })
}

// One master and at most two active source shots. The same uncompressed
// frame can feed an independent shot and the master without a second render.
struct Output {
    dir: PathBuf,
    prefix: String,
    frames: u32,
    written: u32,
    sequence: bool,
    encoder: Option<Encoder>,
}

impl Output {
    fn start(
        film: &Film,
        options: &Options,
        root: &Path,
        shot: Option<usize>,
    ) -> Result<Self, Failure> {
        let prefix = shot.map_or_else(String::new, |i| format!("shots/{:02}/", i + 1));
        let frames = shot.map_or_else(|| film.frames(), |i| film.shots[i].frames);
        let dir = root.join(&prefix);
        let sequence = options.keep_frames || options.frames_only;
        fs::create_dir_all(if sequence {
            dir.join("frames")
        } else {
            dir.clone()
        })
        .map_err(|e| Failure::file("WRITE_ERROR", &dir, e))?;
        let encoder = (!options.frames_only)
            .then(|| Encoder::start(&dir, film.format))
            .transpose()?;
        Ok(Self {
            dir,
            prefix,
            frames,
            written: 0,
            sequence,
            encoder,
        })
    }

    fn push(&mut self, image: &Frame) -> Result<(), Failure> {
        if self.written == 0 {
            export::png(&self.dir.join("first.png"), image)?;
        }
        if self.written + 1 == self.frames {
            export::png(&self.dir.join("last.png"), image)?;
        }
        if self.sequence {
            export::png(
                &self
                    .dir
                    .join(format!("frames/frame_{:06}.png", self.written)),
                image,
            )?;
        }
        if let Some(encoder) = &mut self.encoder {
            encoder.write(&image.rgba)?;
        }
        self.written += 1;
        Ok(())
    }

    fn finish(self, entry: &mut Value, text: &str) -> Result<(), Failure> {
        if self.written != self.frames {
            return Err(Failure::file(
                "FRAME_COUNT_MISMATCH",
                &self.dir,
                format!("expected {} frames, wrote {}", self.frames, self.written),
            ));
        }
        let prefix = self.prefix;
        entry["paths"] = json!({
            "video":self.encoder.is_some().then(||format!("{prefix}reference.mp4")),
            "frames":self.sequence.then(||format!("{prefix}frames/frame_%06d.png")),
            "first":format!("{prefix}first.png"),"last":format!("{prefix}last.png"),
            "prompt":format!("{prefix}prompt.txt")
        });
        if let Some(encoder) = self.encoder {
            entry["encoding"] = encoder.finish(self.frames)?;
        }
        save(&self.dir.join("prompt.txt"), text.as_bytes())
    }
}

struct Track<'a> {
    index: usize,
    shot: &'a Shot,
    source: &'a Document,
    image: Option<Frame>,
    framing: FramingReview,
    output: Option<Output>,
}

impl<'a> Track<'a> {
    fn new(film: &'a Film, index: usize) -> Self {
        let shot = &film.shots[index];
        Self {
            index,
            shot,
            source: &film.sources[&shot.scene],
            image: None,
            framing: FramingReview::default(),
            output: None,
        }
    }

    fn sample_info(&self, frame: u32, fps: u32) -> Value {
        let local = frame - self.shot.start;
        let source_time = match self.source {
            Document::Animated(a) => Some(self.shot.time(local, fps, a.fps())),
            Document::Still(_) => None,
        };
        json!({"index":self.index+1,"id":self.shot.id,"scene":self.shot.scene,
            "local_frame":local,"source_shot":self.shot.source_shot,"source_time_s":source_time})
    }

    // Both sequential export and random access use the same master frame.
    // Evaluate the two local clocks before blending, including trims and speed.
    fn overlap<'b>(
        &mut self,
        old: &mut Track<'_>,
        film: &Film,
        renderer: &Renderer,
        frame: u32,
        buffer: &'b mut Option<Frame>,
    ) -> Result<&'b Frame, Failure> {
        let shot = self.shot;
        let offset = frame - shot.start;
        let a = old.frame(film, renderer, frame - old.shot.start)?;
        let b = self.frame(film, renderer, offset)?;
        let dest = buffer.get_or_insert_with(|| Frame {
            width: a.width,
            height: a.height,
            row_pitch_bytes: a.row_pitch_bytes,
            samples: a.samples,
            rgba: vec![0; a.rgba.len()],
        });
        blend::mix(dest, a, b, shot.mix, offset, shot.overlap);
        Ok(dest)
    }

    /// Use the output camera and aspect ratio for both CPU inspection and rendering.
    fn sample(&mut self, a: &Animation, film: &Film, local: u32) -> Result<Scene, Failure> {
        let format = film.format;
        let mut sample = a.sample_time_exact(self.shot.time(local, format.fps, a.fps()))?;
        let scene = &sample.scene;
        if scene.output().width != format.width || scene.output().height != format.height {
            sample.scene = scene.reframe(scene.camera().clone(), format.width, format.height)?;
        }
        self.framing.observe(
            a,
            &sample,
            film.appearance,
            Some((self.index + 1, self.shot.start + local)),
        );
        Ok(sample.scene)
    }

    fn frame(&mut self, film: &Film, renderer: &Renderer, local: u32) -> Result<&Frame, Failure> {
        let format = film.format;
        if self.image.is_none() || matches!(self.source, Document::Animated(_)) {
            let sampled;
            let view = match self.source {
                Document::Still(scene)
                    if scene.output().width == format.width
                        && scene.output().height == format.height =>
                {
                    scene.as_ref()
                }
                Document::Still(scene) => {
                    sampled = scene.reframe(scene.camera().clone(), format.width, format.height)?;
                    &sampled
                }
                Document::Animated(a) => {
                    sampled = self.sample(a, film, local)?;
                    &sampled
                }
            };
            self.image = Some(renderer.render_with(view, film.appearance)?);
        }
        let image = self.image.as_ref().unwrap();
        if let Some(output) = &mut self.output {
            output.push(image)?;
        }
        Ok(image)
    }

    fn finish(self, film: &Film, manifest: &mut Value) -> Result<Vec<FramingWarning>, Failure> {
        if let Some(output) = self.output {
            let prompt = format!(
                "参考白模的构图、运镜和动作节奏，保持画面无字幕。\n单镜 {:.3} 秒，{}\n",
                film.seconds(self.shot.frames),
                self.shot.intent
            );
            output.finish(&mut manifest["shots"][self.index], &prompt)?;
        }
        Ok(self.framing.finish())
    }
}

/// A dry run visits only the selected source samples. No GPU or image buffer is required.
pub(super) fn review(film: &Film) -> Result<Vec<FramingWarning>, Failure> {
    let mut warnings = Vec::new();
    for (i, shot) in film.shots.iter().enumerate() {
        let mut track = Track::new(film, i);
        if let Document::Animated(a) = track.source
            && a.has_framing_subjects()
        {
            for local in 0..shot.frames {
                track.sample(a, film, local)?;
            }
            warnings.extend(track.framing.finish());
        }
    }
    Ok(warnings)
}

/// Seek straight to the active edit; a PNG preview never starts an encoder,
/// emits split shots, or renders any earlier frames.
pub(super) fn preview(
    film: &Film,
    frame: u32,
    path: &Path,
    start: Instant,
) -> Result<(Value, String), Failure> {
    if frame >= film.frames() {
        return Err(Failure::input(
            "FRAME_OUT_OF_RANGE",
            "frame",
            format!("expected a zero-based frame in 0..{}", film.frames()),
        ));
    }
    reference::protect_history(path)?;
    if path.is_symlink() || path.exists() || path.file_name().is_none() {
        return Err(Failure::input(
            "OUTPUT_CONFLICT",
            "--out",
            "choose a new file for the PNG preview",
        ));
    }
    // The latest start is the incoming shot. Valid plans always begin at 0
    // and leave at least one unmixed frame between two overlaps.
    let i = film.shots.partition_point(|s| s.start <= frame) - 1;
    let mut current = Track::new(film, i);
    let shot = current.shot;
    let local = frame - shot.start;
    let mut shots = vec![current.sample_info(frame, film.format.fps)];
    let mut transition = Value::Null;
    let renderer = Renderer::new()?;
    let mut buffer = None;
    let mut warnings = Vec::new();
    let image = if local < shot.overlap {
        let mut old = Track::new(film, i - 1);
        shots.insert(0, old.sample_info(frame, film.format.fps));
        let (a, b, den) = blend::weights(shot.mix, local, shot.overlap);
        let weight = |n| f64::from(n) / f64::from(den);
        transition = json!({"type":shot.mix,"from_shot":i,"to_shot":i+1,
            "start_frame":shot.start,"end_frame":shot.start+shot.overlap,
            "offset":local,"frames":shot.overlap,
            "weights":{"outgoing":weight(a),"incoming":weight(b),"black":weight(den-a-b)}});
        let image = current.overlap(&mut old, film, &renderer, frame, &mut buffer)?;
        warnings.extend(old.framing.finish());
        image
    } else {
        if i > 0 && local == 0 {
            transition = json!({"type":"cut","from_shot":i,"to_shot":i+1,"frames":0,
                "start_frame":frame,"end_frame":frame});
        }
        current.frame(film, &renderer, local)?
    };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| Failure::file("WRITE_ERROR", parent, e))?;
    }
    export::png(path, image)?;
    let (width, height) = (image.width, image.height);
    warnings.extend(current.framing.finish());
    let time = film.seconds(frame);
    let report = json!({
        "schema":super::SCHEMA,"version":VERSION,"frame":frame,"frame_count":film.frames(),
        "time_s":time,"fps":film.format.fps,"appearance":film.appearance,"path":path,
        "output":{"width":width,"height":height},"shots":shots,"framing_warnings":warnings,
        "transition":transition,"gpu":renderer.info(),"total_ms":elapsed_ms(start)
    });
    let mut text = format!("frame {frame} · {time:.3} s");
    if let Some(kind) = report["transition"]["type"].as_str() {
        text.push_str(&format!(" · {kind} {i} → {}", i + 1));
        if shot.overlap > 0 {
            text.push_str(&format!(" ({}/{})", local + 1, shot.overlap));
        }
    }
    text.push_str(&format!(" · {}×{} PNG → {}", width, height, path.display()));
    crate::sampling::framing_summary(&mut text, &warnings);
    Ok((report, text))
}

fn guide(film: &Film) -> String {
    let mut text = format!(
        "参考白模的构图、运镜和动作节奏，保持画面无字幕。全片 {:.3} 秒，共 {} 镜。\n",
        film.seconds(film.frames()),
        film.shots.len()
    );
    for (i, shot) in film.shots.iter().enumerate() {
        let kind = match shot.mix {
            Mix::Cut if i == 0 => "开场".to_string(),
            Mix::Cut => "硬切".to_string(),
            Mix::Dissolve => format!("叠化 {:.3} 秒", film.seconds(shot.overlap)),
            Mix::FadeBlack => format!("淡黑 {:.3} 秒", film.seconds(shot.overlap)),
        };
        text.push_str(&format!(
            "第 {} 镜（{:.3}–{:.3} 秒，{}）{}\n",
            i + 1,
            film.seconds(shot.start),
            film.seconds(shot.end()),
            kind,
            shot.intent
        ));
    }
    text
}

pub(super) fn write(
    film: &Film,
    options: &Options,
    dir: &Path,
    manifest: &mut Value,
) -> Result<Vec<FramingWarning>, Failure> {
    let mut warnings = Vec::new();
    save(&dir.join("composition.json"), &film.replay)?;
    let renderer = Renderer::new()?;
    let mut master = Output::start(film, options, dir, None)?;
    let mut previous: Option<Track<'_>> = None;
    let mut mixed = None;
    for (i, shot) in film.shots.iter().enumerate() {
        let mut current = Track::new(film, i);
        if options.split_shots {
            current.output = Some(Output::start(film, options, dir, Some(i))?);
        }
        if let Some(mut old) = previous.take() {
            // Consume the outgoing tail and the incoming head in lockstep.
            // The overlap belongs to both independent clips but only once
            // to the film. No buffer proportional to its duration is needed.
            for frame in shot.start..shot.start + shot.overlap {
                master.push(current.overlap(&mut old, film, &renderer, frame, &mut mixed)?)?;
            }
            warnings.extend(old.finish(film, manifest)?);
        }
        let tail = film.shots.get(i + 1).map_or(0, |s| s.overlap);
        for k in shot.overlap..shot.frames - tail {
            master.push(current.frame(film, &renderer, k)?)?;
        }
        previous = Some(current);
    }
    if let Some(last) = previous {
        warnings.extend(last.finish(film, manifest)?);
    }
    master.finish(manifest, &guide(film))?;
    manifest["paths"]["composition"] = json!("composition.json");
    manifest["gpu"] = json!(renderer.info());
    manifest["split_shots"] = json!(options.split_shots);
    Ok(warnings)
}
