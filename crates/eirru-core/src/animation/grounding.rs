//! Review the evaluated world-space joints, independently of the authored
//! control channels. Track material points on the shoe, never ankle travel.
use super::{Animation, leg_centers};
use crate::{Object, Scene};
use glam::{Quat, Vec3};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
struct Lock {
    footprint: Vec3,
    local: Vec3,
    world: Vec3,
}

#[derive(Debug, Default, Serialize)]
pub struct Grounding {
    pub supported_frames: u32,
    pub double_support_frames: u32,
    pub locked_samples: u32,
    pub max_locked_drift_mm: f32,
    pub max_support_error_mm: f32,
    pub max_landmark_penetration_mm: f32,
    pub max_leg_length_error_mm: f32,
    #[serde(skip)]
    locks: [Option<Lock>; 2],
}

impl Animation {
    pub(super) fn measure_grounding(
        &self,
        scene: &Scene,
        report: &mut BTreeMap<String, Grounding>,
    ) {
        let actors = scene
            .objects()
            .iter()
            .filter(|o| matches!(o, Object::Mannequin { .. }));
        for (actor, object) in scene.joints().zip(actors) {
            let Object::Mannequin {
                feet,
                height,
                forward,
                ..
            } = object
            else {
                unreachable!()
            };
            if actor.pose.feet[0].ik.is_none() {
                continue;
            }
            let g = report.entry(actor.id).or_default();
            let heading = Quat::from_rotation_y(forward[0].atan2(forward[2]));
            let gap = |p| self.floor.gap(scene.terrain(), p, feet[1], *height) * 1000.;
            let mut count = 0;
            for (i, s) in actor.sides.iter().enumerate() {
                let foot = actor.pose.feet[i];
                let Some(ik) = foot.ik else { continue };
                let [hip, knee, ankle] = [s.hip_m, s.knee_m, s.ankle_m].map(Vec3::from);
                let [h, k, a] = leg_centers([-1., 1.][i]);
                for (len, rest) in [
                    (hip.distance(knee), h.distance(k)),
                    (knee.distance(ankle), k.distance(a)),
                ] {
                    g.max_leg_length_error_mm = g
                        .max_leg_length_error_mm
                        .max((len - rest * height / 1.8).abs() * 1000.);
                }
                for p in [s.heel_m, s.toe_m] {
                    g.max_landmark_penetration_mm =
                        g.max_landmark_penetration_mm.max(-gap(p.into()));
                }
                if !foot.planted {
                    g.locks[i] = None;
                    continue;
                }
                count += 1;
                let local = Vec3::from(ik.sole_point_m);
                let world = |p| ankle + heading * (foot.rotation() * p);
                let point = world(local);
                g.max_support_error_mm = g.max_support_error_mm.max(gap(point).abs());
                // On pressure transfer (heel → sole → toe, or a ridge)
                // start a new lock. During each lock compare to its first
                // frame, so gradual creep cannot hide in per-frame deltas.
                if let Some(lock) = g.locks[i]
                    && lock.footprint.distance(ik.footprint) < 1e-5
                    && lock.local.distance(local) < 1e-4
                {
                    g.locked_samples += 1;
                    g.max_locked_drift_mm = g
                        .max_locked_drift_mm
                        .max(world(lock.local).distance(lock.world) * 1000.);
                } else {
                    g.locks[i] = Some(Lock {
                        footprint: ik.footprint,
                        local,
                        world: point,
                    });
                }
            }
            g.supported_frames += u32::from(count > 0);
            g.double_support_frames += u32::from(count == 2);
        }
    }
}
