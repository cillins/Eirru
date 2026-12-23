//! Paired, time-addressable stunt blocking. The root clips own the camera and
//! feet. Both performers solve towards a common world-space contact only after
//! their stances, shoulder turns and weight transfers have been evaluated.
use super::{
    ACTION_HEAD_RADIUS, Animation, FIST_RADIUS, Pose, Rig, arm_centers, ik::balance, smooth,
};
use crate::{Object, Scene, SceneError};
use glam::{Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    Right,
    Left,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    #[default]
    Block,
    Duck,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    High,
    Body,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub at_s: f64,
    pub attacker: String,
    pub hand: Hand,
    #[serde(default)]
    pub response: Response,
    #[serde(default)]
    pub target: Target,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duel {
    pub actors: [String; 2],
    pub start_s: f64,
    pub end_s: f64,
    pub beats: Vec<Beat>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ArmIk {
    pub shoulder_xyzw: [f32; 4],
    pub elbow_xyzw: [f32; 4],
}

fn invalid(path: impl AsRef<str>, msg: impl Into<String>) -> SceneError {
    SceneError::new(
        "INVALID_DUEL",
        format!("timeline.duel.{}", path.as_ref()),
        msg,
    )
}

impl Duel {
    pub(super) fn check(
        &self,
        scene: &Scene,
        ids: &HashMap<&str, usize>,
        duration: f64,
    ) -> Result<[usize; 2], SceneError> {
        if self.actors[0] == self.actors[1] {
            return Err(invalid("actors", "expected two distinct actors"));
        }
        let mut pair = [0; 2];
        for (i, id) in self.actors.iter().enumerate() {
            let index = ids
                .get(id.as_str())
                .copied()
                .filter(|&j| matches!(scene.objects()[j], Object::Mannequin { .. }))
                .ok_or_else(|| invalid(format!("actors[{i}]"), "expected an existing mannequin"))?;
            pair[i] = index;
        }
        if !(0. <= self.start_s && self.start_s < self.end_s && self.end_s <= duration) {
            return Err(invalid("end_s", "guard interval must lie inside the shot"));
        }
        if !(1..=64).contains(&self.beats.len()) {
            return Err(invalid("beats", "expected 1 to 64 exchanges"));
        }
        let mut previous = None;
        for (i, b) in self.beats.iter().enumerate() {
            if !self.actors.contains(&b.attacker) {
                return Err(invalid(
                    format!("beats[{i}].attacker"),
                    "attacker must belong to the pair",
                ));
            }
            if !(self.start_s + 0.4..=self.end_s - 0.4).contains(&b.at_s)
                || previous.is_some_and(|p: f64| b.at_s - p < 0.24 - 1e-8)
            {
                return Err(invalid(
                    format!("beats[{i}].at_s"),
                    "allow 0.4 s at both ends and at least 0.24 s between ordered beats",
                ));
            }
            if b.response == Response::Duck && b.target != Target::High {
                return Err(invalid(
                    format!("beats[{i}].response"),
                    "duck requires a high line",
                ));
            }
            previous = Some(b.at_s);
        }
        Ok(pair)
    }

    /// The time envelope vanishes at the midpoint between successive beats,
    /// including when the attacker changes. All controls can be scrubbed.
    fn cue(&self, t: f64, hold: bool) -> Cue<'_> {
        let j = self.beats.partition_point(|beat| beat.at_s < t);
        let i = if j == self.beats.len()
            || (j > 0 && t - self.beats[j - 1].at_s < self.beats[j].at_s - t)
        {
            j - 1
        } else {
            j
        };
        let beat = &self.beats[i];
        let dt = t - beat.at_s;
        let before = if i == 0 {
            0.36
        } else {
            ((beat.at_s - self.beats[i - 1].at_s) * 0.5).min(0.36)
        };
        let after = self
            .beats
            .get(i + 1)
            .map_or(0.38, |next| ((next.at_s - beat.at_s) * 0.5).min(0.38));
        let u = (dt / if dt < 0. { before } else { after }).clamp(-1., 1.);
        let ease = |x| smooth(x) as f32;
        Cue {
            beat,
            striker: usize::from(beat.attacker == self.actors[1]),
            // When the shot cuts on guard, keep the stance through the last frame.
            weight: ease((t - self.start_s) / 0.4)
                * if hold {
                    1.
                } else {
                    ease((self.end_s - t) / 0.4)
                },
            load: ease((u + 1.) / 0.42) * ease(-u / 0.58),
            extend: ease((u + 0.70) / 0.70) * ease((1. - u) / 0.94),
            drive: ease((u + 0.88) / 0.83) * ease(1. - u),
            receive: ease((u + 0.74) / 0.71) * ease((1. - u) / 0.8),
            evade: ease((u + 0.98) / 0.76) * ease((1. - u) / 0.67),
            recoil: ease((u + 0.18) / 0.48) * ease((1. - u) / 0.7),
        }
    }

    pub(super) fn apply(
        &self,
        scene: &mut Scene,
        pair: [usize; 2],
        t: f64,
        duration: f64,
    ) -> Result<(), SceneError> {
        let hold = self.end_s == duration;
        if t <= self.start_s || (!hold && t >= self.end_s) {
            return Ok(());
        }
        let cue = self.cue(t, hold);
        let mut actors = pair.map(|idx| Fighter::new(scene, idx));
        let separation = (actors[1].root - actors[0].root).with_y(0.);
        let axis = separation
            .try_normalize()
            .ok_or_else(|| invalid("actors", format!("overlapping roots at {t:.4} s")))?;
        for (i, f) in actors.iter_mut().enumerate() {
            f.prepare(if i == 0 { axis } else { -axis }, &cue, i == cue.striker, t);
        }
        let strike = cue.striker;
        let block = 1 - strike;
        let hand = usize::from(cue.beat.hand == Hand::Left);
        let a = &actors[strike];
        let b = &actors[block];
        let from = a.shoulder(hand);
        let to = b.shoulder(1 - hand);
        let clear = (a.scale + b.scale) * FIST_RADIUS;
        let mut targets = actors.each_ref().map(Fighter::guard);
        let delta = (to - from).with_y(0.);
        let line = delta.try_normalize().unwrap_or(a.forward);
        let elevation = match cue.beat.target {
            Target::High => 0.115,
            Target::Body => -0.176,
        };
        let strike_target = if cue.beat.response == Response::Duck {
            // Aim through the defender's former head position, not at their
            // dipping head. The fist clears it before guard is recovered.
            let dy = (b.root.y + 1.565 * b.scale - from.y).clamp(0.17 * a.scale, 0.34 * a.scale);
            let reach = ((0.533 * a.scale).powi(2) - dy * dy).sqrt();
            let aim = (b.root - from)
                .with_y(0.)
                .try_normalize()
                .unwrap_or(a.forward);
            from + aim * reach + Vec3::Y * dy
        } else {
            // Both wrist goals must lie inside their reach spheres. Leave
            // a slight elbow bend even at maximum extension.
            let [s, e, w] = arm_centers(1.);
            let reach = s.distance(e) + e.distance(w) - 0.008;
            let y = from.y + elevation * a.scale;
            let limit = |f: &Fighter, shoulder: Vec3| {
                ((reach * f.scale).powi(2) - (y - shoulder.y).powi(2))
                    .max(0.)
                    .sqrt()
            };
            let gap = delta.length() - clear;
            let length = (gap * 0.70).max(gap - limit(b, to)).min(limit(a, from));
            let at = (from + line * length).with_y(y);
            targets[block][1 - hand] =
                targets[block][1 - hand].lerp(at + line * clear, cue.receive);
            at
        };
        let chamber = targets[strike][hand] - a.forward * cue.load * 0.076 * a.scale;
        targets[strike][hand] = chamber.lerp(strike_target, cue.extend);
        for ((idx, mut f), hands) in pair.into_iter().zip(actors).zip(targets) {
            f.pose.arm_ik = Some(std::array::from_fn(|i| {
                f.solve_arm(i, hands[i], cue.weight)
            }));
            scene.motions.get_mut(&idx).unwrap().performed = Some(f.pose);
        }
        Ok(())
    }
}

struct Cue<'a> {
    beat: &'a Beat,
    striker: usize,
    weight: f32,
    load: f32,
    extend: f32,
    drive: f32,
    receive: f32,
    evade: f32,
    recoil: f32,
}

