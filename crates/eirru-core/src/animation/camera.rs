use super::{Animation, CameraMode, CameraTrack, smooth};
use crate::{Camera, SceneError, validation::check_camera};
use glam::{Quat, Vec3};
use std::collections::HashMap;

impl CameraTrack {
    pub(super) fn check(
        &self,
        ids: &HashMap<&str, usize>,
        camera: &Camera,
        duration: f64,
    ) -> Result<Option<usize>, SceneError> {
        let error = |field: &str, msg: &str| {
            SceneError::new(
                "INVALID_CAMERA_TRACK",
                format!("timeline.camera.{field}"),
                msg,
            )
        };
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
    pub(super) fn camera_at(&self, t: f64) -> Result<Camera, SceneError> {
        let track = &self.timeline.camera;
        let mut camera = self.base.camera.clone();
        let mut eye = Vec3::from(camera.eye);
        let mut target = Vec3::from(camera.target);
        let u = smooth(t / self.duration_s()) as f32;
        if let Some(index) = self.subject {
            let time = (t - track.lag_s).max(0.0);
            let shift = self.position(index, time) - self.base.pivot(index);
            eye += shift;
            target += shift;
        }
        match track.mode {
            CameraMode::Fixed | CameraMode::Follow => {}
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
