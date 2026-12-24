//! Describe the solved intervals in director terms. Camera and performance
//! decisions are read from the same document as the video, not a preset clock.
use super::{
    Role, Segment,
    composition::{has_door, subject},
    number,
};
use eirru_core::{
    Action, Animation, CameraMode, Object, ResolvedClip, Response, Scene, VehicleKind,
};
use glam::Vec3;

fn span(start_s: f64, end_s: f64, text: impl Into<String>) -> Segment {
    Segment {
        start_s,
        end_s,
        text: text.into(),
        brief: None,
    }
}

fn screen_direction(scene: &Scene, c: &ResolvedClip) -> &'static str {
    let camera = scene.camera();
    let front = (Vec3::from(camera.target) - Vec3::from(camera.eye)).normalize();
    let right = front.cross(camera.up.into()).normalize_or_zero();
    let delta = (Vec3::from(c.to) - Vec3::from(c.from)).normalize_or_zero();
    let across = delta.dot(right);
    if across > 0.6 {
        "从左向右"
    } else if across < -0.6 {
        "从右向左"
    } else if delta.dot(front) > 0.6 {
        "朝画面深处"
    } else if delta.dot(front) < -0.6 {
        "朝镜头方向"
    } else {
        ""
    }
}

fn is_car(scene: &Scene, id: &str) -> bool {
    scene
        .objects()
        .iter()
        .any(|o| matches!(o,Object::Car{id:car,..} if car==id))
}

fn street(a: &Animation, roles: &[Role]) -> Option<Vec<Segment>> {
    let scene = a.base();
    let stripe = scene
        .loose_objects()
        .iter()
        .find(|o| o.id().starts_with("road.crosswalk_") || o.id().starts_with("crosswalk_"))?;
    let bar = scene
        .loose_objects()
        .iter()
        .any(|o| o.id().starts_with("bar.") || o.id() == "left_bartop");
    // Identify a path through the markings, even if a clip was renamed or
    // the two actors' tracks were reordered. Other walks keep their own cues.
    let Object::Box { size, .. } = stripe else {
        return None;
    };
    let crossing = a.clips().iter().find(|c| {
        if !matches!(c.action, Action::Walk | Action::Shuffle)
            || a.duel().is_some_and(|d| c.target != d.actors[0])
        {
            return false;
        }
        let p = stripe.origin();
        let t = (p.z - c.from[2]) / (c.to[2] - c.from[2]);
        (0.0..=1.0).contains(&t)
            && (c.from[0] + t * (c.to[0] - c.from[0]) - p.x).abs() <= size[0] * 0.5
    })?;
    let who = subject(scene, roles, &crossing.target);
    let approach = a.clips().iter().find(|c| {
        c.action == Action::Walk && c.target == crossing.target && c.end_s <= crossing.start_s
    });
    let drive = a
        .clips()
        .iter()
        .find(|c| c.action == Action::Move && is_car(scene, &c.target));
    let leave = if bar { "走出酒吧，" } else { "" };
    let (Some(approach), Some(drive)) = (approach, drive) else {
        if drive.is_none() && approach.is_none() && a.clips().len() == 1 {
            return Some(vec![span(
                crossing.start_s,
                crossing.end_s,
                format!("{who}{leave}沿斑马线走到街道对面"),
            )]);
        }
        return None;
    };
    // Intersect the actual vehicle path with the centreline of the crossing.
    // Invert the motion profile, including a possible ease-in or ease-out.
    let fraction = (f64::from(stripe.origin().x) - f64::from(drive.from[0]))
        / (f64::from(drive.to[0]) - f64::from(drive.from[0]));
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let pass = drive.arrival(fraction);
    if !(approach.end_s..crossing.start_s).contains(&pass) {
        return None;
    }
    let direction = if a.camera_mode() == CameraMode::Orbit {
        ""
    } else {
        screen_direction(scene, drive)
    };
    let speed = number(f64::from(drive.length_m) / (drive.end_s - drive.start_s));
    let traffic = format!(
        "汽车{direction}驶过，约第 {} 秒经过斑马线中央，车速约 {speed} 米/秒",
        number(pass)
    );
    let mut first = if bar {
        format!("{who}从酒吧走到路边")
    } else {
        format!("{who}走到路边")
    };
    let wait;
    let cross;
    if let Some(d) = a.duel() {
        let rival = roles.iter().find(|r| r.id == d.actors[1])?;
        let side = match rival.initial_position {
            "左侧" => "从左侧",
            "右侧" => "从右侧",
            _ => "",
        };
        if a.clips()
            .iter()
            .any(|c| c.target == rival.id && c.action == Action::Walk && c.end_s <= approach.end_s)
        {
            first.push_str(&format!("，{}{side}迎上来拦住去路", rival.label));
        }
        let mut curb = d
            .beats
            .iter()
            .filter(|b| b.at_s >= approach.end_s && b.at_s < crossing.start_s);
        wait = if let Some(beat) = curb.next() {
            let actor = subject(scene, roles, &beat.attacker);
            let other = if d.actors[0] == beat.attacker {
                &d.actors[1]
            } else {
                &d.actors[0]
            };
            let counter = if curb.any(|b| b.attacker == *other) {
                "后反击"
            } else {
                ""
            };
            let reaction = if beat.response == Response::Duck {
                "俯身闪开"
            } else {
                "格挡"
            };
            format!(
                "两人停在路边近身交手，{actor}先出拳，{}{reaction}{counter}",
                subject(scene, roles, other)
            )
        } else {
            "两人在路边对峙".to_owned()
        };
        let over = d
            .beats
            .iter()
            .any(|b| b.at_s >= crossing.start_s && b.at_s <= crossing.end_s);
        cross = if over {
            "车尾通过后，两人沿斑马线边交手边移动到街对面，最后保持戒备".to_owned()
        } else {
            "车尾通过后，两人沿斑马线移到街对面".to_owned()
        };
    } else {
        let turn = a.clips().iter().any(|c| {
            c.target == crossing.target
                && c.action == Action::Turn
                && c.start_s >= approach.end_s
                && c.end_s <= crossing.start_s
        });
        let watch = if turn { "，转头观察来车" } else { "" };
        wait = format!("{who}停在路边让车先行{watch}");
        cross = format!("车尾通过后，{who}再起步，沿斑马线走到街对面");
    }
    let mut pause = span(
        approach.end_s,
        crossing.start_s,
        format!("{wait}。{traffic}"),
    );
    pause.brief = Some(format!("{wait}，汽车{direction}驶过"));
    Some(vec![
        span(approach.start_s, approach.end_s, first),
        pause,
        span(crossing.start_s, crossing.end_s, cross),
    ])
}

