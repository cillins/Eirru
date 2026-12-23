//! Anonymous figures. Only the surface changes. The clay mannequin supplies the
//! joint centres, chest and arm transforms, two-bone leg IK and foot pivots.
use super::{Rig, arm_centers, leg_centers};
use crate::mesh::Mesh;
use eirru_core::{Appearance, Pose};
use glam::{Quat, Vec3, vec3};

impl Mesh {
    pub fn reference_figure(
        pose: Option<&Pose>,
        height: f32,
        level: Appearance,
        tone: f32,
    ) -> Self {
        let rig = pose.map(|p| Rig::new(p, height));
        let wire = level == Appearance::Pose;
        let mut m = Mesh::default();
        if wire {
            let [hip, ..] = leg_centers(1.);
            m.stroke(hip.with_x(-hip.x), hip, 0.022, tone);
        } else {
            m.oval(vec3(0., 0.977, -0.005), vec3(0.162, 0.126, 0.111), tone);
        }
        if let Some(r) = rig {
            m.pose_pelvis(r);
        }
        let chest = m.vertices.len();
        if wire {
            let [shoulder, ..] = arm_centers(1.);
            m.stroke(shoulder.with_x(-shoulder.x), shoulder, 0.019, tone);
            m.stroke(vec3(0., 0.948, -0.005), vec3(0., 1.66, 0.012), 0.022, tone);
        } else {
            // A single uninterrupted form from hips through shoulders to neck.
            m.loft(
                Vec3::ZERO,
                Quat::IDENTITY,
                &[
                    [0.940, 0., 0., 0.],
                    [0.980, 0.142, 0.102, -0.004],
                    [1.095, 0.134, 0.097, 0.004],
                    [1.285, 0.167, 0.112, 0.006],
                    [1.410, 0.195, 0.117, -0.004],
                    [1.477, 0.181, 0.092, -0.006],
                    [1.530, 0.068, 0.058, -0.006],
                    [1.565, 0.055, 0.053, -0.005],
                    [1.660, 0.055, 0.054, 0.003],
                    [1.675, 0., 0., 0.],
                ],
                tone,
            );
        }
        let head = m.vertices.len();
        // The small forward offset at the chin conveys facing without facial features.
        m.loft(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                [1.563, 0., 0., 0.046],
                [1.584, 0.054, 0.060, 0.042],
                [1.662, 0.082, 0.099, 0.016],
                [1.717, 0.085, 0.101, 0.002],
                [1.761, 0.073, 0.082, 0.],
                [1.789, 0.046, 0.052, 0.],
                [1.800, 0., 0., 0.],
            ],
            tone,
        );
        if let Some(r) = rig {
            m.pose_torso(r, chest, head);
        }
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            // Fixed sides, never re-ordered by view depth as the figure turns.
            let limb = tone * if i == 0 { 1.55 } else { 0.74 };
            let [shoulder, elbow, wrist] = arm_centers(side);
            let upper = m.vertices.len();
            if wire {
                m.stroke(shoulder, elbow, 0.016, limb);
            } else {
                m.link(shoulder, elbow, [0.064, 0.054, 0.042], limb);
            }
            let forearm = m.vertices.len();
            let fingers = wrist + vec3(0.007 * side, -0.143, 0.009);
            if wire {
                m.stroke(elbow, wrist, 0.016, limb);
                m.stroke(wrist, fingers, 0.014, limb);
            } else {
                m.link(elbow, wrist, [0.042, 0.045, 0.028], limb);
                m.link(wrist, fingers, [0.028, 0.035, 0.022], limb);
            }
            if let Some(r) = rig {
                m.pose_arm(r, side, i, upper, forearm);
            }
            let [h, k, a] = leg_centers(side);
            let (hip, knee, ankle) = rig.map_or((h, k, a), |r| r.solve_leg(i, h, k, a));
            if wire {
                m.stroke(hip, knee, 0.020, limb);
                m.stroke(knee, ankle, 0.018, limb);
            } else {
                m.link(hip, knee, [0.078, 0.075, 0.053], limb);
                m.link(knee, ankle, [0.053, 0.055, 0.036], limb);
            }
            let sole = m.vertices.len();
            // Keep the same planar contact patch and pitch pivot in every level.
            let width = if wire { 0.48 } else { 1.0 };
            let lower = eirru_core::SOLE_RINGS;
            m.loft(
                vec3(a.x, 0., a.z),
                Quat::from_rotation_y(0.10 * side),
                &[
                    [0., 0., 0., 0.057],
                    lower[0],
                    lower[1],
                    lower[2],
                    [0.057, 0.049 * width, 0.100, 0.035],
                    [0.086, 0.041 * width, 0.061, 0.003],
                    [0.103, 0., 0., 0.],
                ],
                limb,
            );
            if let Some(r) = rig {
                m.pose_foot(r, i, sole, a, ankle);
            }
        }
        for v in &mut m.vertices {
            v.position = (Vec3::from(v.position) / 1.8).to_array();
        }
        m
    }

    fn stroke(&mut self, a: Vec3, b: Vec3, radius: f32, tone: f32) {
        self.link(a, b, [radius; 3], tone);
    }

    /// Tapered capsule with rounded ends. Adjacent capsules meet at the joint
    /// rather than leaving the ball joints and gaps of the clay model visible.
    pub(super) fn link(&mut self, a: Vec3, b: Vec3, [r, mid, t]: [f32; 3], tone: f32) {
        let bone = b - a;
        let len = bone.length();
        let ring = |y, r| [y, r, r, 0.];
        self.loft(
            a,
            Quat::from_rotation_arc(Vec3::Y, bone.normalize()),
            &[
                ring(-r, 0.),
                ring(-0.87 * r, 0.5 * r),
                ring(-0.5 * r, 0.87 * r),
                ring(0., r),
                ring(len * 0.40, mid),
                ring(len, t),
                ring(len + 0.5 * t, 0.87 * t),
                ring(len + 0.87 * t, 0.5 * t),
                ring(len + t, 0.),
            ],
            tone,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eirru_core::Document;

    #[test]
    fn every_turn_and_stride_keeps_the_clay_rigs_support_and_head_height() {
        let Document::Animated(animation) =
            Document::parse(include_bytes!("../../../../examples/motion-study.json")).unwrap()
        else {
            panic!()
        };
        for frame in 0..animation.frame_count() {
            let sample = animation.sample_frame(frame).unwrap();
            let pose = sample.scene.motion(0).unwrap().pose.as_ref();
            let clay = pose.map_or_else(Mesh::mannequin, |p| Mesh::posed(p, 1.8));
            let limits = |m: &Mesh| {
                m.vertices
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), v| {
                        let p = Vec3::from(v.position);
                        assert!(p.is_finite());
                        (low.min(p.y), high.max(p.y))
                    })
            };
            let (a, b) = limits(&clay);
            for level in [Appearance::Pose, Appearance::Minimal] {
                let simple = Mesh::reference_figure(pose, 1.8, level, 0.037);
                let (low, high) = limits(&simple);
                assert!(
                    (low - a).abs() < 1e-5 && (high - b).abs() < 1e-5,
                    "{level} frame {frame}: {low}..{high} vs {a}..{b}"
                );
            }
        }
    }

    #[test]
    fn changing_illumination_does_not_change_the_silhouette_mesh() {
        let a = Mesh::reference_figure(None, 1.8, Appearance::Minimal, 0.037);
        let b = Mesh::reference_figure(None, 1.8, Appearance::Structure, 0.037);
        assert_eq!(a.indices, b.indices);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&a.vertices),
            bytemuck::cast_slice::<_, u8>(&b.vertices)
        );
    }
}
