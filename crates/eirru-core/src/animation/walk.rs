//! Distance-driven, seekable walking along a scheduled path. Each step
//! has a fixed footprint. Both feet carry weight between heel strike and toe-off.
use super::{
    Body, Foot, Pose, ResolvedClip,
    ik::{Plant, Step, roll, soft_max},
    rig::sole,
};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

pub const WALK_MODEL: &str = "grounded-v2";

// Fractions of one step. Contact starts before the trailing toe lifts.
const LANDING: f32 = 0.536;
const HEEL_ROLL: f32 = 0.238;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

struct Stride {
    // Phase is distance in alternating steps. Lengths here use a 1.8 m rig.
    q: f32,
    count: i32,
    step: f32,
    scale: f32,
    amplitude: f32,
    turn: f32,
    turned: f32,
    uphill: f32,
    downhill: f32,
}

impl Stride {
    fn anchor(&self, index: usize) -> i32 {
        let latest = (self.q + (1. - LANDING)).floor() as i32;
        latest - (latest - index as i32).rem_euclid(2)
    }

    fn inset(&self, k: i32) -> f32 {
        if k == 0 || k == self.count {
            0.
        } else {
            0.057 * self.amplitude
        }
    }

    fn footprint(&self, k: i32, side: f32) -> Vec3 {
        // Start and finish in the bind stance. In transit the ankles pass
        // closer to the midline, narrowing the base of support.
        let inset = self.inset(k);
        vec3(-side * inset, 0., (k as f32 - self.q) * self.step)
    }

    fn foot(&self, index: usize) -> Foot {
        let side = [-1., 1.][index];
        let k = self.anchor(index);
        let r = self.q - k as f32;
        let first = k < 0;
        let closing = k + 1 == self.count;
        // Limit the distance the hips travel past a footprint. On longer
        // steps release the rear toe earlier to keep a bent recovery knee.
        let off = if closing {
            0.609
        } else {
            0.641_f32.min(0.475 / self.step)
        };
        let rise = if closing { 0.22 } else { 0.265 } - 0.155 * self.uphill;
        // The closing foot travels only half a stride. Retain enough heel
        // rise to recover from a longer final step without locking the knee.
        let push = self.amplitude
            * (1. + self.uphill * 0.085 - self.downhill * 0.22)
            * if closing {
                0.42 + 0.60 * (self.step - 0.68).max(0.)
            } else {
                0.565
            };
        let departure = Quat::from_rotation_y(if k == 0 { -self.turn } else { 0. });
        let strike = -0.235 * self.amplitude;
        let planted = !first && (r <= off || k == self.count);
        let (offset, pitch, heading) = if planted {
            let pitch = if k > 0 && r < 0. {
                strike
                    * (1. - (r + (1. - LANDING)) / HEEL_ROLL)
                        .clamp(0., 1.)
                        .powi(2)
            } else if k < self.count {
                push * ((r - rise) / (off - rise)).clamp(0., 1.).powi(2)
            } else {
                0.
            };
            (
                self.footprint(k, side) + departure * roll(pitch),
                pitch,
                f32::from(k > 0),
            )
        } else {
            // Half swings at entry and exit share the very same ground
            // anchors as the rest pose. Full swings go from k to k + 2.
            let from = k.max(0);
            let to = (k + 2).min(self.count);
            let start = if first { 1. } else { off };
            let end = if closing { 1. } else { 1. + LANDING };
            let u = ((r - start) / (end - start)).clamp(0., 1.);
            // Anticipate the first step and ease the feet together at rest.
            // Preserve the slope at both roll transitions.
            let u = if first {
                u + 0.47 * u * (1. - u).powi(2)
            } else if closing {
                u - 0.47 * u.powi(2) * (1. - u)
            } else {
                u
            };
            let weight = ease(u);
            let bump = (4. * u * (1. - u)).powi(2);
            // Match the linear and angular velocities of both pivots with
            // Hermite tangents. The heel starts rolling at first contact.
            let p0 = if first { 0. } else { push };
            let p1 = if closing { 0. } else { strike };
            let tangent = 2. * p0 * (end - start) / (off - rise) * u * (1. - u).powi(2);
            let settle = (2. * p1 / HEEL_ROLL) * (end - start) * u.powi(2) * (1. - u);
            let pitch = p0
                + (p1 - p0) * weight
                + tangent
                + settle * u.powi(8)
                + self.amplitude
                    * bump
                    * if first {
                        0.22
                    } else if closing {
                        -0.09
                    } else {
                        -0.17
                    };
            let ankle = -(Quat::from_rotation_x(p0) * sole(side, true));
            let a = self.footprint(from, side) + departure * roll(p0);
            let b = self.footprint(to, side) + roll(p1);
            let mut offset = a.lerp(b, weight) + departure * Vec3::X.cross(ankle) * tangent;
            let heel = -(Quat::from_rotation_x(p1) * sole(side, false));
            offset += Vec3::X.cross(heel) * settle;
            if !first && !closing {
                offset.z += self.step * bump * (0.115 - 0.145 * ease((u - 0.36) / 0.54));
            }
            let clearance = if first {
                0.052 - 0.039 * ease(u)
            } else if closing {
                0.015
            } else {
                0.030 - 0.071 * ease((u - 0.27) / 0.50)
            };
            offset.y += self.amplitude * clearance * bump;
            offset.y = soft_max(
                offset.y,
                roll(pitch).y + bump * 0.017 * self.amplitude,
                0.011 * bump * self.amplitude,
            );
            offset.x += side * 0.010 * bump * self.amplitude;
            (offset, pitch, if from == 0 { weight } else { 1. })
        };
        // The path is in world space, the rig follows the entry turn, and
        // the initial stance remains fixed until each foot actually departs.
        let yaw = self.turn * (heading - self.turned);
        let path = Quat::from_rotation_y(self.turn * (1. - self.turned));
        let local = path * offset * self.scale;
        Foot {
            forward_m: local.z,
            lateral_m: local.x,
            lift_m: local.y,
            yaw_rad: yaw,
            pitch_rad: pitch,
            planted,
            ik: None,
        }
    }
}

