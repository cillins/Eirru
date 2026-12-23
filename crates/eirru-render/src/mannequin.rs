//! Articulated reference mannequin in metres, facing +Z. Converted to unit height
//! so a scene instance can be placed at its feet with one uniform scale.
mod action;
mod reference;

use crate::mesh::Mesh;
use eirru_core::{Pose, Rig, arm_centers, leg_centers};
use glam::{Quat, Vec3, vec3};

const CLAY: f32 = 0.86;
const JOINT: f32 = 0.58;

impl Mesh {
    pub fn mannequin() -> Self {
        Self::figure(None)
    }

    pub fn posed(pose: &Pose, height: f32) -> Self {
        Self::figure(Some(Rig::new(pose, height)))
    }

    fn figure(rig: Option<Rig<'_>>) -> Self {
        let mut m = Mesh::default();
        // Pelvis, waist, rib cage and neck. Shallow overlaps keep the joints seated.
        m.loft(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                [0.866, 0.0, 0.0, 0.0],
                [0.887, 0.093, 0.066, -0.003],
                [0.935, 0.148, 0.101, -0.009],
                [0.986, 0.156, 0.112, -0.009],
                [1.043, 0.142, 0.103, 0.0],
                [1.070, 0.111, 0.086, 0.004],
                [1.078, 0.0, 0.0, 0.004],
            ],
            CLAY,
        );
        if let Some(rig) = rig {
            m.pose_pelvis(rig);
        }
        let chest = m.vertices.len();
        m.oval(vec3(0.0, 1.118, 0.004), vec3(0.117, 0.145, 0.090), 0.69);
        m.loft(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                [1.132, 0.0, 0.0, 0.008],
                [1.143, 0.112, 0.090, 0.008],
                [1.177, 0.134, 0.097, 0.008],
                [1.295, 0.169, 0.112, 0.006],
                [1.387, 0.190, 0.122, 0.003],
                [1.446, 0.190, 0.108, -0.006],
                [1.487, 0.169, 0.090, -0.006],
                [1.520, 0.093, 0.063, -0.008],
                [1.531, 0.0, 0.0, -0.008],
            ],
            CLAY,
        );
        m.oval(vec3(0.0, 1.55, -0.005), vec3(0.053, 0.102, 0.056), 0.70);
        let head = m.vertices.len();
        // Faceless head with a softer cranium and narrower, forward chin.
        m.loft(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                [1.562, 0.0, 0.0, 0.053],
                [1.575, 0.039, 0.046, 0.045],
                [1.611, 0.064, 0.076, 0.025],
                [1.665, 0.079, 0.095, 0.012],
                [1.718, 0.082, 0.099, 0.004],
                [1.753, 0.074, 0.088, 0.0],
                [1.781, 0.053, 0.064, 0.0],
                [1.795, 0.029, 0.034, 0.0],
                [1.800, 0.0, 0.0, 0.0],
            ],
            0.90,
        );
        if let Some(rig) = rig {
            m.pose_torso(rig, chest, head);
        }
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            m.arm(side, i, rig);
            m.leg(side, i, rig);
        }
        for v in &mut m.vertices {
            v.position = (Vec3::from(v.position) / 1.8).to_array();
        }
        m
    }

    // Tapered sections between the two joint centres. Radius maxima can move
    // along the segment to distinguish a calf from a thigh or forearm.
    fn limb(&mut self, low: Vec3, high: Vec3, radii: [f32; 3], bulge: f32) {
        let bone = high - low;
        let axis = Quat::from_rotation_arc(Vec3::Y, bone.normalize());
        let [a, b, c] = radii;
        let ring = |t: f32, radius: f32| [bone.length() * t, radius, radius * 1.06, 0.0];
        self.loft(
            low,
            axis,
            &[
                ring(0.025, 0.0),
                ring(0.055, a * 0.80),
                ring(0.105, a),
                ring(bulge, b),
                ring(0.855, c),
                ring(0.925, c * 0.84),
                ring(0.965, 0.0),
            ],
            CLAY,
        );
    }

    fn arm(&mut self, side: f32, i: usize, rig: Option<Rig<'_>>) {
        let upper = self.vertices.len();
        let [shoulder, elbow, wrist] = arm_centers(side);
        self.oval(shoulder, vec3(0.065, 0.069, 0.071), 0.76);
        self.limb(elbow, shoulder, [0.042, 0.054, 0.058], 0.59);
        self.oval(elbow, Vec3::splat(0.041), JOINT);
        let forearm = self.vertices.len();
        self.limb(wrist, elbow, [0.029, 0.046, 0.042], 0.66);
        self.oval(wrist, Vec3::splat(0.029), JOINT);
        self.loft(
            wrist,
            Quat::from_rotation_z(0.055 * side),
            &[
                [-0.168, 0.0, 0.0, 0.009],
                [-0.150, 0.016, 0.027, 0.009],
                [-0.088, 0.024, 0.042, 0.006],
                [-0.043, 0.025, 0.038, 0.002],
                [-0.015, 0.021, 0.026, 0.0],
                [-0.008, 0.0, 0.0, 0.0],
            ],
            CLAY,
        );
        self.oval(
            wrist + vec3(-0.012 * side, -0.078, 0.040),
            vec3(0.015, 0.039, 0.016),
            CLAY,
        );
        if let Some(rig) = rig {
            self.pose_arm(rig, side, i, upper, forearm);
        }
    }

    fn leg(&mut self, side: f32, i: usize, rig: Option<Rig<'_>>) {
        let [rest_hip, rest_knee, rest_ankle] = leg_centers(side);
        let (hip, knee, ankle) = match rig {
            Some(rig) => rig.solve_leg(i, rest_hip, rest_knee, rest_ankle),
            None => (rest_hip, rest_knee, rest_ankle),
        };
        self.limb(knee, hip, [0.055, 0.080, 0.074], 0.69);
        self.oval(knee, vec3(0.053, 0.058, 0.057), JOINT);
        self.limb(ankle, knee, [0.033, 0.060, 0.052], 0.65);
        self.oval(ankle, Vec3::splat(0.038), JOINT);
        // The sole has a planar contact patch at exactly y = 0.
        let sole = self.vertices.len();
        self.loft(
            vec3(rest_ankle.x, 0.0, rest_ankle.z),
            Quat::from_rotation_y(0.10 * side),
            &[
                [0.000, 0.0, 0.0, 0.057],
                eirru_core::SOLE_RINGS[0],
                eirru_core::SOLE_RINGS[1],
                eirru_core::SOLE_RINGS[2],
                [0.057, 0.049, 0.100, 0.035],
                [0.086, 0.041, 0.061, 0.003],
                [0.098, 0.0, 0.0, 0.0],
            ],
            CLAY,
        );
        if let Some(rig) = rig {
            self.pose_foot(rig, i, sole, rest_ankle, ankle);
        }
    }
}