struct Fighter {
    pose: Pose,
    root: Vec3,
    rotation: Quat,
    scale: f32,
    forward: Vec3,
}

impl Fighter {
    fn new(scene: &Scene, idx: usize) -> Self {
        let Object::Mannequin {
            height,
            feet,
            forward,
            ..
        } = scene.objects()[idx]
        else {
            unreachable!()
        };
        let rotation = Quat::from_rotation_y(forward[0].atan2(forward[2]));
        Self {
            pose: scene.motion(idx).unwrap().render_pose().unwrap().clone(),
            root: feet.into(),
            rotation,
            scale: height / 1.8,
            forward: rotation * Vec3::Z,
        }
    }

    fn prepare(&mut self, dir: Vec3, c: &Cue<'_>, attacking: bool, t: f64) {
        let aim = self.rotation.conjugate() * dir;
        let angle = aim.x.atan2(aim.z).clamp(-1.25, 1.25);
        self.forward = self.rotation * Quat::from_rotation_y(angle) * Vec3::Z;
        let w = c.weight;
        let sign = if c.beat.hand == Hand::Right { 1. } else { -1. };
        let (punch, load, catch, dip, rebound) = if attacking {
            (c.drive, c.load, 0., 0., 0.)
        } else if c.beat.response == Response::Duck {
            (0., 0., 0., c.evade, 0.)
        } else {
            (0., 0., c.receive, 0., c.recoil)
        };
        let low = if c.beat.target == Target::Body {
            punch
        } else {
            0.
        };
        let twist = sign * (0.45 * punch - 0.27 * load + 0.18 * catch - 0.13 * rebound);
        let sway = (t as f32 * 5.8 + self.root.x * 2.2).sin();
        let p = &mut self.pose;
        let scale = self.scale;
        let shift = 0.056 * punch - 0.042 * load - 0.04 * catch - 0.065 * rebound;
        p.pelvis_offset_m[0] += scale * w * (0.022 * sway + 0.065 * dip * sign + aim.x * shift);
        p.pelvis_offset_m[2] += scale * w * aim.z * shift;
        let crouch =
            0.099 + 0.012 * sway + 0.034 * load + 0.029 * rebound + 0.23 * dip + 0.06 * low;
        p.pelvis_offset_m[1] -= w * (crouch * scale + p.pelvis_offset_m[1] * 0.75);
        p.pelvis_yaw_rad += w * (angle * 0.35 + 0.38 * twist);
        p.chest_yaw_rad += w * (angle + twist + 0.08 * sway);
        let body = p.body.get_or_insert_with(Default::default);
        body.chest_pitch_rad +=
            w * (0.102 + 0.118 * punch - 0.135 * catch - 0.19 * rebound + 0.36 * dip + 0.12 * low);
        body.chest_roll_rad +=
            w * (0.043 * sway + sign * (0.13 * dip + 0.057 * load - 0.044 * punch));
        body.gaze_yaw_rad += w * angle;
        balance(p, w, scale * 1.8);
    }

