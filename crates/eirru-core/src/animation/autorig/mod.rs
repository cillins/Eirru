//! Vehicle and seated-human skeletons. The authored document contains only
//! the path, control gestures and rigid mesh bindings. Suspension history is
//! compiled once; the skeleton can then be posed at any time in any order.

mod drive;
mod rider;

use super::{Timeline, TransformSample, keyframe};
use crate::{Scene, SceneError};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VehicleKind {
    Motorcycle,
    Car,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bone {
    Body,
    FrontWheel,
    RearWheel,
    FrontFork,
    Swingarm,
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
    Steering,
    Pelvis,
    Torso,
    Head,
    UpperArmL,
    ForearmL,
    PalmL,
    UpperArmR,
    ForearmR,
    PalmR,
    ThighL,
    ShinL,
    BootL,
    ThighR,
    ShinR,
    BootR,
}

use Bone::*;

const RIDER: [Bone; 15] = [
    Pelvis, Torso, Head, UpperArmL, ForearmL, PalmL, UpperArmR, ForearmR, PalmR, ThighL, ShinL,
    BootL, ThighR, ShinR, BootR,
];

impl VehicleKind {
    fn wheels(self) -> &'static [(Bone, &'static str)] {
        match self {
            Self::Motorcycle => &[(FrontWheel, "front_wheel"), (RearWheel, "rear_wheel")],
            Self::Car => &[
                (FrontLeft, "front_left"),
                (FrontRight, "front_right"),
                (RearLeft, "rear_left"),
                (RearRight, "rear_right"),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RigSpec {
    pub(super) target: String,
    kind: VehicleKind,
    bones: BTreeMap<Bone, String>,
    path: Vec<drive::Waypoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height_m: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    controls: Vec<rider::Control>,
}

#[derive(Debug, Serialize)]
pub struct RigDescription {
    pub target: String,
    pub kind: VehicleKind,
    pub bones: BTreeMap<Bone, String>,
    pub height_m: Option<f32>,
    pub path_keys: usize,
    pub control_keys: usize,
}

/// Geometry is attached rigidly in bone-local coordinates. The local +Y
/// segment runs from 0 to 1 for limbs and takes its length from the skeleton.
#[derive(Clone, Copy, Debug)]
struct Pose {
    at: Vec3,
    q: Quat,
    scale: f32,
}
impl Pose {
    fn new(at: Vec3, q: Quat) -> Self {
        Self {
            at,
            q: q.normalize(),
            scale: 1.,
        }
    }
    fn point(self, p: Vec3) -> Vec3 {
        self.at + self.q * (p * self.scale)
    }
    fn child(self, p: Vec3, q: Quat) -> Self {
        Self::new(self.point(p), self.q * q)
    }
}

#[derive(Debug, Serialize)]
pub struct RigSample {
    pub target: String,
    pub speed_m_s: f32,
    pub steer_deg: f32,
    pub bank_deg: f32,
    pub suspension_pitch_deg: f32,
    pub compression_m: f32,
    pub airborne: bool,
    pub joints: BTreeMap<Bone, [f32; 3]>,
    pub wheels: Vec<WheelSample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rider: Option<RiderSample>,
}

#[derive(Debug, Serialize)]
pub struct WheelSample {
    pub bone: Bone,
    pub steer_deg: f32,
    pub spin_rad: f64,
    pub radius_m: f32,
    pub contact: Option<[f32; 3]>,
}

#[derive(Debug, Serialize)]
pub struct RiderSample {
    /// Paired values are always anatomical left, then right.
    pub grip_targets: [[f32; 3]; 2],
    pub foot_targets: [[f32; 3]; 2],
    pub grip_weight: [f32; 2],
    pub hand_error_m: [f32; 2],
    pub foot_error_m: [f32; 2],
    pub arm_lengths_m: [f32; 2],
    pub leg_lengths_m: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct RigPart {
    pub bone: Bone,
    pub kind: VehicleKind,
    pub keep_arms: bool,
    pub keep_legs: bool,
}

#[derive(Debug)]
pub(super) struct Solver {
    keep_arms: bool,
    keep_legs: bool,
    pub(super) description: RigDescription,
    pub(super) slots: Vec<usize>,
    motion: drive::Drive,
    rider: Option<rider::Rider>,
}

fn invalid(i: usize, field: &str, message: impl Into<String>) -> SceneError {
    SceneError::new(
        "INVALID_RIG",
        format!("timeline.rigs[{i}].{field}"),
        message,
    )
}

impl Solver {
    pub(super) fn compile_all(
        scene: &Scene,
        timeline: &Timeline,
        ids: &HashMap<&str, usize>,
        clips: &BTreeMap<usize, Vec<usize>>,
        count: u32,
    ) -> Result<Vec<Self>, SceneError> {
        let mut used = HashSet::new();
        let mut rigs = Vec::new();
        for (i, spec) in timeline.rigs.iter().enumerate() {
            let mut bones = spec.bones.clone();
            let wheels = spec.kind.wheels();
            if bones.insert(Body, spec.target.clone()).is_some() {
                return Err(invalid(
                    i,
                    "bones.body",
                    "the target is already the vehicle body",
                ));
            }
            let suspension = [FrontFork, Swingarm]
                .into_iter()
                .filter(|bone| spec.kind == VehicleKind::Motorcycle && bones.contains_key(bone));
            let expected = [Body, Steering]
                .into_iter()
                .chain(wheels.iter().map(|w| w.0))
                .chain(spec.height_m.into_iter().flat_map(|_| RIDER))
                .chain(suspension)
                .collect::<Vec<_>>();
            let mut slots = Vec::new();
            for role in &expected {
                if !bones.contains_key(role) {
                    return Err(invalid(i, "bones", format!("missing binding for {role:?}")));
                }
            }
            if bones.len() != expected.len() {
                return Err(invalid(
                    i,
                    "bones",
                    "unexpected bone for this vehicle or missing height_m",
                ));
            }
            for (&role, id) in &bones {
                let field = if role == Body { "target" } else { "bones" };
                let slot = *ids
                    .get(id.as_str())
                    .ok_or_else(|| invalid(i, field, format!("unknown instance {id}")))?;
                if !used.insert(slot) || clips.contains_key(&slot) {
                    return Err(invalid(i, field, format!("multiple controllers for {id}")));
                }
                let inst = &scene.instances()[scene.owner(slot).ok_or_else(|| {
                    invalid(i, field, format!("bind {id} to a local-space instance"))
                })?];
                if inst.at != [0.; 3] || inst.yaw_deg != 0. || inst.scale != 1. {
                    return Err(invalid(
                        i,
                        field,
                        format!(
                            "{id} must be in bind space at the origin with unit scale and zero yaw"
                        ),
                    ));
                }
                slots.push(slot);
            }
            // All slots have been checked above, including the body's instance.
            let body_slot = ids[spec.target.as_str()];
            let body = &scene.instances()[scene.owner(body_slot).unwrap()].asset;
            let anchor = |name: &str| {
                body.anchors
                    .get(name)
                    .map(|p| Vec3::from(p.position))
                    .filter(|p| p.length() < 100.)
                    .ok_or_else(|| {
                        invalid(
                            i,
                            "target",
                            format!("{} needs a local anchor {name} within 100 m", spec.target),
                        )
                    })
            };
            let motion = drive::Drive::compile(i, spec, timeline, count, &anchor)?;
            let rider = match spec.height_m {
                Some(h) => Some(rider::Rider::compile(i, spec, timeline, h, &anchor)?),
                None if spec.controls.is_empty() => None,
                None => {
                    return Err(invalid(
                        i,
                        "controls",
                        "a seated performer requires height_m",
                    ));
                }
            };
            // Keep silhouette continuity across cuts. Never hide a limb supporting
            // a prop, even while that prop is temporarily off screen.
            let attached = |roles: &[Bone]| {
                roles.iter().filter_map(|bone| bones.get(bone)).any(|id| {
                    timeline
                        .transforms
                        .iter()
                        .any(|t| t.parent.as_ref() == Some(id))
                })
            };
            let keep_arms = rider.as_ref().is_some_and(rider::Rider::has_gesture)
                || attached(&[UpperArmL, UpperArmR, ForearmL, ForearmR, PalmL, PalmR]);
            let keep_legs = attached(&[ThighL, ThighR, ShinL, ShinR, BootL, BootR]);
            rigs.push(Self {
                keep_arms,
                keep_legs,
                description: RigDescription {
                    kind: spec.kind,
                    target: spec.target.clone(),
                    bones,
                    height_m: spec.height_m,
                    path_keys: spec.path.len(),
                    control_keys: spec.controls.len(),
                },
                slots,
                motion,
                rider,
            });
        }
        Ok(rigs)
    }

    /// Append one world-space transform per bound mesh in binding order.
    /// Downstream user-authored tracks can parent props to any solved bone.
    pub(super) fn evaluate(&self, t: f64, poses: &mut Vec<TransformSample>) -> RigSample {
        let mut bones = BTreeMap::new();
        let state = self.motion.sample(t);
        let mut out = RigSample {
            target: self.description.target.clone(),
            speed_m_s: state.speed,
            steer_deg: state.steer.to_degrees(),
            bank_deg: state.bank.to_degrees(),
            suspension_pitch_deg: state.pitch.to_degrees(),
            compression_m: state.compression,
            airborne: state.airborne,
            joints: BTreeMap::new(),
            wheels: Vec::new(),
            rider: None,
        };
        self.motion.bind(&state, &mut bones, &mut out.wheels);
        if let Some(rider) = &self.rider {
            out.rider = Some(rider.solve(t, &state, &mut bones));
        }
        for bone in self.description.bones.keys() {
            let p = bones[bone];
            out.joints.insert(*bone, p.at.to_array());
            poses.push(TransformSample {
                pivot: p.at.to_array(),
                rotation_xyzw: p.q.to_array(),
                scale: p.scale,
                visible: true,
                last_jump_s: 0.,
                rig_part: Some(RigPart {
                    bone: *bone,
                    kind: self.description.kind,
                    keep_arms: self.keep_arms,
                    keep_legs: self.keep_legs,
                }),
            });
        }
        out
    }
}

/// Motion facts for prompt generation. These are controls and contact states,
/// independent of any role assigned to a prop by the author.
#[derive(Default)]
pub struct RigMotion {
    pub motion_s: f64,
    pub airborne: bool,
    pub bank_deg: f32,
    pub speed_m_s: f32,
    pub look_deg: f32,
    pub duck: f32,
    pub tuck: f32,
    pub hand_weights: [f32; 2],
}

impl Solver {
    pub(super) fn motion_at(&self, t: f64) -> RigMotion {
        let state = self.motion.sample(t);
        let mut motion = RigMotion {
            motion_s: state.clock,
            airborne: state.airborne,
            bank_deg: state.bank.to_degrees(),
            speed_m_s: state.speed,
            ..Default::default()
        };
        if let Some(rider) = &self.rider {
            rider.read_controls(t, &mut motion);
        }
        motion
    }
}
