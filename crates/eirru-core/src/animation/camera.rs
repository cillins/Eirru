use super::keyframe::{self, Curve, Key};
use super::{Animation, CameraMode, CameraTrack, smooth};
use crate::{Camera, SceneError, validation::check_camera};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CameraKey {
    pub(super) time_s: f64,
    eye: [f32; 3],
    target: [f32; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    up: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fov_y_deg: Option<f32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) cut: bool,
    #[serde(default, skip_serializing_if = "Curve::is_linear")]
    interpolation: Curve,
}
impl Key for CameraKey {
    fn time(&self) -> f64 {
        self.time_s
    }
    fn curve(&self) -> Curve {
        self.interpolation
    }
}
impl CameraKey {
    fn camera(&self, base: &Camera) -> Camera {
        Camera {
            eye: self.eye,
            target: self.target,
            up: self.up.unwrap_or(base.up),
            fov_y_deg: self.fov_y_deg.unwrap_or(base.fov_y_deg),
            near: base.near,
            far: base.far,
        }
    }
}

impl CameraTrack {
    pub(super) fn cuts(&self) -> impl Iterator<Item = f64> + '_ {
        self.keys
            .windows(2)
            .filter(|p| p[1].cut || matches!(p[0].interpolation, Curve::Step))
            .map(|p| p[1].time_s)
    }
    pub(super) fn check(
        &self,
        ids: &HashMap<&str, usize>,
        camera: &Camera,
        duration: f64,
        aspect: f32,
    ) -> Result<Option<usize>, SceneError> {
        let error = |field: &str, msg: &str| {
            SceneError::new(
                "INVALID_CAMERA_TRACK",
                format!("timeline.camera.{field}"),
                msg,
            )
        };
        if self.mode == CameraMode::Keyframes {
            keyframe::validate_times(&self.keys, "timeline.camera.keys", duration)?;
            for (i, k) in self.keys.iter().enumerate() {
                check_camera(&k.camera(camera), aspect).map_err(|mut e| {
                    e.path = e
                        .path
                        .replacen("camera", &format!("timeline.camera.keys[{i}]"), 1);
                    e
                })?;
            }
        } else if !self.keys.is_empty() {
            return Err(error("keys", "camera keys require mode keyframes"));
        }
        let subject = self
            .subject
            .as_ref()
            .map(|id| {
                ids.get(id.as_str())
                    .copied()
                    .ok_or_else(|| error("subject", "unknown camera subject"))
            })
            .transpose()?;
        if self.mode == CameraMode::Follow && subject.is_none() {
            return Err(error("subject", "follow requires a subject"));
        }
        if subject.is_some() && !matches!(self.mode, CameraMode::Follow | CameraMode::Orbit) {
            return Err(error(
                "subject",
                "only follow or orbit may specify a subject",
            ));
        }
        if !(0.0..duration).contains(&self.lag_s)
            || (self.lag_s != 0.0 && self.mode != CameraMode::Follow)
        {
            return Err(error(
                "lag_s",
                "follow lag must be nonnegative and shorter than the shot",
            ));
        }
        if self.mode == CameraMode::Dolly {
            let length = Vec3::from(camera.target).distance(Vec3::from(camera.eye));
            if !self
                .distance_m
                .is_some_and(|v| v.is_finite() && v != 0.0 && v < length)
            {
                return Err(error(
                    "distance_m",
                    "dolly needs nonzero travel that stays before the target",
                ));
            }
        } else if self.distance_m.is_some() {
            return Err(error("distance_m", "distance_m is only for dolly"));
        }
        if self.mode == CameraMode::Orbit {
            if !self
                .degrees
                .is_some_and(|v| v.is_finite() && v != 0.0 && v.abs() <= 1440.0)
            {
                return Err(error(
                    "degrees",
                    "orbit requires a nonzero sweep within ±1440 degrees",
                ));
            }
        } else if self.degrees.is_some() {
            return Err(error("degrees", "degrees is only for orbit"));
        }
        Ok(subject)
    }
}

impl Animation {
    pub(super) fn camera_jump(&self, from: f64, to: f64) -> bool {
        let keys = &self.timeline.camera.keys;
        let first = keys.partition_point(|k| k.time_s <= from);
        let end = keys.partition_point(|k| k.time_s <= to);
        (first..end)
            .any(|i| keys[i].cut || (i > 0 && matches!(keys[i - 1].interpolation, Curve::Step)))
    }
    /// Sample the validated camera without rebuilding all geometry.
    pub fn frame_camera(&self, frame: u32) -> Option<Camera> {
        if frame >= self.frame_count() {
            return None;
        }
        self.camera_at(f64::from(frame) / f64::from(self.fps()))
            .ok()
    }

    pub(super) fn camera_at(&self, t: f64) -> Result<Camera, SceneError> {
        let track = &self.timeline.camera;
        let mut camera = self.base.camera.clone();
        let mut eye = Vec3::from(camera.eye);
        let mut target = Vec3::from(camera.target);
        let u = smooth(t / self.duration_s()) as f32;
        if let Some(index) = self.subject {
            let time = (t - track.lag_s).max(0.0);
            let shift = self.position(index, time) - self.position(index, 0.);
            eye += shift;
            target += shift;
        }
        match track.mode {
            CameraMode::Fixed | CameraMode::Follow => {}
            CameraMode::Keyframes => {
                let (a, b, amount) = keyframe::bracket(&track.keys, t);
                let k = if b.cut { 0. } else { amount };
                let first = a.camera(&camera);
                let last = b.camera(&camera);
                eye = Vec3::from(first.eye).lerp(last.eye.into(), k);
                target = Vec3::from(first.target).lerp(last.target.into(), k);
                camera.up = Vec3::from(first.up).lerp(last.up.into(), k).to_array();
                camera.fov_y_deg = first.fov_y_deg * (1. - k) + last.fov_y_deg * k;
            }
            CameraMode::Dolly => {
                eye += (target - eye).normalize() * (u * track.distance_m.unwrap());
            }
            CameraMode::Orbit => {
                let rotation = Quat::from_rotation_y(u * track.degrees.unwrap().to_radians());
                eye = target + rotation * (eye - target);
                camera.up = (rotation * Vec3::from(camera.up)).to_array();
            }
        }
        camera.eye = eye.to_array();
        camera.target = target.to_array();
        let out = &self.base.output;
        check_camera(&camera, out.width as f32 / out.height as f32).map_err(|mut e| {
            e.message = format!("at {t:.6} s: {}", e.message);
            e
        })?;
        Ok(camera)
    }
}