    fn rig(&self) -> Rig<'_> {
        Rig::new(&self.pose, self.scale * 1.8)
    }

    fn shoulder(&self, i: usize) -> Vec3 {
        self.root + self.rotation * self.rig().torso(arm_centers([-1., 1.][i])[0]) * self.scale
    }

    fn head(&self) -> Vec3 {
        let rig = self.rig();
        let point = Rig::NECK + rig.neck() * (Vec3::Y * (1.8 - ACTION_HEAD_RADIUS) - Rig::NECK);
        self.root + self.rotation * rig.torso(point) * self.scale
    }

    fn guard(&self) -> [Vec3; 2] {
        let side = Vec3::Y.cross(self.forward);
        let center = (self.shoulder(0) + self.shoulder(1)) * 0.5;
        [-1., 1.].map(|s| {
            center
                + self.scale
                    * (self.forward * (0.224 + 0.043 * s)
                        + side * (0.142 * s)
                        + Vec3::Y * (0.077 + 0.047 * s))
        })
    }

    fn solve_arm(&self, i: usize, goal: Vec3, weight: f32) -> ArmIk {
        let side = [-1., 1.][i];
        let rig = self.rig();
        let [s, e, w] = arm_centers(side);
        let upper = e - s;
        let lower = w - e;
        // In chest space solve the triangle in the plane selected by an
        // outward, downward elbow pole. Clamp reach, never stretch bones.
        let inv = (self.rotation * rig.chest()).conjugate();
        let delta = inv * (goal - self.shoulder(i)) / self.scale;
        let dir = delta.try_normalize().unwrap_or(Vec3::Z);
        let a = upper.length();
        let b = lower.length();
        let d = delta.length().clamp((a - b).abs() + 0.003, a + b - 0.002);
        let along = (a * a - b * b + d * d) / (2. * d);
        let pole = vec3(side * 0.44, -1., -0.22);
        let outward = pole
            .reject_from_normalized(dir)
            .try_normalize()
            .unwrap_or_else(|| dir.any_orthonormal_vector());
        let elbow = dir * along + outward * (a * a - along * along).max(0.).sqrt();
        let shoulder = Quat::from_rotation_arc(upper.normalize(), elbow.normalize());
        let forearm = Quat::from_rotation_arc(
            lower.normalize(),
            shoulder.conjugate() * (dir * d - elbow).normalize(),
        );
        ArmIk {
            shoulder_xyzw: rig
                .shoulder(side, i)
                .slerp(shoulder, weight)
                .normalize()
                .to_array(),
            elbow_xyzw: rig.elbow(i).slerp(forearm, weight).normalize().to_array(),
        }
    }
}

