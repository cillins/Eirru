//! Contact-constrained leg IK. A plant is specified in world space, independently
//! of the current frame's root transform. Roll about the planted heel/toe first,
//! solve a common pelvis height, then let the shared rig solve both knees.
use super::support::Floor;
use super::{Animation, Body, Foot, Pose, Rig, leg_centers, rig::sole, smooth};
use crate::Terrain;
use glam::{Quat, Vec3};
use serde::Serialize;
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct FootIk {
    /// Final foot rotation relative to the actor.
    pub rotation_xyzw: [f32; 4],
    /// Support frame, projected pressure point and locked point in world space.
    pub normal: [f32; 3],
    pub surface_m: [f32; 3],
    pub anchor_m: Option<[f32; 3]>,
    /// Point on the shoe relative to the ankle, in the final foot frame.
    pub sole_point_m: [f32; 3],
    pub clearance_m: f32,
    // Distinguish successive plants when the frame rate skips a whole swing.
    #[serde(skip)]
    pub(super) footprint: Vec3,
    pub on_geometry: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Plant {
    pub root: Vec3,
    pub yaw: f32,
    pub inset_m: f32,
}

pub(super) struct Step {
    pub pose: Pose,
    pub plants: [Option<Plant>; 2],
    pub weight: f32,
}

impl Step {
    pub fn standing(pose: Pose, root: Vec3, yaw: f32) -> Self {
        Self {
            pose,
            plants: [Some(Plant {
                root,
                yaw,
                inset_m: 0.,
            }); 2],
            weight: 0.,
        }
    }

    /// Offset only the swinging foot. Once planted the entire footprint
    /// stays locked, including across a cut from a turn to a stationary hold.
    pub(super) fn stagger(&mut self, offsets: [f32; 2]) {
        for (i, amount) in offsets.into_iter().enumerate() {
            if amount == 0. {
                continue;
            }
            let distance = [-1., 1.][i] * amount;
            if let Some(lock) = &mut self.plants[i] {
                lock.root += Quat::from_rotation_y(lock.yaw) * Vec3::Z * distance;
            } else {
                let foot = &mut self.pose.feet[i];
                let d = Quat::from_rotation_y(foot.yaw_rad) * Vec3::Z * distance;
                foot.lateral_m += d.x;
                foot.forward_m += d.z;
            }
        }
    }

    /// Shift onto one supporting leg before turning the other foot. Each pivot
    /// has double support on entry and exit, also between successive pivots.
    pub fn turn(
        root: Vec3,
        start: f32,
        delta: f32,
        t: f32,
        height: f32,
        duration: f32,
        stagger: [f32; 2],
    ) -> Self {
        let count = (delta.abs() / (PI * 0.51)).ceil().max(1.);
        let phase = t * count;
        let cycle = phase.floor().min(count - 1.);
        let lead = usize::from(delta > 0.);
        let yaw = start + delta * smooth(t as f64) as f32;
        let scale = height / 1.8;
        let mut step = Self::standing(Pose::idle(0.), root, start);
        let shift = (stagger[1] - stagger[0]).abs() / (height * 0.1);
        let energy = (delta.abs().max(shift) / count).min(1.) * (duration / count / 0.72).min(1.);
        let wave = (PI * t).sin();
        let support = (2. * PI * phase).sin() * if lead == 0 { 1. } else { -1. };
        // Settle the weight transfer at both ends. The gaze anticipates
        // the shoulders while the hips wait for the receiving leg.
        let envelope = smooth((t * 8.) as f64) as f32 * smooth(((1. - t) * 8.) as f64) as f32;
        let weight = wave * energy * envelope;
        step.weight = weight;
        let pose = &mut step.pose;
        let lean = support * energy * envelope;
        pose.pelvis_offset_m = [
            0.056 * lean * scale,
            -(0.011 * weight + 0.009 * lean * lean) * scale,
            0.,
        ];
        pose.pelvis_yaw_rad = -0.047 * delta.signum() * weight;
        pose.chest_yaw_rad = 0.128 * delta.signum() * weight;
        pose.arm_swing_rad =
            [-1., 1.].map(|v| v * (0.085 * delta.signum() * weight + 0.053 * lean));
        pose.elbow_flex_rad = [0.105 * weight; 2];
        pose.body = Some(Body {
            pelvis_roll_rad: 0.033 * lean,
            chest_roll_rad: -0.022 * lean,
            chest_pitch_rad: 0.020 * weight,
            gaze_yaw_rad: 0.275 * delta.signum() * (1.35 - 0.7 * t) * weight,
            arm_inset_rad: [0.066 * weight; 2],
        });
        let mut offsets = [0.; 2];
        for (i, foot) in pose.feet.iter_mut().enumerate() {
            let u = ((2. * (phase - cycle) - (i ^ lead) as f32 - 0.09) / 0.82).clamp(0., 1.);
            let phase = cycle + smooth(u as f64) as f32;
            let progress = phase / count;
            offsets[i] = stagger[0] * (1. - progress) + stagger[1] * progress;
            let angle = start + delta * phase / count;
            foot.yaw_rad = angle - yaw;
            foot.planted = u == 0. || u == 1. || (delta == 0. && shift == 0.);
            if foot.planted {
                step.plants[i] = Some(Plant {
                    root,
                    yaw: angle,
                    inset_m: 0.,
                });
            } else {
                step.plants[i] = None;
                let rise = (PI * u).sin().powi(2) * energy;
                foot.lift_m = 0.036 * rise * scale;
                let outward = Quat::from_rotation_y(foot.yaw_rad)
                    * Vec3::X
                    * [-1., 1.][i]
                    * (0.019 * rise * scale);
                foot.lateral_m = outward.x;
                foot.forward_m = outward.z;
            }
        }
        step.stagger(offsets);
        step
    }
}

pub(super) fn roll(pitch: f32) -> Vec3 {
    let pivot = sole(1., pitch > 0.);
    pivot - Quat::from_rotation_x(pitch) * pivot
}

pub(super) fn soft_max(a: f32, b: f32, width: f32) -> f32 {
    if width <= 0. {
        return a.max(b);
    }
    a.max(b) + (width - (a - b).abs()).max(0.).powi(2) / (4. * width)
}

struct Solver<'a> {
    terrain: Option<&'a Terrain>,
    floor: &'a Floor,
    root: Vec3,
    heading: Quat,
    height: f32,
}

