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

/// A JSON decimal or arithmetic such as 13 + 2/24 - 1/24 may be a few
/// floating-point steps beyond a frame boundary. A cut or visibility toggle
/// must take effect on that frame. Keep intentional subframe times intact.
pub(super) fn sync_time(t: &mut f64, fps: u32) {
    let fps = fps as f64;
    let nearest = (*t * fps).round() / fps;
    if (*t - nearest).abs() <= 4. * f64::EPSILON * t.abs() {
        *t = nearest;
    }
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
