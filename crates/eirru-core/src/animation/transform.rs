//! Hierarchical rigid-body animation. JSON carries only authored tracks. The
//! compiled plan stores parent-first bindings, never a mutable current pose.
use super::{
    Action, Animation, Motion, RigSample, TIRE_RADIUS_RATIO, Timeline,
    autorig::Solver,
    keyframe::{self, Curve, Key},
};
use crate::{Object, Scene, SceneError, rotation_xyz, validation::finite};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Track {
    pub(super) target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pivot: Option<[f32; 3]>,
    keys: Vec<TransformKey>,
}

impl Track {
    pub(super) fn sync_times(&mut self, fps: u32) {
        for key in &mut self.keys {
            keyframe::sync_time(&mut key.time_s, fps);
        }
    }
}

fn one() -> f32 {
    1.
}
fn shown() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransformKey {
    time_s: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "zero_angles")]
    rotation_deg: [f32; 3],
    #[serde(default = "one", skip_serializing_if = "unit_scale")]
    scale: f32,
    #[serde(default = "shown", skip_serializing_if = "is_visible")]
    visible: bool,
    #[serde(default, skip_serializing_if = "Curve::is_linear")]
    interpolation: Curve,
}
fn zero_angles(r: &[f32; 3]) -> bool {
    *r == [0.; 3]
}
fn unit_scale(s: &f32) -> bool {
    *s == 1.
}
fn is_visible(v: &bool) -> bool {
    *v
}
impl Key for TransformKey {
    fn time(&self) -> f64 {
        self.time_s
    }
    fn curve(&self) -> Curve {
        self.interpolation
    }
}

/// The composed transform applied to the target's authored geometry.
/// The pivot is in world space. The quaternion is in x, y, z, w order.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct TransformSample {
    pub pivot: [f32; 3],
    pub rotation_xyzw: [f32; 4],
    pub scale: f32,
    pub visible: bool,
    #[serde(skip)]
    pub(super) last_jump_s: f64,
    /// Rig metadata is for the local renderer. Pose exports already carry bindings.
    #[serde(skip)]
    pub rig_part: Option<super::autorig::RigPart>,
}
impl TransformSample {
    pub fn rotation(&self) -> Quat {
        Quat::from_array(self.rotation_xyzw)
    }
    fn point(&self, offset: Vec3) -> Vec3 {
        Vec3::from(self.pivot) + self.rotation() * (offset * self.scale)
    }
}

#[derive(Debug)]
enum Source {
    Rig(usize),
    Track(usize),
}

#[derive(Debug)]
struct Binding {
    source: Source,
    slot: usize,
    parent: Option<usize>,
    pivot: Vec3,
    rest_rotation: Quat,
    rest_scale: f32,
    radius: f32,
    min_side: f32,
    // Distance along the actual, sampled world path, including parent motion.
    travel: Vec<f32>,
    jumps: Vec<f64>,
}

