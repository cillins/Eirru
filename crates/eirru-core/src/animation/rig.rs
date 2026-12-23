//! Shared skeleton in 1.8 m bind space. Geometry and the joint export use the
//! same pivots, rotations and two-bone solver, independent of appearance.
use super::{Foot, Pose};
use crate::{Object, Scene};
use glam::{Quat, Vec3, vec3};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Body {
    pub pelvis_roll_rad: f32,
    pub chest_roll_rad: f32,
    pub chest_pitch_rad: f32,
    pub gaze_yaw_rad: f32,
    pub arm_inset_rad: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    Heel,
    Sole,
    Toe,
    Air,
}

impl Foot {
    pub fn contact(self) -> Contact {
        if !self.planted {
            Contact::Air
        } else if self.pitch_rad > 0.0 {
            Contact::Toe
        } else if self.pitch_rad < 0.0 {
            Contact::Heel
        } else {
            Contact::Sole
        }
    }

    pub fn rotation(self) -> Quat {
        if let Some(ik) = self.ik {
            return Quat::from_array(ik.rotation_xyzw);
        }
        Quat::from_rotation_y(self.yaw_rad) * Quat::from_rotation_x(self.pitch_rad)
    }

    /// Heel and toe contact landmarks relative to the ankle, in bind space.
    pub fn sole_ends(self, side: f32) -> [Vec3; 2] {
        [false, true].map(|toe| self.rotation() * sole(side, toe))
    }
}

pub fn arm_centers(side: f32) -> [Vec3; 3] {
    let shoulder = vec3(0.192 * side, 1.437, -0.004);
    let elbow = vec3(0.257 * side, 1.151, -0.026);
    let wrist = vec3(0.293 * side, 0.908, 0.036);
    [shoulder, elbow, wrist]
}

pub fn leg_centers(side: f32) -> [Vec3; 3] {
    let rest_hip = vec3(0.087 * side, 0.948, -0.005);
    let rest_knee = vec3(0.101 * side, 0.505, 0.020);
    let rest_ankle = vec3(0.121 * side, 0.092, -0.009);
    [rest_hip, rest_knee, rest_ankle]
}

/// Lowest rings shared by the contact solver and the rendered footwear.
/// Rows are height, half-width, half-length and forward offset in bind metres.
pub const SOLE_RINGS: [[f32; 4]; 3] = [
    [0., 0.044, 0.117, 0.057],
    [0.012, 0.052, 0.128, 0.058],
    [0.040, 0.053, 0.125, 0.057],
];

// Extreme vertices on the flat ring of all four soles. Yaw is the neutral
// toe-out angle, applied before pitching the foot about its transverse axis.
pub(super) fn sole(side: f32, toe: bool) -> Vec3 {
    Quat::from_rotation_y(0.10 * side) * vec3(0., -0.092, if toe { 0.174 } else { -0.060 })
}

#[derive(Clone, Copy)]
pub struct Rig<'a> {
    pub pose: &'a Pose,
    pub scale: f32,
    pub shift: Vec3,
}

impl<'a> Rig<'a> {
    pub const HIPS: Vec3 = Vec3::new(0.0, 0.948, 0.0);
    pub const NECK: Vec3 = Vec3::new(0.0, 1.555, 0.0);

    pub fn new(pose: &'a Pose, height: f32) -> Self {
        let scale = 1.8 / height;
        Self {
            pose,
            scale,
            shift: Vec3::from(pose.pelvis_offset_m) * scale,
        }
    }

    pub fn pelvis(self) -> Quat {
        Quat::from_rotation_y(self.pose.pelvis_yaw_rad)
            * Quat::from_rotation_z(self.pose.body.unwrap_or_default().pelvis_roll_rad)
    }

    pub fn chest(self) -> Quat {
        let body = self.pose.body.unwrap_or_default();
        Quat::from_rotation_y(self.pose.chest_yaw_rad)
            * Quat::from_rotation_z(body.chest_roll_rad)
            * Quat::from_rotation_x(body.chest_pitch_rad)
    }

    /// Keep the gaze nearly level even while the shoulders counter-rotate.
    pub fn neck(self) -> Quat {
        if let Some(body) = self.pose.body {
            self.chest().conjugate()
                * Quat::from_rotation_y(body.gaze_yaw_rad)
                * Quat::from_rotation_x(body.chest_pitch_rad * 0.32)
                * Quat::from_rotation_z(body.chest_roll_rad * 0.25)
        } else {
            Quat::IDENTITY
        }
    }

    pub fn shoulder(self, side: f32, i: usize) -> Quat {
        if let Some(arms) = self.pose.arm_ik {
            return Quat::from_array(arms[i].shoulder_xyzw);
        }
        Quat::from_rotation_x(self.pose.arm_swing_rad[i])
            * Quat::from_rotation_z(-side * self.pose.body.unwrap_or_default().arm_inset_rad[i])
    }