impl Animation {
    pub(super) fn ground_pose(
        &self,
        mut step: Step,
        position: [f32; 3],
        yaw: f32,
        height: f32,
    ) -> Pose {
        let solver = Solver {
            terrain: self.base.terrain(),
            floor: &self.floor,
            root: position.into(),
            heading: Quat::from_rotation_y(yaw),
            height,
        };
        for (i, foot) in step.pose.feet.iter_mut().enumerate() {
            solver.place(foot, step.plants[i], [-1., 1.][i]);
        }
        balance(&mut step.pose, step.weight, height);
        step.pose
    }
}

impl Solver<'_> {
    fn place(&self, foot: &mut Foot, plant: Option<Plant>, side: f32) {
        let scale = self.height / 1.8;
        let rest = leg_centers(side)[2] * scale;
        let pitch = foot.pitch_rad;
        let correction = roll(pitch) * scale;
        let (at, heading) = if let Some(lock) = plant {
            let heading = Quat::from_rotation_y(lock.yaw);
            let stance = rest.with_y(0.) - Vec3::X * (side * lock.inset_m);
            (lock.root + heading * stance, heading)
        } else {
            let heading = self.heading * Quat::from_rotation_y(foot.yaw_rad);
            let moving = self.root + self.heading * foot.ankle(rest, 1.);
            ((moving - heading * correction).with_y(self.root.y), heading)
        };
        let gap = if foot.planted {
            0.
        } else {
            (foot.lift_m - correction.y).max(0.)
        };
        let contact = self
            .floor
            .fit(self.terrain, at, heading, scale, side, pitch);
        let base = contact.basis;
        let ankle = contact.ankle + Vec3::Y * gap;
        let world = base * Quat::from_rotation_x(pitch);
        let local = self.heading.conjugate() * (ankle - self.root);
        let offset = local - Quat::from_rotation_y(foot.yaw_rad) * rest;
        foot.lateral_m = offset.x;
        foot.lift_m = offset.y;
        foot.forward_m = offset.z;
        foot.ik = Some(FootIk {
            rotation_xyzw: (self.heading.conjugate() * world).normalize().to_array(),
            normal: (base * Vec3::Y).to_array(),
            surface_m: contact.support.to_array(),
            anchor_m: foot.planted.then_some(contact.support.to_array()),
            sole_point_m: (world.conjugate() * (contact.support - contact.ankle)).to_array(),
            footprint: at,
            clearance_m: gap,
            on_geometry: contact.on_geometry,
        });
    }
}

pub(super) fn balance(pose: &mut Pose, weight: f32, height: f32) {
    let scale = height / 1.8;
    let mut drop = -pose.pelvis_offset_m[1] / scale;
    let rig = Rig::new(pose, height);
    let shift = rig.shift.with_y(0.);
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        let [h, k, a] = leg_centers(side);
        let hip = Rig::HIPS + rig.pelvis() * (h - Rig::HIPS) + shift;
        let d = hip - pose.feet[i].ankle(a, rig.scale);
        let reach = (h.distance(k) + k.distance(a) - 0.0005).min(0.858) - 0.001 * weight;
        let available = (reach * reach - d.x * d.x - d.z * d.z).max(0.).sqrt();
        drop = soft_max(drop, d.y - available, 0.009 * weight);
    }
    pose.pelvis_offset_m[1] = -drop * scale;
}