impl Binding {
    /// Check the complete hierarchy, including requests for times between
    /// encoded samples, before sending a matrix or normal to the renderer.
    fn check_pose(
        &self,
        pose: &TransformSample,
        origin: Vec3,
        distance: f32,
        object: &Object,
    ) -> Result<(), SceneError> {
        let radius = self.radius * pose.scale;
        let wheel_ok = match object {
            Object::Car { size, .. } => {
                (distance / (size[1] * pose.scale * TIRE_RADIUS_RATIO)).is_finite()
            }
            _ => true,
        };
        if !origin.is_finite()
            || !wheel_ok
            || !(Vec3::from(pose.pivot).abs() + Vec3::splat(radius)).is_finite()
            || !distance.is_finite()
            || !(self.min_side * pose.scale).recip().is_finite()
            || !(pose.scale * self.rest_scale).is_finite()
        {
            let reason = "composed transform is outside the numerical range";
            return Err(match self.source {
                Source::Track(i) => problem(i, "keys", reason),
                Source::Rig(i) => {
                    SceneError::new("INVALID_RIG", format!("timeline.rigs[{i}]"), reason)
                }
            });
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub(super) struct Plan {
    nodes: Vec<Binding>,
    by_slot: BTreeMap<usize, usize>,
    pub(super) rigs: Vec<Solver>,
}

fn problem(i: usize, field: &str, why: &str) -> SceneError {
    SceneError::new(
        "INVALID_TRANSFORM",
        format!("timeline.transforms[{i}].{field}"),
        why,
    )
}
impl Plan {
    pub(super) fn compile(
        scene: &Scene,
        timeline: &Timeline,
        ids: &HashMap<&str, usize>,
        clips: &BTreeMap<usize, Vec<usize>>,
        count: u32,
    ) -> Result<Self, SceneError> {
        let mut plan = Self {
            rigs: Solver::compile_all(scene, timeline, ids, clips, count)?,
            ..Self::default()
        };
        // A bone is a valid parent for a user track. Bind its mesh first, in
        // precisely the same order that the solver emits the world poses.
        for (i, rig) in plan.rigs.iter().enumerate() {
            for &slot in &rig.slots {
                plan.by_slot.insert(slot, plan.nodes.len());
                plan.nodes.push(Binding {
                    source: Source::Rig(i),
                    slot,
                    parent: None,
                    pivot: Vec3::ZERO,
                    rest_rotation: Quat::IDENTITY,
                    rest_scale: 1.,
                    radius: 0.,
                    min_side: f32::INFINITY,
                    travel: Vec::new(),
                    jumps: Vec::new(),
                });
            }
        }
        let rig_count = plan.nodes.len();
        let tracks = &timeline.transforms;
        if tracks.is_empty() {
            return Ok(plan);
        }
        let mut names = HashMap::new();
        for (i, track) in tracks.iter().enumerate() {
            let Some(&slot) = ids.get(track.target.as_str()) else {
                return Err(SceneError::new(
                    "UNKNOWN_TARGET",
                    format!("timeline.transforms[{i}].target"),
                    "use a box, car or whole instance ID",
                ));
            };
            if matches!(scene.objects[slot], Object::Mannequin { .. }) {
                return Err(problem(
                    i,
                    "target",
                    "mannequins use action clips; build custom joints from boxes or instances",
                ));
            }
            if names.insert(track.target.as_str(), i).is_some()
                || clips.contains_key(&slot)
                || plan.contains(slot)
            {
                return Err(SceneError::new(
                    "TIME_CONFLICT",
                    format!("timeline.transforms[{i}].target"),
                    "a target cannot have multiple tracks or be controlled by both a track and a clip or rig",
                ));
            }
            let path = format!("timeline.transforms[{i}]");
            if let Some(p) = track.pivot {
                finite(&format!("{path}.pivot"), p)?;
            }
            keyframe::validate_times(&track.keys, &format!("{path}.keys"), timeline.duration_s)?;
            for (j, k) in track.keys.iter().enumerate() {
                let here = format!("{path}.keys[{j}]");
                if let Some(p) = k.at {
                    finite(&format!("{here}.at"), p)?;
                }
                finite(&format!("{here}.rotation_deg"), k.rotation_deg)?;
                if !(k.scale > 0. && k.scale.is_finite()) {
                    return Err(problem(
                        i,
                        &format!("keys[{j}].scale"),
                        "scale must be finite and positive",
                    ));
                }
            }
        }
        // Iterative topological sort also handles deep or out-of-order hierarchies.
        let mut children = vec![vec![]; tracks.len()];
        let mut queue = VecDeque::new();
        for (i, track) in tracks.iter().enumerate() {
            if let Some(parent) = &track.parent {
                if let Some(&node) = ids
                    .get(parent.as_str())
                    .and_then(|slot| plan.by_slot.get(slot))
                {
                    queue.push_back((i, Some(node)));
                    continue;
                }
                let j = *names
                    .get(parent.as_str())
                    .ok_or_else(|| problem(i, "parent", "unknown parent track"))?;
                children[j].push(i);
            } else {
                queue.push_back((i, None));
            }
        }
        while let Some((i, parent)) = queue.pop_front() {
            let track = &tracks[i];
            let slot = ids[track.target.as_str()];
            let pivot = track.pivot.map_or_else(|| scene.pivot(slot), Vec3::from);
            let (rest_rotation, rest_scale) = match scene.owner(slot) {
                Some(idx) => {
                    let inst = &scene.instances[idx];
                    (Quat::from_rotation_y(inst.yaw_deg.to_radians()), inst.scale)
                }
                None => (scene.objects[slot].orientation(), 1.),
            };
            let node = plan.nodes.len();
            plan.by_slot.insert(slot, node);
            plan.nodes.push(Binding {
                source: Source::Track(i),
                slot,
                parent,
                pivot,
                rest_rotation,
                rest_scale,
                radius: 0.,
                min_side: f32::INFINITY,
                travel: Vec::new(),
                jumps: track
                    .keys
                    .windows(2)
                    .filter(|p| matches!(p[0].interpolation, Curve::Step))
                    .map(|p| p[1].time_s)
                    .collect(),
            });
            for &next in &children[i] {
                queue.push_back((next, Some(node)));
            }
        }
        if plan.nodes.len() != rig_count + tracks.len() {
            let i = tracks
                .iter()
                .position(|k| !plan.contains(ids[k.target.as_str()]))
                .unwrap();
            return Err(problem(i, "parent", "cyclic transform hierarchy"));
        }
        Ok(plan)
    }

    pub(super) fn contains(&self, slot: usize) -> bool {
        self.by_slot.contains_key(&slot)
    }

    fn evaluate(
        &self,
        tracks: &[Track],
        t: f64,
        poses: &mut Vec<TransformSample>,
    ) -> Vec<RigSample> {
        poses.clear();
        let rigs = self.rigs.iter().map(|rig| rig.evaluate(t, poses)).collect();
        for node in &self.nodes[poses.len()..] {
            let Source::Track(index) = node.source else {
                unreachable!()
            };
            let track = &tracks[index];
            let (a, b, u) = keyframe::bracket(&track.keys, t);
            let at = |k: &TransformKey| k.at.map_or(node.pivot, Vec3::from);
            let mut pivot = at(a).lerp(at(b), u);
            // Interpolate unwrapped degrees so 0 -> 720 really spins twice.
            let angles = Vec3::from(a.rotation_deg).lerp(b.rotation_deg.into(), u);
            let mut rotation = rotation_xyz(angles.to_array());
            let mut scale = a.scale * (1. - u) + b.scale * u;
            let mut visible = a.visible;
            let n = node.jumps.partition_point(|&s| s <= t);
            let mut last_jump_s = if n == 0 { 0. } else { node.jumps[n - 1] };
            if let Some(index) = node.parent {
                let p = poses[index];
                let binding = &self.nodes[index];
                pivot = p.point(binding.rest_rotation * (pivot * binding.rest_scale));
                rotation = p.rotation() * binding.rest_rotation * rotation;
                scale *= p.scale * binding.rest_scale;
                visible &= p.visible;
                last_jump_s = last_jump_s.max(p.last_jump_s);
            }
            poses.push(TransformSample {
                pivot: pivot.to_array(),
                rotation_xyzw: rotation.normalize().to_array(),
                scale,
                visible,
                last_jump_s,
                rig_part: None,
            });
        }
        rigs
    }

    /// Fixed light bounds include every encoded sample plus the exact endpoint.
    /// A radius includes each part even as an off-centre hinge swings.
    pub(super) fn prepare(
        &mut self,
        scene: &Scene,
        timeline: &Timeline,
        count: u32,
        low: &mut Vec3,
        high: &mut Vec3,
    ) -> Result<(), SceneError> {
        if self.nodes.is_empty() {
            return Ok(());
        }
        for (i, obj) in scene.objects.iter().enumerate() {
            let Some(&j) = self.by_slot.get(&scene.controller(i)) else {
                continue;
            };
            let size = match obj {
                Object::Box { size, .. } | Object::Car { size, .. } => Vec3::from(*size),
                _ => unreachable!(),
            };
            let binding = &mut self.nodes[j];
            let radius = obj.origin().distance(binding.pivot)
                + size.length()
                    * if matches!(obj, Object::Car { .. }) {
                        1.
                    } else {
                        0.5
                    };
            binding.radius = binding.radius.max(radius);
            binding.min_side = binding.min_side.min(size.min_element());
        }
        for node in &mut self.nodes {
            node.travel.reserve_exact(count as usize + 1);
        }
        let mut poses = Vec::with_capacity(self.nodes.len());
        let mut last = vec![Vec3::ZERO; self.nodes.len()];
        for f in 0..=count {
            let time = if f == count {
                timeline.duration_s
            } else {
                f as f64 / timeline.fps as f64
            };
            self.evaluate(&timeline.transforms, time, &mut poses);
            for (j, (binding, pose)) in self.nodes.iter_mut().zip(&poses).enumerate() {
                let origin = pose.point(scene.pivot(binding.slot) - binding.pivot);
                let distance = if f == 0 {
                    0.
                } else {
                    let step = if pose.last_jump_s > (f - 1) as f64 / timeline.fps as f64 {
                        0.
                    } else {
                        origin.distance(last[j])
                    };
                    binding.travel.last().unwrap() + step
                };
                binding.check_pose(pose, origin, distance, &scene.objects[binding.slot])?;
                let radius = Vec3::splat(binding.radius * pose.scale);
                let center = Vec3::from(pose.pivot);
                *low = low.min(center - radius);
                *high = high.max(center + radius);
                binding.travel.push(distance);
                last[j] = origin;
            }
        }
        Ok(())
    }

    pub(super) fn position(&self, animation: &Animation, slot: usize, t: f64) -> Option<Vec3> {
        let &j = self.by_slot.get(&slot)?;
        let mut poses = Vec::with_capacity(self.nodes.len());
        self.evaluate(&animation.timeline.transforms, t, &mut poses);
        Some(poses[j].point(animation.base.pivot(slot) - self.nodes[j].pivot))
    }

    pub(super) fn apply(
        &self,
        animation: &Animation,
        scene: &mut Scene,
        t: f64,
    ) -> Result<Vec<RigSample>, SceneError> {
        if self.nodes.is_empty() {
            return Ok(Vec::new());
        }
        let mut poses = Vec::with_capacity(self.nodes.len());
        let rigs = self.evaluate(&animation.timeline.transforms, t, &mut poses);
        let tick = t * animation.fps() as f64;
        let f = (tick.floor() as usize).min(animation.count as usize);
        for (b, pose) in self.nodes.iter().zip(poses) {
            let slot = b.slot;
            let origin = pose.point(animation.base.pivot(slot) - b.pivot);
            let delta = b.travel.get(f + 1).map_or(0., |next| *next - b.travel[f]);
            let travel_m = b.travel[f] + delta * (tick - f as f64) as f32;
            b.check_pose(&pose, origin, travel_m, &scene.objects[slot])?;
            let mut wheel_angle_rad = None;
            let mut forward = None;
            if let Some(index) = scene.owner(slot) {
                let instance = &mut scene.instances[index];
                instance.at = origin.to_array();
                instance.scale *= pose.scale;
                instance.animated_rotation = Some(pose.rotation());
                for part in instance.slots.clone() {
                    if let Object::Box { center, size, .. } = &mut scene.objects[part] {
                        *center = pose.point(Vec3::from(*center) - b.pivot).to_array();
                        *size = (Vec3::from(*size) * pose.scale).to_array();
                    }
                }
            } else {
                match &mut scene.objects[slot] {
                    Object::Box { center, size, .. } => {
                        *center = origin.to_array();
                        *size = (Vec3::from(*size) * pose.scale).to_array();
                    }
                    Object::Car { ground, size, .. } => {
                        *ground = origin.to_array();
                        *size = (Vec3::from(*size) * pose.scale).to_array();
                        forward = Some((pose.rotation() * b.rest_rotation * Vec3::Z).to_array());
                        wheel_angle_rad = Some(travel_m / (size[1] * TIRE_RADIUS_RATIO));
                    }
                    _ => unreachable!(),
                }
            }
            scene.motions.insert(
                slot,
                Motion {
                    id: animation.base.target_name(slot).to_owned(),
                    clip: None,
                    action: Action::Transform,
                    position: origin.to_array(),
                    forward,
                    speed_m_s: delta * animation.fps() as f32,
                    travel_m,
                    pose: None,
                    performed: None,
                    wheel_angle_rad,
                    transform: Some(pose),
                },
            );
        }
        Ok(rigs)
    }
}
