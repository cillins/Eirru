use super::smooth;
use glam::{Quat, Vec3, vec3};
use serde::Serialize;
use std::f32::consts::{PI, TAU};

/// Local offsets relative to the neutral stance, measured in metres.
/// The first element in each paired array is on the mannequin's local -X side.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Foot {
    pub forward_m: f32,
    pub lateral_m: f32,
    pub yaw_rad: f32,
    pub lift_m: f32,
    pub pitch_rad: f32,
    pub planted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ik: Option<super::FootIk>,
}

impl Foot {
    /// Rotate the stance about the body's vertical axis, then place the ankle
    /// on its contact track. The input may be in the reference rig's units.
    pub fn ankle(&self, rest: Vec3, units_per_metre: f32) -> Vec3 {
        Quat::from_rotation_y(self.yaw_rad) * rest
            + vec3(self.lateral_m, self.lift_m, self.forward_m) * units_per_metre
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Pose {
    pub feet: [Foot; 2],
    pub pelvis_offset_m: [f32; 3],
    pub pelvis_yaw_rad: f32,
    pub chest_yaw_rad: f32,
    pub arm_swing_rad: [f32; 2],
    pub elbow_flex_rad: [f32; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arm_ik: Option<[super::ArmIk; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<super::Body>,
}

impl Pose {
    pub(super) fn idle(t: f32) -> Self {
        let breath = (TAU * t).sin() * (PI * t).sin();
        Self {
            feet: [Foot {
                planted: true,
                ..Foot::default()
            }; 2],
            chest_yaw_rad: 0.022 * breath,
            arm_swing_rad: [0.022 * breath, -0.022 * breath],
            ..Self::default()
        }
    }

    pub(super) fn turn(t: f32, angle: f32, height: f32) -> Self {
        let mut pose = Self::default();
        let amount = angle.clamp(-1.0, 1.0);
        let wave = (PI * t).sin();
        // Feet turn in succession. Counter-rotate the contact leg relative to
        // the torso so its entire sole stays fixed until the next weight shift.
        let cycles = (angle.abs() / (PI * 0.45)).ceil().max(1.0);
        let cycle = (t * cycles).floor().min(cycles - 1.0);
        let first = usize::from(angle > 0.0);
        for (i, foot) in pose.feet.iter_mut().enumerate() {
            let phase = (2.0 * (t * cycles - cycle) - (i ^ first) as f32).clamp(0.0, 1.0);
            let progress = (cycle + smooth(phase as f64) as f32) / cycles;
            foot.yaw_rad = angle * (progress - smooth(t as f64) as f32);
            foot.planted = phase == 0.0 || phase == 1.0 || angle == 0.0;
            if !foot.planted {
                foot.lift_m = (PI * phase).sin().powi(2) * height * 0.025 * amount.abs();
            }
        }
        pose.chest_yaw_rad = 0.14 * amount * wave;
        pose.pelvis_offset_m = [0.0, -0.012 * height * wave.abs() * amount.abs(), 0.0];
        pose.arm_swing_rad = [-0.16 * wave * amount, 0.16 * wave * amount];
        pose.limit_reach(height);
        pose
    }

    /// Canonical flat-foot blocking track used by the 0.2/0.3 interchange format.
    pub(super) fn walk_controls(
        distance: f32,
        total: f32,
        height: f32,
        turn: f32,
        turned: f32,
    ) -> Self {
        // Partition the path into half strides. Every stance foot is anchored
        // to an absolute distance along the path until its next swing starts.
        let steps = (total / (height * 0.365)).ceil().max(1.0);
        let step = total / steps;
        let q = (distance / step).clamp(0.0, steps);
        let k = (q + 0.5).floor().min(steps);
        let phase = if k == 0.0 {
            2.0 * q
        } else if k == steps {
            2.0 * (q - k) + 1.0
        } else {
            q - k + 0.5
        };
        let u = ((phase - 0.06) / 0.88).clamp(0.0, 1.0);
        let weight = smooth(f64::from(u)) as f32;
        let swing_start = (k - 1.0).max(0.0);
        let swing_end = (k + 1.0).min(steps);
        let stance = k as usize % 2;
        let swing = 1 - stance;
        let mut pose = Self::default();
        pose.feet[stance] = Foot {
            forward_m: k * step - distance,
            planted: true,
            ..Foot::default()
        };
        let rise = (PI * u).sin().max(0.0);
        let stride_scale = (step / (0.30 * height)).min(1.0);
        let amplitude = if k == 0.0 || k == steps { 0.64 } else { 1.0 };
        let lift = rise * rise * stride_scale * amplitude;
        pose.feet[swing] = Foot {
            forward_m: (swing_start + (swing_end - swing_start) * weight) * step - distance,
            lift_m: 0.060 * height * lift,
            pitch_rad: 0.34 * lift * (TAU * u).sin(),
            planted: u == 0.0 || u == 1.0,
            ..Foot::default()
        };
        let envelope = (smooth(f64::from(q.min(steps - q) * 2.0)) as f32) * stride_scale;
        let sway = -(PI * q).cos() * height * 0.014 * envelope;
        for (i, foot) in pose.feet.iter_mut().enumerate() {
            // Positive rotation around X brings a hanging arm toward -Z.
            pose.arm_swing_rad[i] = (foot.forward_m / (height * 0.18)).clamp(-1.0, 1.0) * 0.41;
            pose.elbow_flex_rad[i] = (0.18 * envelope - 0.33 * pose.arm_swing_rad[i]).max(0.0);
            // While turning into the path, the first contact of each foot
            // retains the original heading. Its next contact faces along travel.
            let step_turn = if i == stance && k == 0.0 {
                0.0
            } else if i == swing && swing_start == 0.0 {
                weight
            } else {
                1.0
            };
            foot.yaw_rad = turn * (step_turn - turned);
            let (s, c) = (turn * (1.0 - turned)).sin_cos();
            foot.lateral_m = s * foot.forward_m;
            foot.forward_m *= c;
        }
        pose.pelvis_offset_m = [sway, -height * 0.008 * envelope, 0.0];
        pose.pelvis_yaw_rad = -(PI * q).sin() * 0.07 * envelope;
        pose.chest_yaw_rad = -1.55 * pose.pelvis_yaw_rad;
        pose.limit_reach(height);
        pose
    }

    // Lower the pelvis just enough to respect both leg lengths. Use the same
    // hip and ankle landmarks as the mesh's two-bone solver.
    fn limit_reach(&mut self, height: f32) {
        let scale = height / 1.8;
        let pelvis = Quat::from_rotation_y(self.pelvis_yaw_rad);
        for (i, foot) in self.feet.iter().enumerate() {
            let side = if i == 0 { -1.0 } else { 1.0 };
            let hip = pelvis * vec3(0.087 * side, 0.948, -0.005) * scale
                + Vec3::X * self.pelvis_offset_m[0];
            let ankle = foot.ankle(vec3(0.121 * side, 0.092, -0.009) * scale, 1.0);
            let d = hip - ankle;
            let max_y = ((0.858 * scale).powi(2) - d.x * d.x - d.z * d.z)
                .max(0.0)
                .sqrt();
            self.pelvis_offset_m[1] = self.pelvis_offset_m[1].min(max_y - d.y);
        }
    }
}
