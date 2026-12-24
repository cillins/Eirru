//! CLI receipts and exported trajectory rows share a projection convention.
use crate::{Failure, summary};
use eirru_core::{
    Animation, Appearance, Document, FramingReview, FramingWarning, Object, Sample, Scene,
};
use serde_json::{Value, json};

#[derive(clap::Args)]
pub(crate) struct Selection {
    /// Select a zero-based animation frame (default 0)
    #[arg(long, conflicts_with = "time")]
    frame: Option<u32>,
    /// Sample any time in seconds, including the exact end of the shot
    #[arg(long, value_name = "SECONDS", allow_negative_numbers = true)]
    time: Option<f64>,
}

impl Selection {
    pub fn at(frame: Option<u32>, time: Option<f64>) -> Result<Self, Failure> {
        if frame.is_some() && time.is_some() {
            return Err(Failure::input(
                "INVALID_SELECTION",
                "frame",
                "请选择帧号或时间中的一项",
            ));
        }
        Ok(Self { frame, time })
    }

    pub fn preview(&self, doc: Document) -> Result<(Scene, Value), Failure> {
        if let Document::Animated(a) = &doc
            && self.frame.is_none()
            && self.time.is_none()
        {
            return Self::at(Some(a.preview_frame()), None)?.resolve(doc);
        }
        self.resolve(doc)
    }

    pub fn resolve(&self, document: Document) -> Result<(Scene, Value), Failure> {
        self.resolve_with(document, |_, _| {})
    }

    /// Inspect the actual sample before consuming it for a receipt or render.
    pub fn inspect(
        &self,
        document: Document,
        level: Appearance,
        framing: &mut FramingReview,
    ) -> Result<(Scene, Value), Failure> {
        self.resolve_with(document, |a, s| framing.observe(a, s, level, None))
    }

    fn resolve_with(
        &self,
        document: Document,
        inspect: impl FnOnce(&Animation, &Sample),
    ) -> Result<(Scene, Value), Failure> {
        match document {
            Document::Still(scene) => {
                if self.frame.is_some() || self.time.is_some() {
                    return Err(animation_required());
                }
                let result = summary(&scene);
                Ok((*scene, result))
            }
            Document::Animated(a) => {
                let sample = match self.time {
                    Some(t) => a.sample_time(t)?,
                    None => a.sample_frame(self.frame.unwrap_or(0))?,
                };
                inspect(&a, &sample);
                let mut result = summary(&sample.scene);
                result["timeline"] = schedule(&a);
                result["sample"] = row(&sample);
                result["poses"] = poses(&sample);
                Ok((sample.scene, result))
            }
        }
    }
}

pub fn framing_summary(text: &mut String, warnings: &[FramingWarning]) {
    for w in warnings {
        let amount = w
            .overflow_px
            .map_or_else(String::new, |v| format!(" {v:.1} px"));
        text.push_str(&format!(
            "\n  {} · shot {} · {} ({}) · frames {}–{} ({} affected) · worst frame {} · {}{}",
            w.code,
            w.shot,
            w.target,
            w.part,
            w.first_frame,
            w.last_frame,
            w.affected_frames,
            w.worst_frame,
            w.edges.join("/"),
            amount
        ));
    }
}

pub fn animation_required() -> Failure {
    Failure {
        exit: 2,
        detail: None,
        code: "ANIMATION_REQUIRED",
        path: Some("schema".into()),
        message:
            "this operation requires a director.animation/0.2 or director.animation/0.3 document"
                .into(),
    }
}

pub fn schedule(a: &Animation) -> Value {
    let mut schedule = json!({
        "fps":a.fps(), "duration_s":a.duration_s(), "frame_count":a.frame_count(),
        "preview_frame":a.preview_frame(), "camera_mode":a.camera_mode(), "clips":a.clips()
    });
    let shots = a.shots();
    if shots.len() > 1 || shots[0].cue.is_some() {
        schedule["shots"] = json!(shots);
    }
    let targets: Vec<_> = a.transform_targets().collect();
    if !targets.is_empty() {
        schedule["transform_targets"] = json!(targets);
    }
    let rigs = a.rigs().collect::<Vec<_>>();
    if !rigs.is_empty() {
        schedule["rigs"] = json!(rigs);
    }
    if a.camera_key_count() > 0 {
        schedule["camera_key_count"] = json!(a.camera_key_count());
        schedule["cuts_s"] = json!(a.camera_cuts().collect::<Vec<_>>());
    }
    if let Some(duel) = a.duel() {
        schedule["duel"] = json!(duel);
    }
    schedule
}

/// A vehicle's screen position follows its body centre. A walker's position
/// follows the root at half height; head and feet use the separate landmarks.
pub fn row(s: &Sample) -> Value {
    let scene = &s.scene;
    let motions: Vec<_> = scene
        .motion_records()
        .map(|(object, motion)| {
            let mut point = motion.position;
            let h = match object {
                Object::Car { size, .. } => size[1] * 0.5,
                Object::Mannequin { height, .. } => height * 0.5,
                Object::Box { .. } => 0.0,
            };
            if let Some(pose) = motion.transform {
                let d = pose.rotation().mul_vec3([0., h, 0.].into()).to_array();
                for (v, u) in point.iter_mut().zip(d) {
                    *v += u;
                }
            } else {
                point[1] += h;
            }
            let mut record = json!(motion);
            record["screen_center_px"] = if motion.transform.is_some_and(|t| !t.visible) {
                Value::Null
            } else {
                json!(scene.project(point))
            };
            record
        })
        .collect();
    json!({
        "frame":s.frame, "time_s":s.time_s, "camera":scene.camera(),
        "motions":motions, "projections":scene.control_projections()
    })
}

/// Evaluated landmarks and contact state, on the same clock as the control row.
pub fn poses(s: &Sample) -> Value {
    let mut data = json!({
        "frame":s.frame, "time_s":s.time_s, "walk_model":eirru_core::WALK_MODEL,
        "actors":s.scene.joints().collect::<Vec<_>>(), "projections":s.scene.projections()
    });
    if !s.rigs.is_empty() {
        data["rigs"] = json!(s.rigs);
    }
    data
}