impl Step {
    pub(super) fn walk(
        distance: f32,
        clip: &ResolvedClip,
        height: f32,
        turn: f32,
        turned: f32,
        position: Vec3,
        terrain: Option<&crate::Terrain>,
    ) -> Self {
        let scale = height / 1.8;
        let pace = clip.peak_speed_m_s / height;
        // Shorter, quieter steps at low speed. Pick an integer count once
        // for the clip so that velocity ramps never move a planted foot.
        let from = Vec3::from(clip.from);
        let to = Vec3::from(clip.to);
        let slope = clip
            .route
            .windows(2)
            .map(|pair| {
                let delta = pair[1].1 - pair[0].1;
                delta.normalize_or_zero().y.abs()
            })
            .fold(0., f32::max);
        let target = height * (0.13 + 0.31 * pace).min(0.42) / (1. + 0.65 * slope);
        let count = (clip.length_m / target)
            .round()
            .max((clip.length_m / (height * 0.425)).ceil())
            .max(1.);
        // Root speed follows surface distance. The XZ step plan stays uniform
        // across changes of grade and has fixed endpoints for random seeking.
        let (path, travel) = if clip.route.is_empty() {
            (clip.length_m, distance)
        } else {
            (
                (to - from).with_y(0.).length(),
                (position - from).with_y(0.).length(),
            )
        };
        let step = path / count;
        let q = (travel / step).clamp(0., count);
        let yaw = |k: i32| {
            let dir = if k == 0 {
                clip.from_forward
            } else {
                clip.to_forward
            }
            .unwrap();
            dir[0].atan2(dir[2])
        };
        if q == 0. || q == count {
            return Self::standing(Pose::idle(0.), position, yaw(q as i32));
        }
        let amplitude = (step / (height * 0.34)).min(1.);
        // Average the grade over the current support interval. Anticipate
        // the incline and the crest instead of snapping to a new plane.
        let (grade, load_grade, uphill) = terrain.map_or((0., 0., 0.), |t| {
            let span = step.max(height * 0.20);
            let d = Vec3::from(clip.to_forward.unwrap()) * span;
            let back = (position.y - t.project(position - d).y) / span;
            let front = (t.project(position + d).y - position.y) / span;
            ((front + back) * 0.5, back.max(-front).max(0.), back)
        });
        let stride = Stride {
            q,
            count: count as i32,
            step: step / scale,
            scale,
            amplitude,
            turn,
            turned,
            uphill: (uphill * 5.).clamp(0., 1.),
            downhill: (-grade * 5.).clamp(0., 1.),
        };
        let weight = ease(q / 0.50) * ease((count - q) / 0.66) * amplitude;
        let effort = weight * (0.36 + 0.80 * pace).min(1.);
        let transfer = ease(q / 0.31) * ease((count - q) / 0.32) * amplitude;
        let phase = PI * q;
        // More of the forward travel happens as weight passes to the new
        // foot. The arms coast through the extremes and lag the shoulder.
        let swing = (phase - 0.17).sin();
        let swing = swing * (0.98 + 0.02 * swing * swing);
        let fore_aft = -0.15 * grade * transfer - 0.0045 * (TAU * q - 0.17).sin() * effort;
        let lateral = -0.034 * (phase - 0.09).cos() * transfer;
        let shoulder_yaw = 0.101 * (phase - 0.16).sin() * effort;
        let side = [-1.0, 1.0];
        let mut pose = Pose {
            arm_ik: None,
            feet: std::array::from_fn(|i| stride.foot(i)),
            pelvis_offset_m: [lateral * scale, 0., fore_aft * scale],
            pelvis_yaw_rad: -0.110 * (phase + 0.08).sin() * weight,
            chest_yaw_rad: shoulder_yaw,
            arm_swing_rad: side
                .map(|s| (0.008 + 0.004 * (TAU * q - 0.60).sin() + s * 0.294 * swing) * effort),
            // The forearm follows the upper arm with a phase lag. Angles
            // are relative to the slightly bent elbow in the bind pose.
            elbow_flex_rad: side.map(|s| (0.128 - s * 0.188 * (phase - 0.58).sin()) * effort),
            body: Some(Body {
                gaze_yaw_rad: shoulder_yaw * 0.16,
                pelvis_roll_rad: -0.046 * (phase + 0.23).cos() * weight,
                chest_roll_rad: 0.028 * (phase - 0.15).cos() * weight,
                chest_pitch_rad: (0.050 + 0.008 * (TAU * q - 0.42).sin()) * effort
                    + 0.26 * grade * weight,
                arm_inset_rad: side.map(|s| (0.082 + 0.030 * s * (phase - 0.22).sin()) * weight),
            }),
        };
        // Bent-knee loading just after contact, a higher pelvis at midstance.
        let load = 0.5 - 0.5 * (TAU * (q - 0.008)).cos();
        let height_change = load_grade * stride.step;
        let slope_phase = q - 0.088 * stride.uphill + 0.052 * stride.downhill;
        let slope_load = height_change
            * (0.36 + 0.25 * (load_grade - 0.14).max(0.) - 0.09 * (TAU * slope_phase).cos());
        let drop = (0.007 + 0.083 * stride.step.powi(2) * load + slope_load) * transfer;
        pose.pelvis_offset_m[1] = -drop * scale;
        let plants = std::array::from_fn(|i| {
            if !pose.feet[i].planted {
                return None;
            }
            let k = stride.anchor(i);
            Some(Plant {
                root: from.lerp(to, k as f32 / count),
                yaw: yaw(k),
                inset_m: stride.inset(k) * scale,
            })
        });
        Self {
            pose,
            plants,
            weight,
        }
    }
}
