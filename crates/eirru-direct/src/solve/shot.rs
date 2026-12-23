use super::layout::{Layout, direction};
use crate::{
    Intent, Issue, Kind, Movement, Result, Sequence, SlopeMode, Story, Template, TravelAxis, View,
};
use eirru_core::Camera;
use glam::{Vec3, vec3};
use serde_json::{Value, json};

fn displacement(seq: &Sequence) -> Vec3 {
    seq.distance_m
        * match seq.axis {
            TravelAxis::Horizontal if seq.right_to_left => -Vec3::X,
            TravelAxis::Horizontal => Vec3::X,
            TravelAxis::Forward => Vec3::Z,
            TravelAxis::Backward => -Vec3::Z,
        }
}

fn across(seq: &Sequence) -> Vec3 {
    let metres = seq.slope.and_then(|s| s.across_m).unwrap_or(0.);
    displacement(seq).normalize_or_zero().cross(Vec3::Y) * metres
}

/// The same terrain data is persisted in the resolved scene and used by
/// IK, the preview, movie export, MCP inspection and offline replay.
pub(super) fn terrain(plan: &Intent, poses: &Layout) -> Result<Option<eirru_core::Terrain>> {
    let Some(seq) = &plan.sequence else {
        return Ok(None);
    };
    let Some(slope) = seq.slope else {
        return Ok(None);
    };
    if seq.story != Story::Traverse
        || plan.world.template != Template::Studio
        || plan.entities.len() != 1
        || !plan
            .entity(&seq.subject)
            .is_some_and(|e| e.kind == Kind::Actor)
    {
        return Err(Issue::new(
            "UNSUPPORTED_STORY",
            "sequence.slope",
            "自动坡路镜头需要一位行走的人物和空场地",
        ));
    }
    if !slope.grade.is_finite() || slope.grade == 0. || slope.grade.abs() > 0.60 {
        return Err(Issue::new(
            "INVALID_TERRAIN",
            "sequence.slope.grade",
            "坡度绝对值应大于 0 且不超过 60%",
        ));
    }
    if slope
        .across_m
        .is_some_and(|m| !(0.05..=80.).contains(&m.abs()) || slope.mode == SlopeMode::Crest)
    {
        return Err(Issue::new(
            "INVALID_TERRAIN",
            "sequence.slope.across_m",
            "横穿距离应为 0.05 到 80 米，仅支持单向坡路和折返",
        ));
    }
    let d = seq.distance_m;
    let dir = displacement(seq).normalize_or_zero();
    let lateral = across(seq);
    let start = poses[&seq.subject].origin + lateral * 0.5;
    let edge = (poses[&seq.subject].size.y * 0.45).max(0.8);
    let g = slope.grade;
    let mut profile = if slope.mode == SlopeMode::Crest {
        vec![
            [-4., 0.],
            [0., 0.],
            [0.45 * d, 0.45 * d * g],
            [0.55 * d, 0.45 * d * g],
            [d, 0.],
            [d + 4., 0.],
        ]
    } else {
        let h = (d + edge) * g;
        vec![
            [-4. - edge, -edge * g],
            [-edge, -edge * g],
            [d + edge, h],
            [d + edge + 4., h],
        ]
    };
    for p in &mut profile {
        p[1] += start.y
    }
    Ok(Some(eirru_core::Terrain {
        origin_xz: [start.x, start.z],
        direction_xz: [dir.x, dir.z],
        width_m: 5. + lateral.length(),
        profile_m: profile,
        markers_m: None,
    }))
}

