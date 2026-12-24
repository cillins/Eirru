//! A seated biped in the sprung body's frame. The hand targets belong to
//! the steering assembly and the boots to the foot rests. Neither is a
//! child of the moving torso. Props can be children of either solved palm.
use super::{
    Bone, Pose, RiderSample, RigSpec, Timeline, VehicleKind, drive::State, invalid, keyframe,
};
use crate::{SceneError, rotation_xyz};
use glam::{Mat3, Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Goal {
    at: [f32; 3],
    #[serde(default)]
    rotation_deg: [f32; 3],
    #[serde(default = "full")]
    weight: f32,
}
fn full() -> f32 {
    1.
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Control {
    time_s: f64,
    #[serde(default)]
    look_deg: f32,
    #[serde(default)]
    tuck: f32,
    #[serde(default)]
    duck: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    left_hand: Option<Goal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    right_hand: Option<Goal>,
    #[serde(default, skip_serializing_if = "keyframe::Curve::is_linear")]
    interpolation: keyframe::Curve,
}

impl keyframe::Key for Control {
    fn time(&self) -> f64 {
        self.time_s
    }
    fn curve(&self) -> keyframe::Curve {
        self.interpolation
    }
}

#[derive(Debug)]
pub(super) struct Rider {
    keys: Vec<Control>,
    seat: Vec3,
    grips: [Vec3; 2],
    feet: [Vec3; 2],
    bike: bool,
    scale: f32,
}

// Solve one hinge in the plane selected by its anatomical pole. Unreachable
// targets yield a measurable residual, never a longer humerus or femur.
fn hinge(start: Vec3, goal: Vec3, pole: Vec3, lengths: [f32; 2]) -> [Vec3; 3] {
    let delta = goal - start;
    let axis = delta.try_normalize().unwrap_or(Vec3::NEG_Y);
    let [a, b] = lengths;
    let distance = delta
        .length()
        .clamp((a - b).abs() + 0.005 * a, a + b - 0.008 * a);
    let along = (distance * distance + a * a - b * b) / (2. * distance);
    let bend = pole
        .reject_from_normalized(axis)
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    [
        start + axis * along + bend * (a * a - along * along).max(0.).sqrt(),
        start + axis * distance,
        axis.cross(bend).normalize(),
    ]
}

// Both segments share the hinge normal. Crossing each segment with the
// pole independently would flip its twist when an elbow passes the pole.
fn segment(a: Vec3, b: Vec3, length: f32, x: Vec3) -> Pose {
    let y = (b - a).normalize();
    Pose {
        at: a,
        q: Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize(),
        scale: length,
    }
}

fn target(base: Pose, body: Pose, a: Option<Goal>, b: Option<Goal>, u: f32) -> (Pose, f32) {
    let weight = a.map_or(0., |k| k.weight) * (1. - u) + b.map_or(0., |k| k.weight) * u;
    let (Some(first), Some(last)) = (a.or(b), b.or(a)) else {
        return (base, 0.);
    };
    let at = Vec3::from(first.at).lerp(last.at.into(), u);
    let q = rotation_xyz(first.rotation_deg).slerp(rotation_xyz(last.rotation_deg), u);
    (
        Pose::new(
            base.at.lerp(body.point(at), weight),
            base.q.slerp(body.q * q, weight),
        ),
        weight,
    )
}

impl Rider {
    pub(super) fn compile(
        i: usize,
        spec: &RigSpec,
        timeline: &Timeline,
        height: f32,
        anchor: &impl Fn(&str) -> Result<Vec3, SceneError>,
    ) -> Result<Self, SceneError> {
        if !height.is_finite() || !(0.1..=10.).contains(&height) {
            return Err(invalid(
                i,
                "height_m",
                "use a seated performer height between 0.1 and 10 metres",
            ));
        }
        let mut keys = spec.controls.clone();
        if keys.is_empty() {
            keys.push(Control::default());
        }
        for (j, k) in keys.iter_mut().enumerate() {
            keyframe::sync_time(&mut k.time_s, timeline.fps);
            let err =
                |field: &str, message: &str| invalid(i, &format!("controls[{j}].{field}"), message);
            if !(-180.0..=180.).contains(&k.look_deg) {
                return Err(err("look_deg", "expected -180 to 180 degrees"));
            }
            if !(0.0..=1.).contains(&k.tuck) {
                return Err(err("tuck", "expected 0 to 1"));
            }
            if !(-1.0..=1.).contains(&k.duck) {
                return Err(err("duck", "expected -1 to 1"));
            }
            for (name, g) in [("left_hand", k.left_hand), ("right_hand", k.right_hand)] {
                if let Some(goal) = g
                    && (!(0.0..=1.).contains(&goal.weight)
                        || !Vec3::from(goal.at).length().is_finite()
                        || !Vec3::from(goal.rotation_deg).is_finite())
                {
                    return Err(err(
                        name,
                        "use a finite hand target and a weight from 0 to 1",
                    ));
                }
            }
        }
        keyframe::validate_times(
            &keys,
            &format!("timeline.rigs[{i}].controls"),
            timeline.duration_s,
        )?;
        let steering = anchor("steering")?;
        Ok(Self {
            keys,
            seat: anchor("seat")?,
            grips: [anchor("grip_l")? - steering, anchor("grip_r")? - steering],
            feet: [anchor("foot_l")?, anchor("foot_r")?],
            bike: spec.kind == VehicleKind::Motorcycle,
            scale: height / 1.8,
        })
    }

    pub(super) fn has_gesture(&self) -> bool {
        self.keys
            .iter()
            .any(|k| k.left_hand.is_some() || k.right_hand.is_some())
    }

    pub(super) fn read_controls(&self, t: f64, out: &mut super::RigMotion) {
        let (a, b, u) = keyframe::bracket(&self.keys, t);
        let mix = |x: f32, y: f32| x + (y - x) * u;
        let weight = |g: Option<Goal>| g.map_or(0., |v| v.weight);
        out.look_deg = mix(a.look_deg, b.look_deg);
        out.duck = mix(a.duck, b.duck);
        out.tuck = mix(a.tuck, b.tuck);
        out.hand_weights = [
            mix(weight(a.left_hand), weight(b.left_hand)),
            mix(weight(a.right_hand), weight(b.right_hand)),
        ];
    }

    pub(super) fn solve(&self, t: f64, s: &State, bones: &mut BTreeMap<Bone, Pose>) -> RiderSample {
        use Bone::*;
        let (a, b, u) = keyframe::bracket(&self.keys, t);
        let body = bones[&Body];
        let steering = bones[&Steering];
        let look = (a.look_deg + (b.look_deg - a.look_deg) * u).to_radians();
        let turn = (look.abs() / 2.85).min(1.);
        let tuck = a.tuck + (b.tuck - a.tuck) * u;
        let duck = a.duck + (b.duck - a.duck) * u;
        let k = self.scale;
        let lean = if self.bike { s.bank } else { 0. };
        let load = s.load.clamp(-1., 1.);
        let speed = (s.speed.abs() / 25.).min(1.);
        let breath = (s.clock * 3.51).sin() as f32;
        // The pelvis floats just above the saddle in flight. The hands and
        // ankles remain planted as the knees and elbows take the landing.
        let offset = if self.bike {
            vec3(
                -lean * 0.112,
                0.039 * s.air_lift - 0.026 * load.max(0.) - 0.065 * s.compression,
                -0.028 * load - 0.036 * turn - 0.023 * tuck,
            )
        } else {
            vec3(
                0.025 * duck,
                -0.018 * duck.abs(),
                -0.011 * load - 0.047 * duck.abs(),
            )
        };
        let hips = body.child(
            self.seat + offset * k,
            Quat::from_rotation_y(look * 0.083) * Quat::from_rotation_z(lean * 0.13),
        );
        let pitch = if self.bike {
            -0.47 - 0.175 * speed + 0.50 * turn - 0.234 * tuck - 0.189 * load - 0.046 * s.air_lift
        } else {
            -0.038 - 0.29 * duck.abs() - 0.119 * load
        };
        let yaw = look * 0.552 + s.lead * 0.46 - 0.13 * duck;
        let roll = if self.bike {
            lean * 0.18 + 0.047 * look / 2.85 - 0.63 * duck
        } else {
            -0.81 * duck - s.bank * 0.48
        };
        let mut rotation = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_z(roll)
            * Quat::from_rotation_x(pitch + 0.009 * breath);
        let sockets = [-1., 1.].map(|side| vec3(side * 0.207, 0.382, -0.002) * k);
        let grips = self.grips.map(|p| steering.child(p, Quat::IDENTITY));
        let hands = [
            target(grips[0], body, a.left_hand, b.left_hand, u),
            target(grips[1], body, a.right_hand, b.right_hand, u),
        ];
        // Flex the spine before a locked grip would reach the arm limit.
        // Free gestures have no influence on the other arm's constraint.
        let mut flex = 0f32;
        for i in 0..2 {
            let socket = hips.at + body.q * rotation * sockets[i];
            let reach = socket.distance(grips[i].at) / k;
            flex = flex.max((reach - 0.70).max(0.) * (1. - hands[i].1) * 3.25);
        }
        rotation = Quat::from_rotation_x(-flex.min(0.31)) * rotation;
        let torso = body.child(self.seat + offset * k, rotation);
        let gaze = Quat::from_rotation_y(look + s.lead * (1. - turn))
            * Quat::from_rotation_z(-0.63 * lean - 0.17 * turn - 0.39 * duck)
            * Quat::from_rotation_x(
                -0.048 - 0.098 * tuck - 0.12 * load - 0.35 * duck.abs() + 0.007 * breath,
            );
        let head = Pose::new(
            torso.point(vec3(0., 0.604 - 0.013 * load.max(0.), -0.056) * k),
            body.q * gaze,
        );
        for (bone, p) in [(Pelvis, hips), (Torso, torso), (Head, head)] {
            bones.insert(bone, Pose { scale: k, ..p });
        }
        let arms = [0.342 * k, 0.329 * k];
        let legs = [0.443 * k, 0.413 * k];
        let mut info = RiderSample {
            grip_targets: [[0.; 3]; 2],
            foot_targets: [[0.; 3]; 2],
            grip_weight: [0.; 2],
            hand_error_m: [0.; 2],
            foot_error_m: [0.; 2],
            arm_lengths_m: arms,
            leg_lengths_m: legs,
        };
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            let grip = grips[i];
            let (hand, weight) = hands[i];
            let mut shoulder = torso.point(sockets[i]);
            // The shoulder girdle can slide a few centimetres to reach the
            // far grip while the spine twists. Ease in before full extension.
            let delta = hand.at - shoulder;
            let protract = ((delta.length() - 0.617 * k) * 0.79).clamp(0., 0.078 * k);
            shoulder += delta.normalize_or_zero() * protract;
            // Let the elbow sweep behind the rib cage when a hand drops
            // towards the hip, rather than crossing the wrist's direction.
            let lowered = (-delta.normalize_or_zero().dot(body.q * Vec3::Y)).max(0.);
            let rest = vec3(side * 0.76, -1. + 0.65 * lowered, 0.30 + 0.90 * lowered);
            // A free arm follows the rotating shoulder girdle. A planted
            // arm stays braced against the vehicle as the spine twists.
            let pole = (body.q * rest).lerp(torso.q * rest, weight * 0.75);
            let [elbow, wrist, hinge_axis] = hinge(shoulder, hand.at, pole, arms);
            let [upper, lower, palm] =
                [[UpperArmL, ForearmL, PalmL], [UpperArmR, ForearmR, PalmR]][i];
            bones.insert(upper, segment(shoulder, elbow, arms[0], hinge_axis));
            bones.insert(lower, segment(elbow, wrist, arms[1], hinge_axis));
            bones.insert(
                palm,
                Pose {
                    at: wrist,
                    q: hand.q,
                    scale: k,
                },
            );
            let hip = hips.point(vec3(side * 0.115, -0.034, 0.011) * k);
            let foot = body.point(self.feet[i]);
            let pole = body.q * vec3(side * 0.265, 0.025, -1.);
            let [knee, ankle, hinge_axis] = hinge(hip, foot, pole, legs);
            let [thigh, shin, boot] = [[ThighL, ShinL, BootL], [ThighR, ShinR, BootR]][i];
            bones.insert(thigh, segment(hip, knee, legs[0], hinge_axis));
            bones.insert(shin, segment(knee, ankle, legs[1], hinge_axis));
            bones.insert(
                boot,
                Pose {
                    at: ankle,
                    q: body.q * Quat::from_rotation_x(-0.08 - 0.09 * s.air_lift),
                    scale: k,
                },
            );
            info.grip_targets[i] = grip.at.to_array();
            info.foot_targets[i] = foot.to_array();
            info.grip_weight[i] = 1. - weight;
            info.hand_error_m[i] = hand.at.distance(wrist);
            info.foot_error_m[i] = foot.distance(ankle);
        }
        info
    }
}
