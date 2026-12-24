use super::{Role, number};
use eirru_core::{Animation, Appearance, CameraMode, Duel, Object, Scene, VehicleKind};
use eirru_direct::{Intent, Kind, Side};
use glam::Vec3;

/// Project actor centres with the render camera. Keep a duel's narrative order
/// independent of scene ordering and palette collisions.
pub(super) fn roles(scene: &Scene, pair: Option<&Duel>, color: bool) -> Vec<Role> {
    let palette = eirru_render::cast_colors(scene);
    let mut cast = scene
        .objects()
        .iter()
        .filter_map(|o| {
            let Object::Mannequin { id, height, .. } = o else {
                return None;
            };
            let point = o.origin() + Vec3::Y * (*height * 0.5);
            let screen = scene.project(point.into()).map(|[x, y]| {
                [
                    x / scene.output().width as f32,
                    y / scene.output().height as f32,
                ]
            });
            let rank = pair
                .and_then(|d| d.actors.iter().position(|v| v == id))
                .unwrap_or(2);
            Some((rank, id, screen))
        })
        .collect::<Vec<_>>();
    cast.sort_by_key(|(rank, id, _)| (*rank, *id));
    let count = cast.len();
    cast.into_iter()
        .enumerate()
        .map(|(i, (_, id, screen))| {
            let initial_position = match screen {
                Some([x, y]) if (0.0..=1.).contains(&x) && (0.0..=1.).contains(&y) => {
                    if x < 0.455 {
                        "左侧"
                    } else if x > 0.545 {
                        "右侧"
                    } else {
                        "中央"
                    }
                }
                _ => "画外",
            };
            let label = if count == 1 {
                "主角".to_owned()
            } else {
                "甲乙丙丁戊己庚辛壬癸"
                    .chars()
                    .nth(i)
                    .map_or_else(|| format!("人物{}", i + 1), |c| c.to_string())
            };
            Role {
                id: id.clone(),
                label,
                initial_position,
                color: color
                    .then(|| eirru_render::cast_color_name(palette[id.as_str()]))
                    .flatten(),
            }
        })
        .collect()
}

pub(super) fn subject<'a>(scene: &'a Scene, roles: &'a [Role], id: &str) -> &'a str {
    roles
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.label.as_str())
        .or_else(|| {
            scene
                .instances()
                .iter()
                .find(|v| v.id == id)
                .map(|v| v.label())
        })
        .unwrap_or_else(|| {
            if scene
                .objects()
                .iter()
                .any(|o| matches!(o,Object::Car{id:car,..} if car==id))
            {
                "汽车"
            } else {
                "主体"
            }
        })
}

pub(super) fn identity(roles: &[Role], video: bool) -> String {
    if roles.is_empty() {
        return String::new();
    }
    if roles.len() == 1 {
        return roles[0]
            .color
            .map_or_else(String::new, |c| format!("{c}代表主角。"));
    }
    let mut parts = roles
        .iter()
        .take(8)
        .map(|r| {
            let place = if r.initial_position == "画外" {
                "画外".to_owned()
            } else {
                format!("画面{}", r.initial_position)
            };
            if let Some(color) = r.color {
                format!("{place}的{color}代表{}", r.label)
            } else {
                format!("{}在{place}", r.label)
            }
        })
        .collect::<Vec<_>>();
    if roles.len() > 8 {
        parts.push(format!("其余 {} 人按起始位置区分", roles.len() - 8))
    }
    let when = if video { "开场时，" } else { "" };
    format!("{when}{}。", parts.join("，"))
}