pub(super) fn camera(p: &Intent, layout: &Layout) -> Result<Camera> {
    if let Some(fixed) = &p.shot.camera {
        return Ok(fixed.clone());
    }
    let shot = &p.shot;
    let [width, height] = p.resolution;
    let aspect = width as f32 / height.max(1) as f32;
    let fov = shot.fov_y_deg.unwrap_or(42.);
    let mut axis = direction(shot.view);
    let mut target = vec3(0., 1.04, 1.05);
    let mut distance: f32 = 5.65;
    let mut elevation = 1.53;
    let street = p.world.template == Template::Street;
    let mut auto_fit = true;
    if street {
        target = vec3(0., 0.96, -p.world.road_width_m * 0.5);
        distance = 7.45;
        elevation = 1.85;
        auto_fit = false;
        if p.sequence.is_none() {
            auto_fit = true;
            if let Some(e) = p
                .entities
                .iter()
                .find(|e| e.kind == Kind::Actor)
                .or_else(|| p.entities.first())
            {
                target = layout[&e.id].origin + Vec3::Y * 0.96;
            }
        }
    }
    if let Some(seq) = &p.sequence {
        let pose = layout
            .get(&seq.subject)
            .ok_or_else(|| Issue::new("UNKNOWN_TARGET", "sequence.subject", "运动主体不存在"))?;
        if seq.story == Story::Crossing {
            target = vec3(0.20, 1., 2.90);
            axis = vec3(0.09, 0., 3.9).normalize();
            elevation = 1.55;
            distance = 3.9;
        } else if matches!(shot.movement, Movement::Follow | Movement::Orbit) {
            auto_fit = false;
            target = pose.origin + Vec3::Y * pose.size.y * 0.52;
            distance = if p.entity(&seq.subject).is_some_and(|e| e.kind == Kind::Car) {
                6.38
            } else {
                3.59
            };
        } else if seq.story == Story::Traverse && seq.axis != TravelAxis::Horizontal {
            target = pose.origin + displacement(seq) * 0.5 + Vec3::Y * pose.size.y * 0.52;
            distance = distance.max(seq.distance_m * 0.5 + 3.5);
        } else if seq.story == Story::Traverse {
            target = vec3(0., pose.size.y * 0.52, pose.origin.z);
            distance = distance.max(
                (seq.distance_m + pose.size.z + 0.6)
                    / (1.6 * aspect * (fov.to_radians() * 0.5).tan()),
            );
        }
        if let Some(slope) = seq.slope
            && !matches!(shot.movement, Movement::Follow | Movement::Orbit)
        {
            let rise = slope.grade
                * seq.distance_m
                * if slope.mode == SlopeMode::Crest {
                    0.45
                } else {
                    1.
                };
            let lateral = across(seq);
            target = pose.origin
                + (displacement(seq) + lateral) * 0.5
                + Vec3::Y * (pose.size.y * 0.52 + rise * 0.5);
            elevation = (target.y + 0.58).max(0.25);
            let span = (pose.size.y + rise.abs()) * 0.56 + 0.24;
            let depth = (axis.dot(displacement(seq)).abs() + axis.dot(lateral).abs()) * 0.5;
            let right = Vec3::Y.cross(axis);
            let half_width = (right.dot(displacement(seq)).abs() + right.dot(lateral).abs()) * 0.5;
            let extent = span.max((half_width + 0.65) / aspect);
            distance = distance.max(depth + extent / (fov.to_radians() * 0.5).tan());
        }
        if shot.view == View::Behind && seq.story != Story::Crossing {
            axis = -pose.forward;
        }
    } else if shot.view == View::Behind
        && let Some(subject) = p
            .entities
            .iter()
            .find(|e| e.kind == Kind::Actor)
            .or_else(|| p.entities.first())
    {
        let pose = layout[&subject.id];
        axis = -pose.forward;
        target = pose.origin + Vec3::Y * pose.size.y * 0.52;
        auto_fit = false;
        distance = 3.7;
    }
    if matches!(shot.view, View::Left | View::Right) {
        axis = direction(shot.view);
    }
    if shot.view == View::High {
        elevation = 4.25;
    }
    let overhead = shot.view == View::Overhead;
    if overhead {
        target.y = 0.;
        if street
            && p.sequence
                .as_ref()
                .is_some_and(|s| s.story == Story::Crossing)
        {
            target = vec3(0., 0., (3.25 - p.world.road_width_m) * 0.5);
        }
        elevation = if street {
            (p.world.road_width_m + 5.) * 1.65
        } else {
            8.0
        };
    }
    if let Some(h) = shot.height_m {
        elevation = h;
    }
    if let Some(d) = shot.distance_m {
        distance = d;
    }
    if !(0.2..=80.).contains(&elevation)
        || !(0.35..=100.).contains(&distance)
        || !(10.0..=110.).contains(&fov)
    {
        return Err(Issue::new(
            "INVALID_SHOT",
            "shot",
            "请检查相机高度、距离与视场角（10°–110°）",
        ));
    }
    // Fit once, and keep the chosen camera in intent for subsequent edits.
    if auto_fit && shot.distance_m.is_none() && !overhead {
        let slope = (0.5 * fov.to_radians()).tan();
        let right = Vec3::Y.cross(axis);
        for e in &p.entities {
            let pose = layout[&e.id];
            let relative = pose.origin - target;
            let z = relative.dot(axis) + pose.radius(axis);
            let x = relative.dot(right).abs() + pose.radius(right) + 0.19;
            let y = (pose.origin.y + pose.size.y - target.y).max(target.y) + 0.18;
            distance = distance.max(z + (x / (aspect * slope)).max(y / slope));
        }
    }
    if shot.view == View::Behind
        && shot.distance_m.is_none()
        && !street
        && axis.z < 0.
        && p.sequence.as_ref().is_none_or(|s| s.slope.is_none())
    {
        let back = if p.world.template == Template::Doorway {
            -2.90
        } else {
            -4.20
        };
        distance = distance.min((target.z - back) / (-axis.z));
        if distance < 0.35 {
            return Err(Issue::new(
                "INVALID_SHOT",
                "shot.view",
                "主体后方没有足够的拍摄空间",
            ));
        }
    }
    let eye = if overhead {
        target + Vec3::Y * elevation
    } else {
        target + axis * distance + Vec3::Y * (elevation - target.y)
    };
    Ok(Camera {
        eye: eye.to_array(),
        target: target.to_array(),
        up: if overhead {
            [0., 0., -1.]
        } else {
            [0., 1., 0.]
        },
        fov_y_deg: fov,
        near: 0.05,
        far: 160.,
    })
}

