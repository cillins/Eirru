//! Common clock for rigid transforms and cameras. Each outgoing key owns
//! the curve on its right. Binary search makes random access stateless.
use crate::SceneError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Curve {
    #[default]
    Linear,
    Smooth,
    Step,
}

impl Curve {
    pub(super) fn is_linear(&self) -> bool {
        matches!(self, Self::Linear)
    }
}

pub const FRAME_ALIGNMENT_TOLERANCE_S: f64 = 0.5e-6;

/// JSON authors often serialize seconds to six or seven decimal places.
/// Normalize once before validating and sampling, so a cut, its cue and a
/// visibility key use the very same instant. Never round negatives to zero.
pub fn align_frame_time(seconds: f64, fps: u32) -> f64 {
    if fps == 0 {
        return seconds;
    }
    let fps = f64::from(fps);
    let nearest = (seconds * fps).round() / fps;
    if nearest > 0. && (seconds - nearest).abs() <= FRAME_ALIGNMENT_TOLERANCE_S {
        nearest
    } else {
        seconds
    }
}

pub(super) fn sync_time(t: &mut f64, fps: u32) {
    *t = align_frame_time(*t, fps);
}

pub(super) trait Key {
    fn time(&self) -> f64;
    fn curve(&self) -> Curve;
}

pub(super) fn validate_times(
    keys: &[impl Key],
    path: &str,
    duration: f64,
) -> Result<(), SceneError> {
    if keys.is_empty() {
        return Err(SceneError::new(
            "EMPTY_TRACK",
            path,
            "provide at least one keyframe",
        ));
    }
    let mut previous = None;
    for (i, key) in keys.iter().enumerate() {
        let t = key.time();
        if !(0.0..=duration).contains(&t) || previous.is_some_and(|p| t <= p) {
            return Err(SceneError::new(
                "INVALID_TIME",
                format!("{path}[{i}].time_s"),
                "keyframe times must be strictly increasing within the shot, including its endpoint",
            ));
        }
        previous = Some(t);
    }
    Ok(())
}

pub(super) fn bracket<T: Key>(keys: &[T], t: f64) -> (&T, &T, f32) {
    let j = keys.partition_point(|key| key.time() <= t);
    if j == 0 {
        return (&keys[0], &keys[0], 0.);
    }
    let a = &keys[j - 1];
    let Some(b) = keys.get(j) else {
        return (a, a, 0.);
    };
    let u = (t - a.time()) / (b.time() - a.time());
    let k = match a.curve() {
        Curve::Linear => u,
        Curve::Smooth => super::smooth(u),
        Curve::Step => 0.,
    };
    (a, b, k as f32)
}
