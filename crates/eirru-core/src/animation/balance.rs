//! Anticipate reach limits on sloping terrain without moving a loaded foot.
//! All distances are measured on the 1.8 m reference rig until final output.
use super::{Animation, Motion, Pose, Rig, leg_centers, smooth};
use crate::Object;
use glam::Vec3;

// Soft targets for the bidirectional envelopes, independent of playback FPS.
const SAMPLE_HZ: f32 = 48.;
const HIP_RATE_M_S: f32 = 0.54;
const KNEE_RATE_RAD_S: f32 = 5.65;

/// Squared leg reach with a given amount of knee flexion. Work in bind
/// metres, exactly like Rig::solve_leg, so the same limits scale with height.
struct Leg {
    hip_to_ankle: Vec3,
    squared: f32,
    twice_product: f32,
}
impl Leg {
    fn new(rig: Rig<'_>, index: usize) -> Self {
        let [h, k, a] = leg_centers([-1., 1.][index]);
        let hip = Rig::HIPS + rig.pelvis() * (h - Rig::HIPS) + rig.shift;
        let ankle = rig.pose.feet[index].ankle(a, rig.scale);
        let (upper, lower) = (h.distance(k), k.distance(a));
        Self {
            hip_to_ankle: hip - ankle,
            squared: upper * upper + lower * lower,
            twice_product: 2. * upper * lower,
        }
    }

    fn bend(&self, lower: f32) -> f32 {
        (((self.hip_to_ankle - Vec3::Y * lower).length_squared() - self.squared)
            / self.twice_product)
            .clamp(-1., 1.)
            .acos()
    }

    fn extra_drop(&self, bend: f32) -> f32 {
        let d = self.hip_to_ankle;
        let reach2 = self.squared + self.twice_product * bend.cos();
        (d.y - (reach2 - d.x * d.x - d.z * d.z).max(0.).sqrt()).max(0.)
    }
}

/// The smallest curve above the original values whose neighbouring samples
/// differ by at most rate * dt. Propagate both ways for symmetric easing.
fn anticipate(values: &mut [f32], rate: f32) {
    for i in 1..values.len() {
        values[i] = values[i].max(values[i - 1] - rate / SAMPLE_HZ);
    }
    for i in (1..values.len()).rev() {
        values[i - 1] = values[i - 1].max(values[i] - rate / SAMPLE_HZ);
    }
}

struct Stance {
    drop: f32,
    legs: [Leg; 2],
    support: [f32; 2],
}

impl Stance {
    fn new(pose: &Pose, height: f32) -> Self {
        let rig = Rig::new(pose, height);
        Self {
            drop: -rig.shift.y,
            legs: [0, 1].map(|i| Leg::new(rig, i)),
            support: pose.feet.map(|foot| {
                let free = foot.ik.map_or(0., |ik| {
                    smooth((ik.clearance_m * rig.scale / 0.011) as f64) as f32
                });
                1. - 0.94 * free
            }),
        }
    }
}

impl Animation {
    pub(super) fn motion_at(&self, index: usize, time: f64) -> Motion {
        let mut motion = self.direct_motion(index, time);
        let Object::Mannequin { height, .. } = self.base.objects()[index] else {
            return motion;
        };
        if self.base.terrain().is_none() || self.tracks[&index].is_empty() {
            return motion;
        }
        let Some(pose) = &mut motion.performed else {
            return motion;
        };
        // Approach a long reach gradually. An unconstrained nearly straight
        // knee changes angle very rapidly for a tiny change in ankle height.
        // Sample in seconds, never from the previous frame or a playback cache.
        const RADIUS: usize = 22;
        const SIZE: usize = 2 * RADIUS + 1;
        let window: [_; SIZE] = std::array::from_fn(|i| {
            if i == RADIUS {
                return Stance::new(pose, height);
            }
            let t = (time + (i as f64 - RADIUS as f64) / f64::from(SAMPLE_HZ))
                .clamp(0., self.duration_s());
            let other = self.direct_motion(index, t);
            Stance::new(other.render_pose().unwrap(), height)
        });
        let mut hip = window.each_ref().map(|p| p.drop);
        let mut need = [[0_f32; 2]; SIZE];
        // Iterate both legs together. The loaded side corrects the pelvis,
        // leaving any extra correction on the free side to ankle clearance.
        for _ in 0..4 {
            anticipate(&mut hip, HIP_RATE_M_S);
            let previous = hip;
            for side in [0, 1] {
                let mut bend: [f32; SIZE] = std::array::from_fn(|i| {
                    let p = &window[i];
                    p.legs[side].bend((previous[i] - p.drop).max(need[i][side]))
                });
                anticipate(&mut bend, KNEE_RATE_RAD_S);
                for (i, p) in window.iter().enumerate() {
                    let d = p.legs[side].extra_drop(bend[i]);
                    need[i][side] = need[i][side].max(d);
                    hip[i] = hip[i].max(p.drop + d * p.support[side]);
                }
            }
        }
        anticipate(&mut hip, HIP_RATE_M_S);
        let scale = height / 1.8;
        let drop = need[RADIUS].map(|v| v * scale);
        let lower = (hip[RADIUS] - window[RADIUS].drop) * scale;
        pose.pelvis_offset_m[1] -= lower;
        for (foot, d) in pose.feet.iter_mut().zip(drop) {
            if !foot.planted
                && let Some(ik) = &mut foot.ik
            {
                let lift = (d - lower).max(0.);
                foot.lift_m += lift;
                ik.clearance_m += lift;
            }
        }
        motion
    }
}