    pub fn elbow(self, i: usize) -> Quat {
        if let Some(arms) = self.pose.arm_ik {
            return Quat::from_array(arms[i].elbow_xyzw);
        }
        Quat::from_rotation_x(-self.pose.elbow_flex_rad[i])
    }

    pub(super) fn torso(self, point: Vec3) -> Vec3 {
        Self::HIPS + self.chest() * (point - Self::HIPS) + self.shift
    }

    pub fn crown(self) -> Vec3 {
        self.torso(Self::NECK + self.neck() * (Vec3::Y * 1.8 - Self::NECK))
    }

    /// The ankle follows the contact track. Bend toward the neutral knee's
    /// pole in the plane perpendicular to the hip-ankle axis.
    pub fn solve_leg(
        self,
        i: usize,
        rest_hip: Vec3,
        rest_knee: Vec3,
        rest_ankle: Vec3,
    ) -> (Vec3, Vec3, Vec3) {
        let foot = self.pose.feet[i];
        let hip = Self::HIPS + self.pelvis() * (rest_hip - Self::HIPS) + self.shift;
        let ankle = foot.ankle(rest_ankle, self.scale);
        if hip == rest_hip && ankle == rest_ankle {
            return (hip, rest_knee, ankle);
        }
        let upper2 = rest_knee.distance_squared(rest_hip);
        let lower2 = rest_ankle.distance_squared(rest_knee);
        let axis = ankle - hip;
        let distance = axis.length();
        let along = (upper2 - lower2 + distance * distance) / (2.0 * distance);
        let bend = (upper2 - along * along).max(0.0).sqrt();
        let direction = axis / distance;
        let rest_axis = (rest_ankle - rest_hip).normalize();
        let pole = (rest_knee - rest_hip).reject_from_normalized(rest_axis);
        // On a pivot the shin follows some of the foot's turn while the
        // pelvis leads the rest. Keep the sagittal bend away from the hip.
        let pole = if foot.ik.is_some() {
            Quat::from_rotation_y((foot.yaw_rad * 0.46).clamp(-0.65, 0.65)) * pole
        } else {
            pole
        };
        let toward = pole.reject_from_normalized(direction).normalize();
        (hip, hip + direction * along + toward * bend, ankle)
    }
}

#[derive(Serialize)]
pub struct JointSample {
    pub id: String,
    pub crown_m: [f32; 3],
    pub sides: [Side; 2],
    pub pose: Pose,
}

#[derive(Serialize)]
pub struct Side {
    pub shoulder_m: [f32; 3],
    pub elbow_m: [f32; 3],
    pub wrist_m: [f32; 3],
    pub hip_m: [f32; 3],
    pub knee_m: [f32; 3],
    pub ankle_m: [f32; 3],
    pub heel_m: [f32; 3],
    pub toe_m: [f32; 3],
    pub contact: Contact,
}

impl Scene {
    /// World-space joints in metres, ordered by object and then local −X, +X.
    pub fn joints(&self) -> impl Iterator<Item = JointSample> + '_ {
        self.objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| {
                let Object::Mannequin {
                    id,
                    feet,
                    height,
                    forward,
                } = object
                else {
                    return None;
                };
                let pose = self
                    .motion(index)
                    .and_then(|m| m.render_pose())
                    .cloned()
                    .unwrap_or_else(|| Pose::idle(0.));
                let rig = Rig::new(&pose, *height);
                let yaw = Quat::from_rotation_y(forward[0].atan2(forward[2]));
                let world = |p: Vec3| (Vec3::from(*feet) + yaw * (p / rig.scale)).to_array();
                let sides = std::array::from_fn(|i| {
                    let side = [-1., 1.][i];
                    let [s, e, w] = arm_centers(side);
                    let arm = |p: Vec3| world(rig.torso(s + rig.shoulder(side, i) * (p - s)));
                    let [h, k, a] = leg_centers(side);
                    let (hip, knee, ankle) = rig.solve_leg(i, h, k, a);
                    let foot = pose.feet[i];
                    let [heel, toe] = foot.sole_ends(side);
                    Side {
                        shoulder_m: world(rig.torso(s)),
                        elbow_m: arm(e),
                        wrist_m: arm(e + rig.elbow(i) * (w - e)),
                        hip_m: world(hip),
                        knee_m: world(knee),
                        ankle_m: world(ankle),
                        heel_m: world(ankle + heel),
                        toe_m: world(ankle + toe),
                        contact: foot.contact(),
                    }
                });
                Some(JointSample {
                    id: id.clone(),
                    crown_m: world(rig.crown()),
                    sides,
                    pose,
                })
            })
    }
}
