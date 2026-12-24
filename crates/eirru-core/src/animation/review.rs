//! Geometric checks for a continuous shot. Camera-wall crossings use the
//! relative motion of both endpoints, not only two independent point tests.
use super::{Animation, FramingReview, FramingWarning, Grounding};
use crate::{Appearance, Object, SceneError};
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
    pub framing_warnings: Vec<FramingWarning>,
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
        self.review_with(self.base.render_appearance())
    }

    pub fn review_with(&self, level: Appearance) -> Result<Review, SceneError> {
        let mut crops = FramingReview::default();
        let mut framing: BTreeMap<String, Framing> = BTreeMap::new();
        let mut warnings = BTreeMap::new();
        let mut grounding = BTreeMap::new();
        let subject = self.subject.map(|i| self.base.target_name(i));
        let vehicle = self
            .transforms
            .rigs
            .iter()
            .find(|r| Some(r.description.target.as_str()) == subject);
        let mut previous_local = vec![None; self.base.objects.len()];
        let mut previous_time = 0.;
        for frame in 0..self.frame_count() {
            let sample = self.sample_frame(frame)?;
            crops.observe(self, &sample, level, None);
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
            for rig in &sample.rigs {
                if let Some(rider) = &rig.rider {
                    for (errors, code) in [
                        (rider.hand_error_m, "RIG_HAND_OUT_OF_REACH"),
                        (rider.foot_error_m, "RIG_FOOT_OUT_OF_REACH"),
                    ] {
                        if errors.iter().any(|&error| error > 0.005) {
                            warn(code, &rig.target, None);
                        }
                    }
                }
            }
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
            // A hard cut never traverses the wall between the two cameras.
            if frame > 0 && self.camera_jump((frame - 1) as f64 / self.fps() as f64, sample.time_s)
            {
                previous_local.fill(None);
            }
            let rays = self.subject.filter(|&i| scene.visible(i)).map(|i| {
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
                    Object::Box { .. } if vehicle.is_some() => {
                        // A vehicle's origin touches the road. Aim at its body,
                        // keeping the tyre contact plane out of this ray test.
                        let point = origin + scene.orientation(i) * Vec3::Y * 0.65;
                        [point; 3]
                    }
                    Object::Box { .. } => [origin; 3],
                    Object::Car { size, .. } => {
                        [origin + scene.orientation(i) * Vec3::Y * (size[1] * 0.5); 3]
                    }
                }
            });
            for (index, object) in scene.objects.iter().enumerate() {
                if !scene.visible(index) {
                    previous_local[index] = None;
                    continue;
                }
                let (size, offset) = match object {
                    Object::Box { size, .. } => (*size, Vec3::ZERO),
                    Object::Car { size, .. } => (*size, Vec3::Y * (size[1] * 0.5)),
                    Object::Mannequin { .. } => continue,
                };
                let half = Vec3::from(size) * 0.5;
                let orientation = scene.orientation(index);
                let center = object.origin() + orientation * offset;
                let rotation = orientation.conjugate();
                let local_eye = rotation * (eye - center);
                // Store the prior eye in box-local units. This also handles
                // off-centre hinges, inherited motion and a change of scale.
                let relative = local_eye / half;
                if scene
                    .transform(index)
                    .is_some_and(|p| p.last_jump_s > previous_time)
                {
                    previous_local[index] = None;
                }
                // Rotating a local coordinate frame by 180 degrees can make
                // a distant stationary eye appear to cross the object. First
                // bound the relative sweep in world axes, independent of spin.
                let now = (relative, eye - center, half.length());
                let (from, old_delta, old_radius) =
                    previous_local[index].replace(now).unwrap_or(now);
                let radius = Vec3::splat(half.length().max(old_radius));
                let mesh = scene.mesh(index);
                if intersects(old_delta, eye - center, radius)
                    && intersects(from, relative, Vec3::ONE)
                    && mesh.is_none_or(|m| m.intersects(from * 0.5, relative * 0.5))
                {
                    warn("CAMERA_INTERSECTION", "camera", Some(object.id()));
                }
                if let (Some(points), Some(id)) = (rays, subject)
                    && Some(scene.controller(index)) != self.subject
                    && !vehicle.is_some_and(|r| r.slots.contains(&scene.controller(index)))
                    && points.iter().any(|&p| {
                        let target = rotation * (p - center);
                        intersects(local_eye, target, half)
                            && mesh
                                .is_none_or(|m| m.intersects(relative * 0.5, target / half * 0.5))
                    })
                {
                    warn("POSSIBLE_OCCLUSION", id, Some(object.id()));
                }
            }
            previous_time = sample.time_s;
        }
        Ok(Review {
            frame_count: self.frame_count(),
            camera_subject: subject.map(str::to_owned),
            all_landmarks_in_frame: framing.values().all(|f| f.first_outside_frame.is_none()),
            framing,
            framing_warnings: crops.finish(),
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