impl Animation {
    pub(super) fn check_contacts(&self) -> Result<(), SceneError> {
        let Some(duel) = self.duel() else {
            return Ok(());
        };
        for (i, beat) in duel.beats.iter().enumerate() {
            let sample = self.sample_time(beat.at_s)?;
            let actors = self
                .pair
                .unwrap()
                .map(|index| Fighter::new(&sample.scene, index));
            let attacker = usize::from(duel.actors[1] == beat.attacker);
            let a = &actors[attacker];
            let b = &actors[1 - attacker];
            let hand = usize::from(beat.hand == Hand::Left);
            let wrist = |f: &Fighter, j: usize| {
                let side = [-1., 1.][j];
                let [s, e, w] = arm_centers(side);
                let rig = f.rig();
                f.shoulder(j)
                    + f.rotation
                        * rig.chest()
                        * rig.shoulder(side, j)
                        * (e - s + rig.elbow(j) * (w - e))
                        * f.scale
            };
            let distance = a.root.distance(b.root) / (a.scale + b.scale);
            let error = (wrist(a, hand).distance(wrist(b, 1 - hand))
                - FIST_RADIUS * (a.scale + b.scale))
                .abs();
            let overhead = wrist(a, hand).y
                - b.head().y
                - a.scale * FIST_RADIUS
                - b.scale * ACTION_HEAD_RADIUS;
            if beat.response == Response::Duck && overhead < 0.012 {
                return Err(invalid(
                    format!("beats[{i}].at_s"),
                    "duck needs a clear line above the head",
                ));
            }
            if !(0.355..=0.70).contains(&distance)
                || (beat.response == Response::Block && error > 0.001)
            {
                return Err(invalid(
                    format!("beats[{i}].at_s"),
                    format!(
                        "unreachable exchange at {:.3} s (spacing {:.3} m, glove gap {:.3} m), check spacing and facing",
                        beat.at_s,
                        a.root.distance(b.root),
                        error
                    ),
                ));
            }
        }
        Ok(())
    }
}
