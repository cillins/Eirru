//! Lateral footwork. The lead foot opens the stance before the trailing foot
//! closes it. Anchors depend on distance along the clip, not on playback order.
use super::{
    Pose, ResolvedClip,
    ik::{Plant, Step},
    smooth,
};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

impl Step {
    pub(super) fn shuffle(
        distance: f32,
        clip: &ResolvedClip,
        height: f32,
        yaw: f32,
        root: Vec3,
    ) -> Self {
        let scale = height / 1.8;
        let rotation = Quat::from_rotation_y(yaw);
        let from = Vec3::from(clip.from);
        let to = Vec3::from(clip.to);
        let right = rotation * Vec3::X;
        let sign = right.dot(to - from).signum();
        let count = (clip.length_m / (height * 0.46)).ceil().max(1.);
        let phase = (distance / clip.length_m * count).clamp(0., count);
        let k = phase.floor().min(count - 1.);
        let u = phase - k;
        let envelope = smooth((phase.min(count - phase) * 2.) as f64) as f32;
        let mut step = Self::standing(Pose::idle(0.), root, yaw);
        step.weight = envelope;
        let cycle = (TAU * u).sin();
        // Settle into a low, staggered guard, transferring weight to the planted foot.
        step.pose.pelvis_offset_m = [
            -0.036 * sign * cycle * scale * envelope,
            -(0.116 + 0.018 * cycle * cycle) * scale * envelope,
            0.,
        ];
        step.pose.pelvis_yaw_rad = sign * 0.062 * cycle * envelope;
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            let lead = side == sign;
            let swing = ((2. * u - if lead { 0. } else { 1. } - 0.045) / 0.91).clamp(0., 1.);
            let weight = smooth(swing as f64) as f32;
            let anchor = |n: f32| {
                let split = if clip.stagger_m.is_some() || n == 0. || n == count {
                    0.
                } else if lead {
                    0.11
                } else {
                    -0.11
                };
                from.lerp(to, n / count) + rotation * Vec3::Z * split * scale
            };
            let pos = anchor(k).lerp(anchor(k + 1.), weight);
            let offset = rotation.conjugate() * (pos - root);
            let foot = &mut step.pose.feet[i];
            foot.lateral_m = offset.x;
            foot.forward_m = offset.z;
            foot.planted = swing == 0. || swing == 1.;
            if foot.planted {
                step.plants[i] = Some(Plant {
                    root: pos,
                    yaw,
                    inset_m: 0.,
                });
            } else {
                step.plants[i] = None;
                foot.lift_m = 0.057 * scale * (PI * swing).sin().powi(2);
            }
        }
        step.stagger([clip.stagger_m.unwrap_or(0.); 2]);
        step
    }
}