pub(super) fn camera(scene: &Scene, a: Option<&Animation>, roles: &[Role]) -> String {
    let cam = scene.camera();
    let axis = (Vec3::from(cam.target) - Vec3::from(cam.eye)).normalize();
    let elevated = axis.y < -0.93;
    let view = if elevated {
        "正上方俯拍"
    } else if axis.y < -0.4 {
        "高位俯拍"
    } else if axis.y > 0.25 {
        "低位仰拍"
    } else {
        ""
    };
    let Some(anim) = a else {
        return if view.is_empty() {
            "保留原图的视角、景别和空间层次".to_owned()
        } else {
            format!("保留{view}视角与景别")
        };
    };
    let camera_subject = |id: &str| {
        anim.rigs()
            .find(|rig| rig.bones.values().any(|name| name == id))
            .map(|rig| match rig.kind {
                VehicleKind::Car => "汽车",
                VehicleKind::Motorcycle => "摩托车",
            })
            .unwrap_or_else(|| subject(scene, roles, id))
    };
    match anim.camera_mode() {
        CameraMode::Keyframes => {
            if anim.camera_cuts().next().is_some() {
                "保持参考片的构图、运镜和切镜时点".to_owned()
            } else {
                "按参考片的机位、视线和景别变化运镜".to_owned()
            }
        }
        CameraMode::Fixed => format!(
            "机位固定{}",
            if view.is_empty() {
                String::new()
            } else {
                format!("，保持{view}")
            }
        ),
        CameraMode::Follow => {
            let id = anim.camera_subject().unwrap_or_default();
            let who = camera_subject(id);
            let direction = scene
                .objects()
                .iter()
                .find(|o| o.id() == id)
                .and_then(Object::forward);
            let side = if !view.is_empty() {
                view
            } else if let Some(forward) = direction {
                let along = forward.dot(axis.with_y(0.).normalize_or_zero());
                if along > 0.8 {
                    "背后"
                } else if along < -0.8 {
                    "正面"
                } else {
                    "侧面"
                }
            } else {
                ""
            };
            if !view.is_empty() {
                format!("镜头保持{view}，跟随{who}移动")
            } else if side.is_empty() {
                format!("镜头跟随{who}移动")
            } else {
                format!("镜头从{who}{side}跟拍")
            }
        }
        CameraMode::Orbit => {
            let degrees = anim.camera_sweep_degrees().unwrap_or_default();
            let towards = if degrees > 0. { "右" } else { "左" };
            let who = anim
                .camera_subject()
                .map(camera_subject)
                .unwrap_or("画面中心");
            format!(
                "镜头围绕{who}向{towards}环拍约 {}°",
                number(f64::from(degrees.abs()))
            )
        }
        CameraMode::Dolly => if anim.camera_distance_m().unwrap_or_default() > 0. {
            "镜头沿视线向前推进"
        } else {
            "镜头沿原轴线向后拉远"
        }
        .to_owned(),
    }
}

pub(super) fn has_door(scene: &Scene) -> bool {
    scene
        .loose_objects()
        .iter()
        .any(|o| matches!(o.id(), "lintel" | "door.wall_left" | "door.jamb_left"))
}