pub(super) fn timeline(p: &Intent, seq: &Sequence, poses: &Layout) -> Result<Value> {
    let d = seq.duration_s;
    if !d.is_finite() || d <= 0. || d > 300. || seq.fps == 0 || seq.fps > 120 {
        return Err(Issue::new(
            "INVALID_TIMING",
            "sequence",
            "时长应在 0–300 秒内，帧率应在 1–120 之间",
        ));
    }
    let subject = p
        .entity(&seq.subject)
        .ok_or_else(|| Issue::new("UNKNOWN_TARGET", "sequence.subject", "镜头所指的主体不存在"))?;
    if let Some(other) = &seq.opponent
        && (seq.story != Story::Crossing
            || other == &seq.subject
            || !p.entity(other).is_some_and(|e| e.kind == Kind::Actor))
    {
        return Err(Issue::new(
            "INVALID_STORY",
            "sequence.opponent",
            "双人打斗需要在过街镜头中指定另一位人物",
        ));
    }
    let pose = poses[&seq.subject];
    let camera = match p.shot.movement {
        Movement::Fixed => json!({"mode":"fixed"}),
        Movement::Follow => {
            json!({"mode":"follow","subject":subject.id,"lag_s":0.10_f64.min(d*0.05)})
        }
        Movement::Dolly => json!({"mode":"dolly","distance_m":p.shot.dolly_m.unwrap_or(1.0)}),
        Movement::Orbit if !matches!(subject.kind, Kind::Actor | Kind::Car) => {
            // Composite props contain several primitives. The initial camera
            // already targets the prop's centre, which stays fixed in world space.
            json!({"mode":"orbit","degrees":p.shot.orbit_deg.unwrap_or(90.)})
        }
        Movement::Orbit => {
            json!({"mode":"orbit","subject":subject.id,"degrees":p.shot.orbit_deg.unwrap_or(90.)})
        }
    };
    let mut clips = Vec::new();
    let mut preview = d * 0.5;
    match seq.story {
        Story::Crossing => {
            if subject.kind != Kind::Actor || p.world.template != Template::Street {
                return Err(Issue::new(
                    "INVALID_STORY",
                    "sequence",
                    "过街需要街道和行人",
                ));
            }
            let mut cars = p.entities.iter().filter(|e| e.kind == Kind::Car);
            let Some(car) = cars.next() else {
                if seq.opponent.is_some() {
                    return Err(Issue::new(
                        "INVALID_STORY",
                        "sequence.opponent",
                        "双人过街镜头需要一辆车控制让行节奏",
                    ));
                }
                return Ok(
                    json!({"fps":seq.fps,"duration_s":d,"preview_s":preview,"camera":camera,
                    "clips":[{"id":"cross","target":subject.id,"action":"walk","start_s":0.,"end_s":d,
                    "to":[0.,pose.origin.y,-p.world.road_width_m-0.3]}]}),
                );
            };
            if cars.next().is_some() {
                return Err(Issue::new(
                    "AMBIGUOUS_TARGET",
                    "sequence",
                    "过街让行目前只支持一辆车",
                ));
            }
            let vehicle = poses[&car.id];
            let length = vehicle.origin.x.abs() * 2.;
            let speed = seq.car_speed_m_s.unwrap_or(f64::from(length) / (0.375 * d));
            if !speed.is_finite() || speed <= 0. {
                return Err(Issue::new(
                    "INVALID_FACTOR",
                    "sequence.car_speed_m_s",
                    "车速必须为正数",
                ));
            }
            let t = |seconds: f64| d * seconds / 8.;
            let pass = t(2.8);
            preview = pass;
            let half_time = f64::from(length) * 0.5 / speed;
            if pass - half_time < 0. || pass + half_time > d {
                return Err(Issue::new(
                    "TIME_CONFLICT",
                    "sequence.car_speed_m_s",
                    format!(
                        "保持 {:.3} 秒经过路口时，车速过慢。请提高车速或延长镜头",
                        pass
                    ),
                ));
            }
            let drive = json!({"id":"drive","target":car.id,"action":"move","start_s":pass-half_time,"end_s":pass+half_time,
                       "to":[-vehicle.origin.x,vehicle.origin.y,vehicle.origin.z]});
            if let Some(other) = &seq.opponent {
                return Ok(super::duel::crossing(p, seq, poses, other, camera, drive));
            }
            let who = &subject.id;
            let sign = if seq.right_to_left { -1.0 } else { 1.0 };
            clips.extend([
                json!({"id":"approach","target":who,"action":"walk","start_s":0,"end_s":t(2.),"to":[0.,pose.origin.y,0.25],"ramp_s":t(0.22)}),
                drive,
                json!({"id":"wait","target":who,"action":"stop","start_s":t(2.),"end_s":t(2.15)}),
                json!({"id":"look_in","target":who,"action":"turn","start_s":t(2.15),"end_s":t(2.48),"forward":[-0.6*sign,0.,-0.8]}),
                json!({"id":"watch","target":who,"action":"idle","start_s":t(2.48),"end_s":t(2.68)}),
                json!({"id":"look_out","target":who,"action":"turn","start_s":t(2.68),"end_s":t(3.22),"forward":[0.58*sign,0.,-0.81]}),
                json!({"id":"face_road","target":who,"action":"turn","start_s":t(3.22),"end_s":t(3.58),"forward":[0.,0.,-1.]}),
                json!({"id":"hold","target":who,"action":"stop","start_s":t(3.58),"end_s":t(3.7)}),
                json!({"id":"cross","target":who,"action":"walk","start_s":t(3.7),"end_s":d,"to":[0.,pose.origin.y,-p.world.road_width_m-0.3],
                       "ramp_s":t(0.25),"after_clear":{"clip":"drive","margin_m":0.45}}),
            ]);
        }
        Story::Traverse => {
            if !matches!(subject.kind, Kind::Actor | Kind::Car)
                || !(0.05..=80.).contains(&seq.distance_m)
            {
                return Err(Issue::new(
                    "INVALID_STORY",
                    "sequence",
                    "直线行驶或步行需要人物或汽车及有效路程",
                ));
            }
            let end = pose.origin + displacement(seq);
            super::layout::check_path(p, poses, &subject.id, end)?;
            if !(0.0..d).contains(&seq.stop_s) {
                return Err(Issue::new(
                    "TIME_CONFLICT",
                    "sequence.stop_s",
                    "停留时长必须非负且小于镜头时长",
                ));
            }
            let finish = d - seq.stop_s;
            let action = if subject.kind == Kind::Actor {
                "walk"
            } else {
                "move"
            };
            if let Some(slope) = seq.slope
                && let Some(m) = slope.across_m
            {
                let lateral = across(seq);
                let back = slope.mode == SlopeMode::Return;
                let legs = if back { 2. } else { 1. };
                let turn = 0.90_f64.min(finish * 0.12);
                let run = f64::from(seq.distance_m * slope.grade.hypot(1.));
                let leg = (finish - legs * turn) * run / (legs * run + f64::from(m.abs()));
                let across_end = if back { finish - leg - turn } else { finish };
                let ramp = 0.35_f64.min(leg * 0.3);
                let cross_ramp = 0.35_f64.min((across_end - leg - turn) * 0.3);
                clips.extend([
                    json!({"id":"travel","target":subject.id,"action":"walk","start_s":0,"end_s":leg,"ramp_s":ramp,"to":end.to_array()}),
                    json!({"id":"turn-across","target":subject.id,"action":"turn","start_s":leg,"end_s":leg+turn,"forward":lateral.normalize().to_array()}),
                    json!({"id":"across","target":subject.id,"action":"walk","start_s":leg+turn,"end_s":across_end,"ramp_s":cross_ramp,"to":(end+lateral).to_array()})
                ]);
                if back {
                    clips.extend([
                        json!({"id":"turn-back","target":subject.id,"action":"turn","start_s":across_end,"end_s":finish-leg,"forward":(-displacement(seq).normalize()).to_array()}),
                        json!({"id":"return","target":subject.id,"action":"walk","start_s":finish-leg,"end_s":finish,"ramp_s":ramp,"to":(pose.origin+lateral).to_array()})
                    ]);
                }
            } else if seq.slope.is_some_and(|s| s.mode == SlopeMode::Return) {
                let turn_s = 1.55_f64.min(finish * 0.25);
                let leg = (finish - turn_s) * 0.5;
                let ramp = 0.36_f64.min(leg * 0.3);
                clips.extend([
                    json!({"id":"travel","target":subject.id,"action":"walk","start_s":0,"end_s":leg,"ramp_s":ramp,"to":end.to_array()}),
                    json!({"id":"turn","target":subject.id,"action":"turn","start_s":leg,"end_s":leg+turn_s,"forward":(-displacement(seq).normalize()).to_array()}),
                    json!({"id":"return","target":subject.id,"action":"walk","start_s":leg+turn_s,"end_s":finish,"ramp_s":ramp,"to":pose.origin.to_array()})
                ]);
            } else {
                clips.push(json!({"id":"travel","target":subject.id,"action":action,"start_s":0,"end_s":finish,"ramp_s":0.20_f64.min(finish*0.2),"to":end.to_array()}));
            }
            if seq.stop_s > 0. && subject.kind == Kind::Actor {
                clips.push(json!({"id":"stop","target":subject.id,"action":"stop","start_s":finish,"end_s":d}));
            }
        }
        Story::Hold => {
            if subject.kind == Kind::Actor {
                clips.push(json!({"id":"breathe","target":subject.id,"action":"idle","start_s":0,"end_s":d}));
            }
        }
    }
    Ok(json!({"fps":seq.fps,"duration_s":d,"preview_s":preview,"camera":camera,"clips":clips}))
}