fn slope(scene: &Scene, c: &ResolvedClip) -> Option<&'static str> {
    let terrain = scene.terrain()?;
    let begin = terrain.run(c.from.into());
    let end = terrain.run(c.to.into());
    let y0 = terrain.sample(begin).0;
    let y1 = terrain.sample(end).0;
    let (lo, hi) = terrain
        .profile_m
        .iter()
        .filter(|[x, _]| *x > begin.min(end) && *x < begin.max(end))
        .fold((y0.min(y1), y0.max(y1)), |(lo, hi), [_, y]| {
            (lo.min(*y), hi.max(*y))
        });
    Some(if hi > y0.max(y1) + 0.02 {
        "先上坡，越过坡顶后下坡"
    } else if lo < y0.min(y1) - 0.02 {
        "先下坡，经过低处后上坡"
    } else if y1 - y0 > 0.02 {
        "沿坡上行"
    } else if y0 - y1 > 0.02 {
        "沿坡下行"
    } else if terrain.sample(begin).1.abs() > 0.01 {
        "横穿坡面"
    } else {
        return None;
    })
}

fn turn(c: &ResolvedClip) -> &'static str {
    let (Some(from), Some(to)) = (c.from_forward, c.to_forward) else {
        return "原地转身";
    };
    let start = Vec3::from(from).normalize_or_zero();
    let end = Vec3::from(to).normalize_or_zero();
    if start.dot(end) < -0.93 {
        "转身面向来路"
    } else if start.cross(end).y < -0.02 {
        "向右转身"
    } else if start.cross(end).y > 0.02 {
        "向左转身"
    } else {
        "调整朝向"
    }
}

pub(super) fn describe(a: &Animation, roles: &[Role]) -> Vec<Segment> {
    let scene = a.base();
    let scripted = street(a, roles);
    let has_script = scripted.is_some();
    let mut clips = a.clips().iter().collect::<Vec<_>>();
    clips.sort_by(|c, d| c.start_s.total_cmp(&d.start_s));
    let mut events = scripted.unwrap_or_default();
    for c in clips {
        if has_script && !scene.instances().iter().any(|v| v.id == c.target) {
            continue;
        }
        let who = subject(scene, roles, &c.target);
        let direction = if a.camera_mode() == CameraMode::Orbit {
            ""
        } else {
            screen_direction(scene, c)
        };
        let action = match c.action {
            Action::Idle => "留在原位".to_owned(),
            Action::Stop => "停下，保持原位".to_owned(),
            Action::Turn => turn(c).to_owned(),
            Action::Walk if has_door(scene) && c.from[2] * c.to[2] < 0. => {
                format!("{direction}穿过门洞")
            }
            Action::Walk => {
                if let Some(s) = slope(scene, c) {
                    format!("{direction}{s}")
                } else {
                    format!("{direction}行走")
                }
            }
            Action::Move if is_car(scene, &c.target) => format!("{direction}行驶"),
            Action::Move => format!("{direction}移动"),
            Action::Transform => "按参考片中的轨迹和姿态运动".to_owned(),
            Action::Shuffle => format!("{direction}侧步移动"),
        };
        events.push(span(c.start_s, c.end_s, format!("{who}{action}")));
    }
    if !has_script && let Some(duel) = a.duel() {
        let first = &duel.beats[0];
        let who = subject(scene, roles, &first.attacker);
        events.push(span(
            duel.start_s,
            duel.end_s,
            format!("甲乙近身交手，{who}率先出手，双方自然攻防"),
        ));
    }
    if a.rigs().next().is_some() {
        let mut message = String::from("保持参考片中的车辆路线、转向、速度变化和动作时机");
        if a.rigs()
            .any(|r| r.kind == VehicleKind::Motorcycle && r.height_m.is_some())
        {
            message.push_str("，骑手随摩托车调整重心，手臂和膝盖自然屈伸");
        }
        if a.rigs()
            .any(|r| r.kind == VehicleKind::Car && r.height_m.is_some())
        {
            message.push_str("，汽车司机随方向盘转动双手，肩背随车身惯性移动");
        }
        events.push(span(0., a.duration_s(), message));
    } else if !has_script && a.transform_targets().next().is_some() {
        events.push(span(
            0.,
            a.duration_s(),
            "跟随参考片中物体的路径、转向和部件动作，保持动作时序",
        ));
    }
    events.sort_by(|c, d| c.start_s.total_cmp(&d.start_s));
    if events.is_empty() {
        events.push(span(0., a.duration_s(), "保持各主体的相对位置和构图关系"));
    }
    events
}
