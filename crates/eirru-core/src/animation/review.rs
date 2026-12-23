//! Geometric checks for a continuous shot. Camera-wall crossings use the
//! relative motion of both endpoints, not only two independent point tests.
use super::{Animation, Grounding};
use crate::{Object, SceneError};
use glam::{Quat, Vec3};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Default, Serialize)]
pub struct Framing {
    pub in_frame_count: u32,
    pub first_outside_frame: Option<u32>,
    pub min_height_px: Option<f32>,
    pub max_height_px: Option<f32>,
}

/// One record per blocker and check, not one copy of an error for every frame.
#[derive(Debug, Serialize)]
pub struct Warning {
    pub code: &'static str,
    pub target: String,
    pub by: Option<String>,
    pub first_frame: u32,
    pub first_time_s: f64,
    pub affected_frames: u32,
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub frame_count: u32,
    pub camera_subject: Option<String>,
    pub all_landmarks_in_frame: bool,
    pub framing: BTreeMap<String, Framing>,
    pub warnings: Vec<Warning>,
    pub grounding: BTreeMap<String, Grounding>,
}

/// Slab test for a segment in the local coordinates of an axis-aligned box.
/// A contact exactly on a face also counts as a hit.
fn intersects(a: Vec3, b: Vec3, half: Vec3) -> bool {
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for axis in 0..3 {
        let d = b[axis] - a[axis];
        if d == 0.0 {
            if a[axis].abs() > half[axis] {
                return false;
            }
        } else {
            let left = (-half[axis] - a[axis]) / d;
            let right = (half[axis] - a[axis]) / d;
            lo = lo.max(left.min(right));
            hi = hi.min(left.max(right));
            if lo > hi {
                return false;
            }
        }
    }
    true
}

impl Animation {
    /// Geometric warnings are advisory. A deliberate reveal or exit from
    /// frame must not cause the renderer to discard the user's chosen shot.
    pub fn review(&self) -> Result<Review, SceneError> {
        let mut framing: BTreeMap<String, Framing> = BTreeMap::new();
        let mut warnings = BTreeMap::new();
        let mut grounding = BTreeMap::new();
        let subject = self.subject.map(|i| self.base.target_name(i));
        let mut previous = None;
        for frame in 0..self.frame_count() {
            let sample = self.sample_frame(frame)?;
            let scene = sample.scene;
            self.measure_grounding(&scene, &mut grounding);
            let mut warn = |code: &'static str, target: &str, by: Option<&str>| {
                let key = (code, target.to_owned(), by.map(str::to_owned));
                warnings
                    .entry(key)
                    .or_insert_with(|| Warning {
                        code,
                        target: target.to_owned(),
                        by: by.map(str::to_owned),
                        first_frame: frame,
                        first_time_s: sample.time_s,
                        affected_frames: 0,
                    })
                    .affected_frames += 1;
            };
            for actor in scene.projections() {
                let entry = framing.entry(actor.id.to_owned()).or_default();
                if actor.in_frame {
                    entry.in_frame_count += 1;
                } else {
                    entry.first_outside_frame.get_or_insert(frame);
                    warn("OUT_OF_FRAME", actor.id, None);
                }
                if let Some(height) = actor.height_px {
                    entry.min_height_px =
                        Some(entry.min_height_px.map_or(height, |v| v.min(height)));
                    entry.max_height_px =
                        Some(entry.max_height_px.map_or(height, |v| v.max(height)));
                }
            }
            let eye = Vec3::from(scene.camera.eye);
            let previous_eye = previous.unwrap_or(eye);
            let rays = self.subject.map(|i| {
                let actor = &scene.objects[i];
                let origin = scene.pivot(i);
                match actor {
                    Object::Mannequin {
                        height, forward, ..
                    } => {
                        let yaw = Quat::from_rotation_y(forward[0].atan2(forward[2]));
                        let pose = scene.motion(i).and_then(|m| m.render_pose());
                        let shift =
                            pose.map_or(Vec3::ZERO, |p| yaw * Vec3::from(p.pelvis_offset_m));
                        let crown = pose.map_or(Vec3::Y * *height, |p| {
                            let rig = super::Rig::new(p, *height);
                            yaw * (rig.crown() / rig.scale)
                        });
                        [
                            origin + Vec3::Y * (*height * 0.05),
                            origin + shift + Vec3::Y * (*height * 0.55),
                            origin + crown - Vec3::Y * (*height * 0.05),
                        ]
                    }
                    Object::Box { .. } => [origin; 3],
                    Object::Car { size, .. } => [origin + Vec3::Y * (size[1] * 0.5); 3],
                }
            });
            for (index, object) in scene.objects.iter().enumerate() {
                let (half, rotation, offset) = match object {
                    Object::Box { size, yaw_deg, .. } => (
                        Vec3::from(*size) * 0.5,
                        Quat::from_rotation_y(-yaw_deg.unwrap_or_default().to_radians()),
                        Vec3::ZERO,
                    ),
                    Object::Car { size, forward, .. } => (
                        Vec3::from(*size) * 0.5,
                        Quat::from_rotation_y(-forward[0].atan2(forward[2])),
                        Vec3::Y * (size[1] * 0.5),
                    ),
                    Object::Mannequin { .. } => continue,
                };
                let center = object.origin() + offset;
                let from = if frame > 0 && scene.motion(index).is_some() {
                    self.position(
                        scene.controller(index),
                        (frame - 1) as f64 / self.fps() as f64,
                    ) + (object.origin() - scene.pivot(index))
                        + offset
                } else {
                    center
                };
                let local_eye = rotation * (eye - center);
                if intersects(rotation * (previous_eye - from), local_eye, half) {
                    warn("CAMERA_INTERSECTION", "camera", Some(object.id()));
                }
                if let (Some(points), Some(id)) = (rays, subject)
                    && Some(scene.controller(index)) != self.subject
                    && points
                        .iter()
                        .any(|&p| intersects(local_eye, rotation * (p - center), half))
                {
                    warn("POSSIBLE_OCCLUSION", id, Some(object.id()));
                }
            }
            previous = Some(eye);
        }
        Ok(Review {
            frame_count: self.frame_count(),
            camera_subject: subject.map(str::to_owned),
            all_landmarks_in_frame: framing.values().all(|f| f.first_outside_frame.is_none()),
            framing,
            grounding,
            warnings: warnings.into_values().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segment_hits_thin_wall_between_two_clear_endpoints() {
        let wall = Vec3::new(2., 2., 0.001);
        assert!(intersects(-Vec3::Z, Vec3::Z, wall));
        assert!(intersects(Vec3::ZERO, Vec3::ZERO, wall));
        assert!(!intersects(Vec3::Y * 3., Vec3::Y * 3. + Vec3::Z, wall));
        assert!(!intersects(Vec3::Z, Vec3::Z * 2., wall));
    }
}