impl Mesh {
    fn pose_pelvis(&mut self, rig: Rig<'_>) {
        self.transform_since(0, Rig::HIPS, rig.pelvis(), rig.shift);
    }

    fn pose_torso(&mut self, rig: Rig<'_>, chest: usize, head: usize) {
        self.transform_since(head, Rig::NECK, rig.neck(), Vec3::ZERO);
        self.transform_since(chest, Rig::HIPS, rig.chest(), rig.shift);
    }

    fn pose_arm(&mut self, rig: Rig<'_>, side: f32, i: usize, upper: usize, forearm: usize) {
        let [shoulder, elbow, _] = arm_centers(side);
        self.transform_since(forearm, elbow, rig.elbow(i), Vec3::ZERO);
        self.transform_since(upper, shoulder, rig.shoulder(side, i), Vec3::ZERO);
        self.transform_since(upper, Rig::HIPS, rig.chest(), rig.shift);
    }

    fn pose_foot(&mut self, rig: Rig<'_>, i: usize, sole: usize, rest_ankle: Vec3, ankle: Vec3) {
        self.transform_since(
            sole,
            rest_ankle,
            rig.pose.feet[i].rotation(),
            ankle - rest_ankle,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_keep_a_grounded_sole_without_penetration_or_bone_stretch() {
        let eirru_core::Document::Animated(a) =
            eirru_core::Document::parse(include_bytes!("../../../examples/crossing.json")).unwrap()
        else {
            panic!()
        };
        for i in 0..a.frame_count() {
            let sample = a.sample_frame(i).unwrap();
            let Some(pose) = &sample.scene.motion(0).unwrap().pose else {
                continue;
            };
            let rig = Rig {
                pose,
                scale: 1.0,
                shift: pose.pelvis_offset_m.into(),
            };
            for (j, side) in [-1.0, 1.0].into_iter().enumerate() {
                let h = vec3(0.087 * side, 0.948, -0.005);
                let k = vec3(0.101 * side, 0.505, 0.020);
                let f = vec3(0.121 * side, 0.092, -0.009);
                let (hip, knee, ankle) = rig.solve_leg(j, h, k, f);
                assert!(
                    (hip.distance(knee) - h.distance(k)).abs() < 0.00001,
                    "thigh in frame {i}"
                );
                assert!(
                    (ankle.distance(knee) - f.distance(k)).abs() < 0.00001,
                    "shin in frame {i}"
                );
            }
            if i % 3 != 0 {
                continue;
            }
            let mesh = Mesh::posed(pose, 1.8);
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| Vec3::from(v.position).is_finite())
            );
            let bottom = mesh
                .vertices
                .iter()
                .map(|v| v.position[1])
                .fold(f32::INFINITY, f32::min);
            assert!(bottom.abs() < 1e-6, "frame {i}, min {bottom}");
        }
    }

    #[test]
    fn head_and_both_soles_match_the_declared_landmarks() {
        let mesh = Mesh::mannequin();
        let positions: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect();
        assert!(positions.iter().all(|p| (0.0..=1.0).contains(&p.y)));
        assert!(positions.contains(&Vec3::Y));
        for side in [-1.0, 1.0] {
            assert!(positions.iter().any(|p| p.y == 0.0 && p.x * side > 0.05));
            assert!(positions.iter().any(|p| p.y > 0.45 && p.x * side > 0.16));
        }
    }
}