pub(super) fn layout(
    scene: &Scene,
    intent: Option<&Intent>,
    roles: &[Role],
    initial: bool,
    animation: Option<&Animation>,
) -> String {
    // Only semantic references are named. Never put scene IDs or raw input
    // instructions into text intended for a downstream generation model.
    let mut items = Vec::new();
    let door = has_door(scene);
    if let Some(p) = intent {
        for e in p
            .entities
            .iter()
            .filter(|e| !matches!(e.kind, Kind::Actor | Kind::Car))
            .take(8)
        {
            let what = e.kind.label();
            if e.place.side == Side::On
                && let Some(on) = p.entity(&e.place.anchor)
            {
                items.push(format!("{}上有{what}", on.kind.label()));
            } else if door && e.place.anchor == "door" {
                let mut primitives = scene
                    .objects()
                    .iter()
                    .filter(|o| o.id().split('.').next() == Some(e.id.as_str()));
                let x = primitives.next().map(|o| o.origin().x).unwrap_or_default();
                let side = if x < -0.1 {
                    "左侧"
                } else if x > 0.1 {
                    "右侧"
                } else {
                    "旁"
                };
                items.push(format!("门{side}有{what}"));
            } else {
                items.push(format!("保留{what}的位置"));
            }
        }
        if initial && p.sequence.is_none() {
            for r in roles.iter().take(4) {
                if let Some(facing) = p
                    .entity(&r.id)
                    .and_then(|e| e.facing.as_deref())
                    .and_then(|target| p.entity(target))
                {
                    let who = roles
                        .iter()
                        .find(|v| v.id == facing.id)
                        .map_or(facing.kind.label(), |v| v.label.as_str());
                    items.push(format!("{}面向{who}", r.label));
                }
            }
        }
    }
    // Describe visible set pieces once. Motions already name their targets.
    let mut labels = std::collections::BTreeSet::new();
    let driven: std::collections::HashSet<_> = animation
        .into_iter()
        .flat_map(|a| a.rigs().flat_map(|r| r.bones.values()))
        .collect();
    for v in scene.instances() {
        if items.len() >= 8 {
            break;
        }
        if driven.contains(&v.id)
            || animation.is_some_and(|a| a.clips().iter().any(|c| c.target == v.id))
        {
            continue;
        }
        if let Some([x, y]) = scene.project(v.at)
            && (0.0..=scene.output().width as f32).contains(&x)
            && (0.0..=scene.output().height as f32).contains(&y)
            && labels.insert(v.label())
        {
            items.push(format!("保留{}的位置", v.label()));
        }
    }
    if items.is_empty() && door {
        items.push("保留门洞与前后景的相对位置".to_owned());
    }
    if items.is_empty() {
        String::new()
    } else {
        format!("{}。", items.join("，"))
    }
}

pub(super) fn guidance(
    scene: &Scene,
    look: Appearance,
    roles: &[Role],
    a: Option<&Animation>,
) -> String {
    let video = a.is_some();
    let duel = a.is_some_and(|a| a.duel().is_some());
    let car = scene
        .objects()
        .iter()
        .any(|o| matches!(o, Object::Car { .. }));
    let mut s = String::new();
    let seated = a.is_some_and(|a| a.rigs().any(|r| r.height_m.is_some()))
        || scene.motions().any(|m| {
            m.transform
                .and_then(|t| t.rig_part)
                .is_some_and(|p| p.bone == eirru_core::Bone::Head)
        });
    if seated && roles.is_empty() {
        if look == Appearance::Director {
            s.push_str("球头和柱身标记乘员的位置与朝向。保留可见动作和接触时机，补全自然的四肢姿态与重心变化，忽略白模造型和识别色。");
        } else {
            s.push_str(
                "保持乘员与车辆的相对位置，按参考姿态补全手脚接触和身体重心，忽略模型分件与配色。",
            );
        }
    } else if roles.is_empty() {
        s.push_str("保留主体比例和遮挡关系，场景材质、配色与光线按成片设定生成。");
    } else if look == Appearance::Director {
        if video {
            s.push_str("球头和柱身只标示人物走位，保留构图与关键时机。");
            if duel {
                s.push_str("保持两人身份一致，允许错步进退、拉近或拉开距离，避免同步平移。");
            } else {
                s.push_str("自然补全肢体动作和重心变化，避免滑步。");
            }
        } else {
            s.push_str("球头和柱身只标示人物位置和朝向，补全自然的人体与姿态。");
        }
        s.push_str("按成片设定补全外貌、服装和环境质感，忽略白模造型与配色。");
    } else {
        if video {
            s.push_str(if duel {
                "保留攻守顺序、接触与闪避时机，脚步自然落地。"
            } else {
                "保留人物动作节奏、脚底接触和前后遮挡。"
            });
        }
        s.push_str("人物外形、服装和场景按成片设定生成，忽略参考模型的关节形状与配色。");
    }
    if car && matches!(look, Appearance::Director | Appearance::Action) {
        s.push_str("蓝色车体只标示车辆。");
    }
    s
}
