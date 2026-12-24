use super::{Options, SCHEMA};
use crate::{Failure, video::Format};
use eirru_core::{Appearance, Document, MAX_INPUT_BYTES, Scene};
use eirru_direct::{Intent, modeling};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub(super) const MAX_SCENES: usize = 64;
pub(super) const MAX_SHOTS: usize = 256;
pub(super) const MAX_FRAMES: u32 = 7200;
pub(super) const MAX_PIXELS: u64 = 4_000_000_000;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    schema: String,
    #[serde(default = "default_fps")]
    fps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<Size>,
    #[serde(skip_serializing_if = "Option::is_none")]
    appearance: Option<Appearance>,
    #[serde(deserialize_with = "scene_map")]
    scenes: BTreeMap<String, Value>,
    shots: Vec<Edit>,
}

// A repeated scene name would silently replace every previous reference to it.
fn scene_map<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Value>, D::Error> {
    struct Scenes;
    impl<'de> serde::de::Visitor<'de> for Scenes {
        type Value = BTreeMap<String, Value>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of unique scene names to JSON documents or file paths")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut scenes = BTreeMap::new();
            while let Some(key) = map.next_key::<String>()? {
                if scenes.contains_key(&key) {
                    return Err(serde::de::Error::custom(format!("duplicate scene {key:?}")));
                }
                scenes.insert(key, map.next_value()?);
            }
            Ok(scenes)
        }
    }
    d.deserialize_map(Scenes)
}

