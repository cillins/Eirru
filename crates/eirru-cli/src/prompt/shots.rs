//! One canonical shot per nonempty camera interval. A cue describes intention;
//! in its absence use only observable motions, never infer a story from an ID.
use super::{Role, Segment, number};
use eirru_core::{Animation, Document, Shot, VehicleKind};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct LocalEvent {
    frame: u32,
    time_s: f64,
    text: String,
}

#[derive(Serialize)]
pub(crate) struct ShotPrompt {
    pub index: usize,
    pub start_frame: u32,
    pub end_frame: u32,
    pub duration_s: f64,
    pub fps: u32,
    pub camera: String,
    pub subjects: Vec<String>,
    pub intent: String,
    pub events: Vec<LocalEvent>,
    pub text: String,
    pub short_text: String,
}

pub(super) fn label(text: &str) -> &str {
    text.trim().trim_end_matches('。')
}

/// Image prompts may mention the current event but never future events.
pub(crate) fn still_cue(doc: &Document, frame: Option<u32>, time: Option<f64>) -> Option<String> {
    let Document::Animated(a) = doc else {
        return None;
    };
    let frame = time
        .map(|t| {
            let n = (t * f64::from(a.fps())).round();
            let tick = if (t - n / f64::from(a.fps())).abs() < 1e-10 {
                n
            } else {
                (t * f64::from(a.fps())).floor()
            };
            (tick as u32).min(a.frame_count() - 1)
        })
        .or(frame)
        .unwrap_or_else(|| a.preview_frame());
    let cue = a
        .shots()
        .into_iter()
        .find(|s| (s.start_frame..s.end_frame).contains(&frame))?
        .cue?;
    let events = cue
        .events
        .iter()
        .filter(|e| e.frame == frame)
        .map(|e| label(&e.text))
        .collect::<Vec<_>>();
    Some(if events.is_empty() {
        label(&cue.intent).to_string()
    } else {
        events.join("，")
    })
}

#[derive(Default)]
struct Facts {
    flight: bool,
    slow_flight: bool,
    landed: bool,
    lean: bool,
    turned: bool,
    duck: bool,
    tuck: bool,
    released: [bool; 2],
    moving: bool,
}

pub(super) fn actions(a: &Animation, start: u32, end: u32) -> Vec<String> {
    let mut facts = a.rigs().map(|_| Facts::default()).collect::<Vec<_>>();
    if facts.is_empty() {
        return vec![];
    }
    let mut previous: Vec<_> = a
        .rig_motion(start.saturating_sub(1))
        .map(|(_, m)| m)
        .collect();
    for f in start..end {
        for (i, (_, m)) in a.rig_motion(f).enumerate() {
            let state = &mut facts[i];
            state.flight |= m.airborne;
            state.landed |= previous[i].airborne && !m.airborne;
            let rate = (m.motion_s - previous[i].motion_s) * f64::from(a.fps());
            state.slow_flight |= m.airborne && rate > 0. && rate < 0.75;
            state.moving |= m.speed_m_s.abs() > 0.1;
            state.lean |= m.bank_deg.abs() > 12.;
            state.turned |= m.look_deg.abs() > 90.;
            state.duck |= m.duck.abs() > 0.4;
            state.tuck |= m.tuck > 0.5;
            for (flag, weight) in state.released.iter_mut().zip(m.hand_weights) {
                *flag |= weight > 0.5;
            }
            previous[i] = m;
        }
    }
    let mut messages = Vec::new();
    for (r, state) in a.rigs().zip(facts) {
        let (vehicle, person, grip) = match r.kind {
            VehicleKind::Car => ("汽车", "汽车司机", "方向盘"),
            VehicleKind::Motorcycle => ("摩托车", "骑手", "车把"),
        };
        let mut moves = vec![];
        if state.lean {
            moves.push("车身侧倾");
        }
        if state.flight {
            moves.push(if state.slow_flight {
                "慢动作腾空"
            } else {
                "腾空"
            });
        }
        if state.landed {
            moves.push("落地回弹");
        }
        if moves.is_empty() {
            moves.push(if state.moving {
                "按参考路线行驶"
            } else {
                "停在原位"
            });
        }
        let mut message = format!("{vehicle}{}", moves.join("，"));
        if r.height_m.is_some() {
            let mut gestures = Vec::<String>::new();
            if state.turned {
                gestures.push("回头看向后方".into());
            }
            if state.duck {
                gestures.push("俯身侧避".into());
            }
            if state.tuck {
                gestures.push("压低上身".into());
            }
            for (flag, hand) in state.released.into_iter().zip(["左手", "右手"]) {
                if flag {
                    gestures.push(format!("{hand}离开{grip}"));
                }
            }
            if gestures.is_empty() {
                gestures.push(
                    if state.moving {
                        "随车身自然调整重心"
                    } else {
                        "保持坐姿"
                    }
                    .into(),
                );
            }
            message.push_str(&format!("，{person}{}", gestures.join("，")));
        }
        if !messages.contains(&message) {
            messages.push(message);
        }
    }
    messages
}

