//! A coloured, articulated blocking figure. All pivots and the support rings
//! come from the same rig used to export world-space joints.
use super::{Mesh, Pose, Quat, Rig, Vec3, arm_centers, leg_centers, vec3};
use eirru_core::{ACTION_HEAD_RADIUS, FIST_RADIUS, SOLE_RINGS};

impl Mesh {
    pub(crate) fn action_figure(pose: Option<&Pose>, height: f32) -> Self {
        let rig = pose.map(|p| Rig::new(p, height));
        let mut m = Self::default();
        m.oval(Rig::HIPS, vec3(0.159, 0.118, 0.113), 0.78);
        if let Some(r) = rig {
            m.pose_pelvis(r);
        }
        let chest = m.vertices.len();
        m.loft(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                [0.91, 0., 0., 0.],
                [0.96, 0.132, 0.102, 0.],
                [1.05, 0.144, 0.103, 0.],
                [1.36, 0.190, 0.125, 0.],
                [1.44, 0.187, 0.115, 0.],
                [1.50, 0.13, 0.091, 0.],
                [1.55, 0.061, 0.056, 0.],
                [1.62, 0.05, 0.052, 0.],
                [1.63, 0., 0., 0.],
            ],
            0.92,
        );
        let head = m.vertices.len();
        m.oval_with_segments::<25, 48>(
            vec3(0., 1.8 - ACTION_HEAD_RADIUS, 0.),
            Vec3::splat(ACTION_HEAD_RADIUS),
            1.,
        );
        if let Some(r) = rig {
            m.pose_torso(r, chest, head);
        }
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            let [s, e, w] = arm_centers(side);
            let upper = m.vertices.len();
            m.link(s, e, [0.062, 0.056, 0.047], 0.79);
            let forearm = m.vertices.len();
            m.link(e, w, [0.048, 0.048, 0.033], 0.95);
            m.oval_with_segments::<21, 40>(w, Vec3::splat(FIST_RADIUS), 1.12);
            if let Some(r) = rig {
                m.pose_arm(r, side, i, upper, forearm);
            }
            let [h, k, a] = leg_centers(side);
            let (hip, knee, ankle) = rig.map_or((h, k, a), |r| r.solve_leg(i, h, k, a));
            m.link(hip, knee, [0.078, 0.074, 0.055], 0.83);
            m.link(knee, ankle, [0.056, 0.055, 0.037], 0.94);
            let foot = m.vertices.len();
            m.loft(
                vec3(a.x, 0., a.z),
                Quat::from_rotation_y(side * 0.10),
                &[
                    [0., 0., 0., 0.057],
                    SOLE_RINGS[0],
                    SOLE_RINGS[1],
                    SOLE_RINGS[2],
                    [0.073, 0.048, 0.081, 0.024],
                    [0.11, 0.032, 0.041, 0.],
                    [0.118, 0., 0., 0.],
                ],
                0.65,
            );
            if let Some(r) = rig {
                m.pose_foot(r, i, foot, a, ankle);
            }
        }
        for v in &mut m.vertices {
            v.position = (Vec3::from(v.position) / 1.8).to_array();
        }
        m
    }
}