fn default_fps() -> u32 {
    24
}
fn normal_speed() -> f64 {
    1.0
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Size {
    width: u32,
    height: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    scene: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shot: Option<usize>,
    #[serde(default)]
    in_s: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_s: Option<f64>,
    #[serde(default = "normal_speed")]
    speed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    intent: Option<String>,
    #[serde(default)]
    transition: Transition,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Transition {
    Cut {},
    Dissolve { duration_s: f64 },
    FadeBlack { duration_s: f64 },
}

impl Default for Transition {
    fn default() -> Self {
        Self::Cut {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mix {
    Cut,
    Dissolve,
    FadeBlack,
}

pub(super) struct Shot {
    pub id: String,
    pub scene: String,
    pub source_shot: Option<usize>,
    pub start: u32,
    pub frames: u32,
    pub overlap: u32,
    pub mix: Mix,
    pub source_in: f64,
    last_sample_s: Option<f64>,
    pub speed: f64,
    pub intent: String,
}

impl Shot {
    pub fn end(&self) -> u32 {
        self.start + self.frames
    }

    // A cut has no overlap. Its last outgoing and first incoming frames
    // are the useful comparison. A fade also needs samples on either side
    // of the (potentially completely black) midpoint.
    fn preview_frames(&self) -> Vec<u32> {
        if self.start == 0 {
            return vec![];
        }
        if self.overlap == 0 {
            return vec![self.start - 1, self.start];
        }
        let span = self.overlap - 1;
        let mut frames = vec![
            self.start + span / 4,
            self.start + span / 2,
            self.start + span - span / 4,
        ];
        frames.dedup();
        frames
    }

    pub fn time(&self, local_frame: u32, fps: u32, source_fps: u32) -> f64 {
        let time = self.source_in + f64::from(local_frame) * self.speed / f64::from(fps);
        // The authored offset was already normalized. Correct only arithmetic
        // round-off here: a speed change can legitimately sample just before a cut.
        let nearest = (time * f64::from(source_fps)).round() / f64::from(source_fps);
        let time = if (time - nearest).abs() <= 4. * f64::EPSILON * time.abs() {
            nearest
        } else {
            time
        };
        // A cut can be between source frames. Slow motion or a higher
        // destination fps must not sample the following camera early.
        self.last_sample_s.map_or(time, |end| time.min(end))
    }
}

pub(super) struct Film {
    pub format: Format,
    pub appearance: Appearance,
    pub shots: Vec<Shot>,
    pub sources: BTreeMap<String, Document>,
    pub replay: Vec<u8>,
}

fn read(path: &Path, stdin: bool) -> Result<Vec<u8>, Failure> {
    let mut data = Vec::new();
    let err = |e| Failure::file("READ_ERROR", path, e);
    let reader: Box<dyn Read> = if stdin {
        Box::new(io::stdin())
    } else {
        if !fs::metadata(path).map_err(err)?.is_file() {
            return Err(Failure::input(
                "INVALID_SOURCE",
                path.display().to_string(),
                "expected a JSON file",
            ));
        }
        Box::new(File::open(path).map_err(err)?)
    };
    reader
        .take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(err)?;
    if data.len() > MAX_INPUT_BYTES {
        return Err(Failure::input(
            "INPUT_LIMIT",
            path.display().to_string(),
            "JSON input exceeds 8 MiB",
        ));
    }
    Ok(data)
}

fn source(base: &Path, value: &mut Value, remaining: &mut usize) -> Result<Document, Failure> {
    if let Some(name) = value.as_str() {
        let file = base.join(name);
        let bytes = read(&file, false)?;
        *value = serde_json::from_slice(&bytes).map_err(|e| {
            Failure::input("INVALID_JSON", file.display().to_string(), e.to_string())
        })?;
    }
    // Bound the combined plan while expanding file references, before
    // retaining or compiling a second large scene.
    let compact = serde_json::to_vec(value).unwrap();
    *remaining = remaining.checked_sub(compact.len()).ok_or_else(|| {
        Failure::input("INPUT_LIMIT", "", "the self-contained edit exceeds 8 MiB")
    })?;
    let bytes = match value["schema"].as_str() {
        Some(modeling::BATCH_SCHEMA) => serde_json::to_vec(&modeling::batch(value)?).unwrap(),
        Some(eirru_direct::INTENT_SCHEMA) => {
            let mut intent = Intent::parse(&compact)?;
            intent.revision = 1;
            serde_json::to_vec(&eirru_direct::solve(&mut intent)?.scene).unwrap()
        }
        _ => compact,
    };
    Ok(Document::parse(&bytes)?)
}

fn whole_frames(seconds: f64, fps: u32, path: &str) -> Result<u32, Failure> {
    let ticks = eirru_core::align_frame_time(seconds, fps) * f64::from(fps);
    if !(1.0..=f64::from(MAX_FRAMES)).contains(&ticks.round())
        || (ticks - ticks.round()).abs() > 1e-6
    {
        return Err(Failure::input(
            "INVALID_DURATION",
            path,
            format!(
                "duration_s × {fps} fps must give a whole number of frames in 1..={MAX_FRAMES}"
            ),
        ));
    }
    Ok(ticks.round() as u32)
}

fn base(doc: &Document) -> &Scene {
    match doc {
        Document::Still(s) => s,
        Document::Animated(a) => a.base(),
    }
}

fn prefixed(mut error: Failure, prefix: &str) -> Failure {
    let path = match error.path.as_deref() {
        None | Some("" | ".") => prefix.to_owned(),
        Some(p) => format!("{prefix}.{p}"),
    };
    error.path = Some(path);
    error
}

impl Edit {
    fn resolve(
        &self,
        i: usize,
        doc: &Document,
        fps: u32,
        previous: Option<&Shot>,
    ) -> Result<Shot, Failure> {
        let path = |field: &str| format!("shots[{i}].{field}");
        let id = self
            .id
            .clone()
            .unwrap_or_else(|| format!("shot_{:02}", i + 1));
        if id.trim().is_empty() || id.chars().count() > 100 || id.chars().any(char::is_control) {
            return Err(Failure::input(
                "INVALID_ID",
                path("id"),
                "expected 1–100 printable characters",
            ));
        }
        if !self.speed.is_finite() || self.speed <= 0.0 {
            return Err(Failure::input(
                "INVALID_SPEED",
                path("speed"),
                "speed must be positive",
            ));
        }
        if self.in_s < 0.0 {
            return Err(Failure::input(
                "TIME_OUT_OF_RANGE",
                path("in_s"),
                "expected a non-negative source offset",
            ));
        }
        let mut source_in = self.in_s;
        let mut last_sample_s = None;
        let mut cue = None;
        let frames = match doc {
            Document::Still(_) => {
                if self.shot.is_some() || self.in_s != 0.0 || self.speed != 1.0 {
                    return Err(Failure::input(
                        "ANIMATION_REQUIRED",
                        format!("shots[{i}]"),
                        "shot, in_s and speed require animation",
                    ));
                }
                whole_frames(self.duration_s.unwrap_or(2.0), fps, &path("duration_s"))?
            }
            Document::Animated(a) => {
                let end = if let Some(index) = self.shot {
                    let shots = a.shots();
                    let shot =
                        index
                            .checked_sub(1)
                            .and_then(|k| shots.get(k))
                            .ok_or_else(|| {
                                Failure::input(
                                    "SHOT_OUT_OF_RANGE",
                                    path("shot"),
                                    format!("expected source shot 1..={}", shots.len()),
                                )
                            })?;
                    let rate = f64::from(a.fps());
                    source_in += f64::from(shot.start_frame) / rate;
                    let last = f64::from(shot.end_frame - 1) / rate;
                    if a.camera_cuts()
                        .any(|t| t > last && t < f64::from(shot.end_frame) / rate)
                    {
                        last_sample_s = Some(last);
                    }
                    cue = shot.cue.map(|c| c.intent.as_str());
                    f64::from(shot.end_frame) / rate
                } else {
                    a.duration_s()
                };
                // Align after adding the shot's start, so a rounded trim
                // cannot slip just below the exclusive end of the selection.
                source_in = eirru_core::align_frame_time(source_in, a.fps());
                if source_in >= end {
                    return Err(Failure::input(
                        "TIME_OUT_OF_RANGE",
                        path("in_s"),
                        "offset must be inside the selected source range",
                    ));
                }
                let available = (end - source_in) / self.speed;
                match self.duration_s {
                    Some(seconds) => {
                        let n = whole_frames(seconds, fps, &path("duration_s"))?;
                        if f64::from(n) / f64::from(fps) > available + 1e-8 {
                            return Err(Failure::input(
                                "TIME_OUT_OF_RANGE",
                                path("duration_s"),
                                format!(
                                    "only {available:.6} s available at this speed; trim the shot or reduce speed"
                                ),
                            ));
                        }
                        n
                    }
                    // Every sample is strictly before the exclusive out point,
                    // even if source and destination frame rates differ.
                    None => {
                        let ticks = (available * f64::from(fps) - 1e-9).ceil().max(1.);
                        if ticks > f64::from(MAX_FRAMES) {
                            return Err(Failure::input(
                                "EXPORT_LIMIT",
                                path("duration_s"),
                                "trim the shot or increase speed",
                            ));
                        }
                        ticks as u32
                    }
                }
            }
        };
        let (mix, overlap) = match self.transition {
            Transition::Cut {} => (Mix::Cut, 0),
            Transition::Dissolve { duration_s } => (
                Mix::Dissolve,
                whole_frames(duration_s, fps, &path("transition.duration_s"))?,
            ),
            Transition::FadeBlack { duration_s } => (
                Mix::FadeBlack,
                whole_frames(duration_s, fps, &path("transition.duration_s"))?,
            ),
        };
        if overlap > 0
            && (overlap >= frames
                || previous.is_none_or(|prev| prev.overlap + overlap >= prev.frames))
        {
            return Err(Failure::input(
                "INVALID_TRANSITION",
                path("transition"),
                "a transition needs a preceding shot and at least one unblended frame in each shot",
            ));
        }
        let start = previous.map_or(0, Shot::end) - overlap;
        let intent = self.intent.as_deref().or(cue).unwrap_or(&self.scene).trim();
        if intent.is_empty()
            || intent.chars().count() > eirru_direct::MAX_PROMPT
            || intent.chars().any(|c| c.is_control() && !c.is_whitespace())
        {
            return Err(Failure::input(
                "INVALID_PROMPT",
                path("intent"),
                "expected 1–4096 printable characters",
            ));
        }
        Ok(Shot {
            id,
            scene: self.scene.clone(),
            source_shot: self.shot,
            start,
            frames,
            mix,
            overlap,
            source_in,
            last_sample_s,
            speed: self.speed,
            intent: intent.to_owned(),
        })
    }
}

impl Film {
    pub fn load(opts: &Options) -> Result<Self, Failure> {
        let bytes = read(&opts.input, opts.input == Path::new("-"))?;
        let mut deserializer = serde_json::Deserializer::from_slice(&bytes);
        let mut plan: Plan = serde_path_to_error::deserialize(&mut deserializer).map_err(|e| {
            Failure::input(
                "INVALID_COMPOSITION",
                e.path().to_string(),
                e.inner().to_string(),
            )
        })?;
        deserializer
            .end()
            .map_err(|e| Failure::input("INVALID_JSON", "plan", e.to_string()))?;
        if plan.schema != SCHEMA {
            return Err(Failure::input(
                "INVALID_SCHEMA",
                "schema",
                format!("expected {SCHEMA}"),
            ));
        }
        if !(1..=120).contains(&plan.fps) {
            return Err(Failure::input("INVALID_FPS", "fps", "expected 1..=120"));
        }
        if !(1..=MAX_SCENES).contains(&plan.scenes.len())
            || !(1..=MAX_SHOTS).contains(&plan.shots.len())
        {
            return Err(Failure::input(
                "INVALID_COMPOSITION",
                "plan",
                format!("expected 1–{MAX_SCENES} scenes and 1–{MAX_SHOTS} shots"),
            ));
        }
        let mut sources = BTreeMap::new();
        let mut remaining = MAX_INPUT_BYTES;
        let dir = opts.input.parent().unwrap_or(Path::new("."));
        for (name, value) in &mut plan.scenes {
            if name.trim().is_empty()
                || name.chars().count() > 100
                || name.chars().any(char::is_control)
            {
                return Err(Failure::input(
                    "INVALID_ID",
                    "scenes",
                    "expected 1–100 printable characters per scene name",
                ));
            }
            let doc = source(dir, value, &mut remaining)
                .map_err(|e| prefixed(e, &format!("scenes.{name}")))?;
            sources.insert(name.clone(), doc);
        }
        let mut ids = HashSet::new();
        let mut shots = Vec::new();
        for (i, edit) in plan.shots.iter_mut().enumerate() {
            // Resolve the effective edit once for timing, preview, export and replay.
            // This also restores overlapping frames to their respective shots.
            if opts.cuts_only {
                edit.transition = Transition::default();
            }
            let doc = sources.get(&edit.scene).ok_or_else(|| {
                Failure::input("UNKNOWN_SCENE", format!("shots[{i}].scene"), &edit.scene)
            })?;
            let shot = edit.resolve(i, doc, plan.fps, shots.last())?;
            if !ids.insert(shot.id.clone()) {
                return Err(Failure::input(
                    "DUPLICATE_ID",
                    format!("shots[{i}].id"),
                    shot.id,
                ));
            }
            shots.push(shot);
        }
        let default = base(&sources[&shots[0].scene]).output();
        let size = plan.output.get_or_insert(Size {
            width: default.width,
            height: default.height,
        });
        let format = Format {
            width: size.width,
            height: size.height,
            fps: plan.fps,
        };
        let frames = shots.last().unwrap().end();
        // Reframe in 3D at a common resolution; never stretch a rasterized source.
        for (name, doc) in &sources {
            let scene = base(doc);
            scene
                .reframe(scene.camera().clone(), size.width, size.height)
                .map_err(|e| prefixed(e.into(), &format!("scenes.{name}")))?;
        }
        if opts.frame.is_none()
            && !opts.frames_only
            && (!size.width.is_multiple_of(2) || !size.height.is_multiple_of(2))
        {
            return Err(Failure::input(
                "VIDEO_DIMENSIONS",
                "output",
                "H.264 needs even dimensions; --frames-only also accepts odd sizes",
            ));
        }
        if frames > MAX_FRAMES
            || u64::from(size.width) * u64::from(size.height) * u64::from(frames) > MAX_PIXELS
        {
            return Err(Failure::input(
                "EXPORT_LIMIT",
                "shots",
                "film exceeds 7200 frames or four billion output pixels",
            ));
        }
        let appearance = opts
            .appearance
            .or(plan.appearance)
            .unwrap_or(Appearance::PRIMARY);
        plan.appearance = Some(appearance);
        // Freeze inputs so moving the result does not break source references.
        let mut replay = serde_json::to_vec_pretty(&plan).unwrap();
        if replay.len() > MAX_INPUT_BYTES {
            replay = serde_json::to_vec(&plan).unwrap();
        }
        if replay.len() > MAX_INPUT_BYTES {
            return Err(Failure::input(
                "INPUT_LIMIT",
                "scenes",
                "the self-contained edit exceeds 8 MiB",
            ));
        }
        Ok(Self {
            format,
            shots,
            sources,
            appearance,
            replay,
        })
    }

    pub fn frames(&self) -> u32 {
        self.shots.last().unwrap().end()
    }

    pub fn seconds(&self, n: u32) -> f64 {
        f64::from(n) / f64::from(self.format.fps)
    }

    pub fn manifest(&self) -> Value {
        let shots:Vec<_>=self.shots.iter().enumerate().map(|(i,s)|json!({
            "index":i+1, "id":s.id, "scene":s.scene,"source_shot":s.source_shot,
            "source_in_s":s.source_in,"speed":s.speed,"intent":s.intent,
            "start_frame":s.start,"end_frame":s.end(),"frame_count":s.frames,
            "start_s":self.seconds(s.start),"end_s":self.seconds(s.end()),"duration_s":self.seconds(s.frames),
            "transition":{"type":s.mix,"frames":s.overlap,"duration_s":self.seconds(s.overlap),
                "start_frame":s.start,"end_frame":s.start+s.overlap,"preview_frames":s.preview_frames()}
        })).collect();
        json!({
            "schema":SCHEMA,"appearance":self.appearance,"fps":self.format.fps,
            "output":{"width":self.format.width,"height":self.format.height},
            "scene_count":self.sources.len(),"shot_count":shots.len(),"shots":shots,
            "frame_count":self.frames(),"duration_s":self.seconds(self.frames()),
            "overlap_frames":self.shots.iter().map(|s|s.overlap).sum::<u32>(),
            "source_crc32":format!("{:08x}",crc32fast::hash(&self.replay))
        })
    }
}