fn camera(a: &Animation, shot: Shot<'_>) -> String {
    let (Some(first), Some(last)) = (
        a.frame_camera(shot.start_frame),
        a.frame_camera(shot.end_frame - 1),
    ) else {
        return "保留参考片的构图与运镜".into();
    };
    let axis = (glam::Vec3::from(first.target) - glam::Vec3::from(first.eye)).normalize();
    let mut phrases = vec![if axis.y < -0.88 {
        "从上方俯拍"
    } else if axis.y < -0.39 {
        "以高位俯视起镜"
    } else if axis.y > 0.25 {
        "以仰拍起镜"
    } else {
        "保留起幅构图"
    }];
    let rise = last.eye[1] - first.eye[1];
    if rise.abs() > 1.0 {
        phrases.push(if rise > 0. {
            "机位升高"
        } else {
            "机位降低"
        });
    }
    let zoom = last.fov_y_deg - first.fov_y_deg;
    if zoom.abs() > 4. {
        phrases.push(if zoom > 0. {
            "视野展开"
        } else {
            "视野收窄"
        });
    }
    phrases.push("跟随参考片的运镜节奏");
    phrases.join("，")
}

fn fallback(a: &Animation, shot: Shot<'_>, segments: &[Segment]) -> String {
    let fps = f64::from(a.fps());
    let mut lines = segments
        .iter()
        .filter(|s| {
            s.start_s < f64::from(shot.end_frame) / fps
                && s.end_s > f64::from(shot.start_frame) / fps
        })
        .map(|s| s.text.clone())
        .collect::<Vec<_>>();
    lines.extend(actions(a, shot.start_frame, shot.end_frame));
    if lines.is_empty() {
        lines.push("保持画面中各主体的相对位置、朝向与运动轨迹".into());
    }
    lines.join("。")
}

pub(super) fn compile(
    a: &Animation,
    roles: &[Role],
    direction: &str,
    color: bool,
) -> (Vec<Segment>, Vec<ShotPrompt>) {
    let shots = a.shots();
    let split = shots.len() > 1 || shots[0].cue.is_some();
    let base = if shots.iter().all(|s| s.cue.is_some()) {
        Vec::new()
    } else {
        super::events::describe(a, roles, split)
    };
    if !split {
        return (base, vec![]);
    }
    let fps = f64::from(a.fps());
    let highlights = shots.iter().any(|s| s.cue.is_some_and(|c| c.highlight));
    let mut segments = Vec::new();
    let mut guides = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for shot in shots {
        let Shot {
            index,
            start_frame,
            end_frame,
            cue,
        } = shot;
        // Shot-local role positions must follow the cut, not the film's opening.
        let focused = |id: &str| {
            cue.is_none_or(|c| c.subjects.is_empty() || c.subjects.iter().any(|s| s == id))
        };
        let has_actor = roles.iter().any(|r| focused(&r.id));
        let has_rider = a
            .rigs()
            .any(|r| r.height_m.is_some() && r.bones.values().any(|v| focused(v)));
        let direction = if cue.is_some_and(|c| !c.subjects.is_empty()) && !has_actor && !has_rider {
            "保留主体比例和前后遮挡，按成片要求补全材质与光线，忽略白模配色。"
        } else {
            direction
        };
        let identity = if !has_actor {
            String::new()
        } else {
            a.sample_frame(start_frame)
                .map(|sample| {
                    let mut current = super::composition::roles(&sample.scene, a.duel(), color);
                    current.retain(|r| focused(&r.id));
                    super::composition::identity(&current, true)
                })
                .unwrap_or_default()
        };
        let camera = camera(a, shot);
        let duration_s = f64::from(end_frame - start_frame) / fps;
        let intent = cue
            .map(|c| label(&c.intent).to_string())
            .unwrap_or_else(|| fallback(a, shot, &base));
        let mut description = intent.clone();
        let mut events = Vec::new();
        let mut short = intent.clone();
        for e in cue.into_iter().flat_map(|c| &c.events) {
            let frame = e.frame - start_frame;
            let time_s = f64::from(frame) / fps;
            let text = label(&e.text).to_string();
            if frame == 0 {
                description.push_str(&format!("。开镜时，{text}"));
            } else {
                description.push_str(&format!("。镜内 {} 秒，{text}", number(time_s)));
            }
            short.push_str(&format!("，{text}"));
            events.push(LocalEvent {
                frame,
                time_s,
                text,
            });
        }
        let brief = if highlights && !cue.is_some_and(|c| c.highlight) {
            String::new()
        } else if cue.is_none() {
            // Generated instructions can stay constant across many cuts.
            // Keep each distinct action once, without pruning authored beats.
            short
                .split('。')
                .filter(|line| seen.insert((*line).to_owned()))
                .collect::<Vec<_>>()
                .join("。")
        } else {
            short.clone()
        };
        segments.push(Segment {
            start_s: f64::from(start_frame) / fps,
            end_s: f64::from(end_frame) / fps,
            text: format!("第 {index} 镜，{description}"),
            brief: Some(brief),
        });
        let text = format!(
            "{} 秒，单个连续镜头。{camera}。{identity}\n{description}。\n{direction}",
            number(duration_s)
        );
        let short_text = format!("{identity}{short}。保留构图与动作时机，按成片设定补全外观。");
        guides.push(ShotPrompt {
            index,
            start_frame,
            end_frame,
            duration_s,
            fps: a.fps(),
            camera,
            subjects: cue.map(|c| c.subjects.clone()).unwrap_or_default(),
            intent,
            events,
            text,
            short_text,
        });
    }
    (segments, guides)
}
