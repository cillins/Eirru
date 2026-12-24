//! Compile the timeline once. Sampling is stateless so seeking, rendering and
//! exporting use the same clock and the same resolved motion.
mod autorig;
pub use autorig::{
    Bone, RiderSample, RigDescription, RigMotion, RigPart, RigSample, VehicleKind, WheelSample,
};
mod balance;
mod camera;
mod compile;
mod duel;
mod framing;
pub use framing::{FramingReview, FramingWarning};
mod gait;
mod grounding;
mod ik;
mod keyframe;
pub use keyframe::{FRAME_ALIGNMENT_TOLERANCE_S, align_frame_time};
mod transform;
pub use transform::TransformSample;
mod retime;
mod review;
mod rig;
mod sample;
mod shots;
pub use shots::{Shot, ShotCue, ShotEvent};
mod shuffle;
mod support;
mod walk;

use crate::{Scene, SceneError};
pub use duel::{ArmIk, Beat, Duel, Hand, Response, Target};
pub use gait::{Foot, Pose};
pub use grounding::Grounding;
pub use ik::FootIk;
pub use review::{Framing, Review, Warning};
pub use rig::{Body, Contact, JointSample, Rig, SOLE_RINGS, Side, arm_centers, leg_centers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use walk::WALK_MODEL;

pub const ANIMATION_SCHEMA: &str = "director.animation/0.2";
pub const TIRE_RADIUS_RATIO: f32 = 0.325 / 1.47;
/// Radius in 1.8 m rig space, shared by contact planning and the action mesh.
pub const FIST_RADIUS: f32 = 0.073;
pub const ACTION_HEAD_RADIUS: f32 = 0.127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Idle,
    Walk,
    Shuffle,
    Turn,
    Stop,
    Move,
    /// Evaluated by timeline.transforms, never a legacy clip.
    #[serde(skip_deserializing)]
    Transform,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraMode {
    #[default]
    Fixed,
    Follow,
    Dolly,
    Orbit,
    Keyframes,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraTrack {
    mode: CameraMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keys: Vec<camera::CameraKey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(default)]
    lag_s: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    distance_m: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    degrees: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AfterClear {
    clip: String,
    #[serde(default)]
    margin_m: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clip {
    id: String,
    target: String,
    action: Action,
    start_s: f64,
    end_s: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    forward: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ramp_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after_clear: Option<AfterClear>,
    /// Signed fore-aft offset of one foot, in metres. A turn plants the new stance.
    #[serde(skip_serializing_if = "Option::is_none")]
    stagger_m: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Timeline {
    fps: u32,
    duration_s: f64,
    #[serde(default)]
    camera: CameraTrack,
    #[serde(default)]
    clips: Vec<Clip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    transforms: Vec<transform::Track>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rigs: Vec<autorig::RigSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shots: Vec<ShotCue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duel: Option<Duel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_s: Option<f64>,
}

/// Endpoints are absolute in world space. Starts are resolved against earlier
/// clips on the same target before the optional clearance gate is evaluated.
#[derive(Debug, Serialize)]
pub struct ResolvedClip {
    pub id: String,
    pub target: String,
    pub action: Action,
    pub requested_start_s: f64,
    pub start_s: f64,
    pub end_s: f64,
    pub ramp_s: f64,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub from_forward: Option<[f32; 3]>,
    pub to_forward: Option<[f32; 3]>,
    pub length_m: f32,
    pub peak_speed_m_s: f32,
    pub clearance_s: Option<f64>,
    #[serde(skip)]
    from_stagger_m: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stagger_m: Option<f32>,
    #[serde(skip)]
    offset_m: f32,
    #[serde(skip)]
    route: Vec<(f32, glam::Vec3)>,
}

#[derive(Debug, Serialize)]
pub struct Animation {
    #[serde(flatten)]
    base: Scene,
    timeline: Timeline,
    #[serde(skip)]
    count: u32,
    #[serde(skip)]
    resolved: Vec<ResolvedClip>,
    #[serde(skip)]
    tracks: BTreeMap<usize, Vec<usize>>,
    #[serde(skip)]
    subject: Option<usize>,
    #[serde(skip)]
    framing_targets: framing::Plan,
    #[serde(skip)]
    pair: Option<[usize; 2]>,
    #[serde(skip)]
    floor: support::Floor,
    #[serde(skip)]
    transforms: transform::Plan,
}

/// Position is the object's declared origin. Feet offsets are local to the root.
#[derive(Debug, Clone, Serialize)]
pub struct Motion {
    pub id: String,
    pub clip: Option<String>,
    pub action: Action,
    pub position: [f32; 3],
    pub forward: Option<[f32; 3]>,
    pub speed_m_s: f32,
    pub travel_m: f32,
    /// Original blocking controls retained for trajectory interchange.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pose: Option<Pose>,
    #[serde(skip)]
    performed: Option<Pose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wheel_angle_rad: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transform: Option<TransformSample>,
}

impl Motion {
    /// The exact pose used for rendering, inspection and pose export.
    pub fn render_pose(&self) -> Option<&Pose> {
        self.performed.as_ref().or(self.pose.as_ref())
    }
}

#[derive(Debug)]
pub struct Sample {
    pub scene: Scene,
    pub rigs: Vec<RigSample>,
    pub frame: Option<u32>,
    pub time_s: f64,
}

impl Animation {
    pub fn duel(&self) -> Option<&Duel> {
        self.timeline.duel.as_ref()
    }
    pub fn base(&self) -> &Scene {
        &self.base
    }
    pub fn fps(&self) -> u32 {
        self.timeline.fps
    }
    pub fn duration_s(&self) -> f64 {
        self.timeline.duration_s
    }
    pub fn frame_count(&self) -> u32 {
        self.count
    }
    pub fn clips(&self) -> &[ResolvedClip] {
        &self.resolved
    }
    pub fn camera_subject(&self) -> Option<&str> {
        self.timeline.camera.subject.as_deref()
    }
    pub fn camera_distance_m(&self) -> Option<f32> {
        self.timeline.camera.distance_m
    }
    pub fn camera_sweep_degrees(&self) -> Option<f32> {
        self.timeline.camera.degrees
    }
    pub fn transform_targets(&self) -> impl Iterator<Item = &str> {
        self.timeline
            .transforms
            .iter()
            .map(|track| track.target.as_str())
    }
    pub fn rigs(&self) -> impl Iterator<Item = &RigDescription> {
        self.transforms.rigs.iter().map(|r| &r.description)
    }
    /// Sample the controls without instantiating meshes or evaluating the whole scene.
    pub fn rig_motion(&self, frame: u32) -> impl Iterator<Item = (&RigDescription, RigMotion)> {
        let t = f64::from(frame) / f64::from(self.fps());
        self.transforms
            .rigs
            .iter()
            .filter(move |_| frame < self.count)
            .map(move |r| (&r.description, r.motion_at(t)))
    }
    pub fn camera_key_count(&self) -> usize {
        self.timeline.camera.keys.len()
    }
    pub fn camera_cuts(&self) -> impl Iterator<Item = f64> + '_ {
        self.timeline
            .camera
            .cuts()
            .filter(|t| *t < self.duration_s())
    }
    pub fn camera_mode(&self) -> CameraMode {
        self.timeline.camera.mode
    }

    pub fn preview_frame(&self) -> u32 {
        let t = self.timeline.preview_s.unwrap_or(self.duration_s() * 0.5);
        ((t * self.fps() as f64).round() as u32).min(self.count - 1)
    }

    pub fn sample_frame(&self, frame: u32) -> Result<Sample, SceneError> {
        if frame >= self.count {
            return Err(SceneError::new(
                "FRAME_OUT_OF_RANGE",
                "frame",
                format!("expected 0..{}", self.count),
            ));
        }
        self.at(frame as f64 / self.fps() as f64, Some(frame))
    }

    /// Inspect an authored timestamp using the same precision as input keys.
    /// The exact endpoint can be inspected, but is never an encoded frame.
    pub fn sample_time(&self, time_s: f64) -> Result<Sample, SceneError> {
        self.sample_time_exact(align_frame_time(time_s, self.fps()))
    }

    /// Evaluate a computed continuous time, e.g. a retimed source sample.
    /// Decimal input tolerance here could leak the next shot into a slow edit.
    pub fn sample_time_exact(&self, time_s: f64) -> Result<Sample, SceneError> {
        if !time_s.is_finite() || !(0.0..=self.duration_s()).contains(&time_s) {
            return Err(SceneError::new(
                "TIME_OUT_OF_RANGE",
                "time_s",
                format!("expected 0..={} s", self.duration_s()),
            ));
        }
        self.at(time_s, None)
    }
}

fn smooth(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl ResolvedClip {
    fn duration(&self) -> f64 {
        self.end_s - self.start_s
    }

    /// Integral of a unit-height trapezoidal velocity curve. A zero ramp is linear.
    fn travel(&self, time_s: f64) -> (f32, f32) {
        let duration = self.duration();
        let dt = (time_s - self.start_s).clamp(0.0, duration);
        if dt >= duration {
            return (1.0, 0.0);
        }
        if time_s < self.start_s {
            return (0.0, 0.0);
        }
        let r = self.ramp_s;
        let (distance, scale) = if dt < r {
            (dt * dt / (2.0 * r), dt / r)
        } else if dt > duration - r {
            let left = duration - dt;
            (duration - r - left * left / (2.0 * r), left / r)
        } else {
            (dt - r / 2.0, 1.0)
        };
        (
            (distance / (duration - r)) as f32,
            self.peak_speed_m_s * scale as f32,
        )
    }

    /// Analytic inverse of travel, independent of frame boundaries.
    pub fn arrival(&self, fraction: f64) -> f64 {
        let duration = self.duration();
        let r = self.ramp_s;
        let d = fraction.clamp(0.0, 1.0) * (duration - r);
        self.start_s
            + if d < r * 0.5 {
                (2.0 * r * d).sqrt()
            } else if d > duration - 1.5 * r {
                duration - (2.0 * r * (duration - r - d).max(0.0)).sqrt()
            } else {
                d + r * 0.5
            }
    }
}
