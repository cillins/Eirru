use super::{Action, Animation, Motion, Pose, ResolvedClip, Sample, ik::Step, smooth};
use crate::{Object, SceneError};
use glam::{Vec3, vec3};

fn yaw(forward: [f32; 3]) -> f32 {
    forward[0].atan2(forward[2])
}

fn interpolate(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    if u <= 0.0 {
        a
    } else if u >= 1.0 {
        b
    } else {
        a + (b - a) * u
    }
}

impl ResolvedClip {
    fn at_fraction(&self, fraction: f32) -> Vec3 {
        if self.route.is_empty() || fraction <= 0. || fraction >= 1. {
            return interpolate(self.from.into(), self.to.into(), fraction);
        }
        let distance = self.length_m * fraction;
        let i = self
            .route
            .partition_point(|k| k.0 < distance)
            .clamp(1, self.route.len() - 1);
        let (lo, a) = self.route[i - 1];
        let (hi, b) = self.route[i];
        interpolate(a, b, (distance - lo) / (hi - lo))
    }
}

impl Animation {
    fn latest(&self, index: usize, t: f64) -> Option<&ResolvedClip> {
        let track = self.tracks.get(&index)?;
        let count = track.partition_point(|&i| self.resolved[i].start_s <= t);
        Some(&self.resolved[track[count.checked_sub(1)?]])
    }

    pub(super) fn position(&self, index: usize, t: f64) -> Vec3 {
        if let Some(at) = self.transforms.position(self, index, t) {
            return at;
        }
        let Some(clip) = self.latest(index, t) else {
            return self.base.pivot(index);
        };
        clip.at_fraction(clip.travel(t).0)
    }

    pub(super) fn direct_motion(&self, index: usize, t: f64) -> Motion {
        let object = &self.base.objects[index];
        let mut motion = Motion {
            id: self.base.target_name(index).to_owned(),
            clip: None,
            action: Action::Stop,
            position: self.base.pivot(index).to_array(),
            forward: object.forward().map(|f| f.to_array()),
            travel_m: 0.0,
            speed_m_s: 0.0,
            pose: None,
            performed: None,
            wheel_angle_rad: None,
            transform: None,
        };
        let mut performance = None;
        let mut stagger = 0.;
        if let Some(c) = self.latest(index, t) {
            stagger = c.stagger_m.unwrap_or(0.);
            let (p, speed) = c.travel(t);
            let moved = p * c.length_m;
            let progress = ((t - c.start_s) / c.duration()).clamp(0.0, 1.0);
            motion.position = c.at_fraction(p).to_array();
            motion.travel_m = c.offset_m + moved;
            motion.forward = c.to_forward;
            if t < c.end_s {
                motion.clip = Some(c.id.clone());
                motion.action = c.action;
                motion.speed_m_s = speed;
                if let Object::Mannequin { height, .. } = object {
                    let start = yaw(c.from_forward.unwrap());
                    let delta = yaw(c.to_forward.unwrap()) - start;
                    let shortest = delta.sin().atan2(delta.cos());
                    let amount = if c.action == Action::Walk {
                        smooth((t - c.start_s) / c.duration().min(0.20))
                    } else {
                        smooth(progress)
                    };
                    let angle = start + shortest * amount as f32;
                    motion.forward = Some(vec3(angle.sin(), 0.0, angle.cos()).to_array());
                    motion.pose = match c.action {
                        Action::Walk => {
                            performance = Some(Step::walk(
                                moved,
                                c,
                                *height,
                                shortest,
                                amount as f32,
                                motion.position.into(),
                                self.base.terrain(),
                            ));
                            Some(Pose::walk_controls(
                                moved,
                                c.length_m,
                                *height,
                                shortest,
                                amount as f32,
                            ))
                        }
                        Action::Shuffle => {
                            let step =
                                Step::shuffle(moved, c, *height, angle, motion.position.into());
                            let controls = step.pose.clone();
                            performance = Some(step);
                            Some(controls)
                        }
                        Action::Turn => {
                            performance = Some(Step::turn(
                                motion.position.into(),
                                start,
                                shortest,
                                progress as f32,
                                *height,
                                c.duration() as f32,
                                [c.from_stagger_m, stagger],
                            ));
                            Some(Pose::turn(progress as f32, shortest, *height))
                        }
                        Action::Idle => Some(Pose::idle(progress as f32)),
                        _ => None,
                    };
                }
            }
        }
        if let Object::Mannequin { height, .. } = object {
            let angle = yaw(motion.forward.unwrap());
            let step = performance.unwrap_or_else(|| {
                let mut step = Step::standing(
                    motion.pose.clone().unwrap_or_else(|| Pose::idle(0.)),
                    motion.position.into(),
                    angle,
                );
                step.stagger([stagger; 2]);
                step
            });
            motion.performed = Some(self.ground_pose(step, motion.position, angle, *height));
        }
        if let Object::Car { size, .. } = object {
            // A local +Z roll around +X. The procedural tyre radius scales with height.
            motion.wheel_angle_rad = Some(motion.travel_m / (size[1] * super::TIRE_RADIUS_RATIO));
        }
        motion
    }

    pub(super) fn at(&self, t: f64, frame: Option<u32>) -> Result<Sample, SceneError> {
        let mut scene = self.base.clone();
        scene.camera = self.camera_at(t)?;
        for &index in self.tracks.keys() {
            let motion = self.motion_at(index, t);
            if !scene.translate(index, motion.position) {
                match &mut scene.objects[index] {
                    Object::Box { center, .. } => *center = motion.position,
                    Object::Mannequin { feet, forward, .. } => {
                        *feet = motion.position;
                        *forward = motion.forward.unwrap();
                    }
                    Object::Car { ground, .. } => *ground = motion.position,
                }
            }
            scene.motions.insert(index, motion);
        }
        let rigs = self.transforms.apply(self, &mut scene, t)?;
        if let (Some(duel), Some(pair)) = (self.duel(), self.pair) {
            duel.apply(&mut scene, pair, t, self.duration_s())?;
        }
        Ok(Sample {
            scene,
            rigs,
            frame,
            time_s: t,
        })
    }
}
