use crate::{
    Entity, INTENT_SCHEMA, Intent, Issue, Kind, MAX_ENTITIES, Placement, Result, Side, Space,
    Template, View,
};
use glam::{Quat, Vec3, vec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy)]
pub(super) struct Pose {
    pub origin: Vec3,
    pub size: Vec3,
    pub forward: Vec3,
}
impl Pose {
    fn new(origin: Vec3, size: Vec3) -> Self {
        Self {
            origin,
            size,
            forward: Vec3::Z,
        }
    }
    pub fn rotation(self) -> Quat {
        Quat::from_rotation_y(self.forward.x.atan2(self.forward.z))
    }
    pub fn radius(self, axis: Vec3) -> f32 {
        let local = self.rotation().inverse() * axis;
        local.abs().dot(self.size) * 0.5
    }
    pub fn info(self, entity: &Entity) -> Value {
        let mut anchors = json!({
            "ground":self.origin.to_array(),
            "front":(self.origin+self.forward*self.size.z*0.5).to_array(),
            "top":(self.origin+Vec3::Y*self.size.y).to_array()
        });
        match entity.kind {
            Kind::Actor => {
                anchors["feet"] = json!(self.origin.to_array());
                anchors["eyes"] = json!(
                    (self.origin + Vec3::Y * self.size.y * 0.93 + self.forward * 0.08).to_array()
                );
                anchors["pelvis"] = json!((self.origin + Vec3::Y * self.size.y * 0.525).to_array());
            }
            Kind::Chair | Kind::Sofa | Kind::Bench | Kind::Stool => {
                let height = match entity.kind {
                    Kind::Stool => 1.,
                    Kind::Chair => 0.49,
                    Kind::Sofa => 0.48,
                    _ => 0.53,
                };
                anchors["seat"] = json!((self.origin + Vec3::Y * self.size.y * height).to_array());
            }
            _ => {}
        }
        json!({"id":entity.id,"kind":entity.kind,"position":self.origin.to_array(),"size_m":self.size.to_array(),
            "forward":self.forward.to_array(),"anchors":anchors,"place":entity.place,"facing":entity.facing})
    }
}

pub(super) type Layout = BTreeMap<String, Pose>;

fn issue(id: &str, code: &'static str, message: impl Into<String>) -> Issue {
    Issue::new(code, format!("entities.{id}"), message)
}

pub(super) fn direction(view: View) -> Vec3 {
    match view {
        View::Left => vec3(-0.55, 0., 0.835).normalize(),
        View::Right => vec3(0.55, 0., 0.835).normalize(),
        _ => Vec3::Z,
    }
}

fn screen_right(plan: &Intent) -> Vec3 {
    let ray = if let Some(camera) = &plan.shot.camera {
        Vec3::from(camera.target) - Vec3::from(camera.eye)
    } else {
        -direction(plan.shot.view)
    };
    ray.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X)
}

fn checked(plan: &Intent) -> Result<()> {
    if plan.schema != INTENT_SCHEMA {
        return Err(Issue::new(
            "INVALID_INTENT",
            "schema",
            format!("需要 {INTENT_SCHEMA}"),
        ));
    }
    if plan.entities.len() > MAX_ENTITIES {
        return Err(Issue::new("ENTITY_LIMIT", "entities", "最多 64 个语义对象"));
    }
    let w = &plan.world;
    for (name, value, min, max) in [
        ("door_width_m", w.door_width_m, 0.85, 5.0),
        ("door_height_m", w.door_height_m, 1.9, 4.5),
        ("road_width_m", w.road_width_m, 3.0, 20.0),
    ] {
        if !(min..=max).contains(&value) {
            return Err(Issue::new(
                "INVALID_DIMENSION",
                format!("world.{name}"),
                format!("尺寸应在 {min} 到 {max} 米之间"),
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for e in &plan.entities {
        if e.id.is_empty()
            || e.id.len() > 80
            || !e
                .id
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
            || matches!(
                e.id.as_str(),
                "door"
                    | "center"
                    | "camera"
                    | "exit"
                    | "road"
                    | "front"
                    | "back"
                    | "left"
                    | "right"
                    | "world"
            )
        {
            return Err(issue(
                &e.id,
                "INVALID_ID",
                "对象 ID 为空、过长、包含非法字符或与内置锚点重名",
            ));
        }
        if !seen.insert(&e.id) {
            return Err(issue(
                &e.id,
                "DUPLICATE_ID",
                format!("重复的对象 ID {}", e.id),
            ));
        }
        if e.size().iter().any(|v| !(0.02..=16.).contains(v))
            || e.place.offset_m.iter().any(|v| !(-50.0..=50.0).contains(v))
            || e.place.gap_m.is_some_and(|v| !(0.0..=30.0).contains(&v))
        {
            return Err(issue(
                &e.id,
                "INVALID_DIMENSION",
                "请检查尺寸、间距和偏移量，不能使用负尺寸或负间距",
            ));
        }
        if e.kind == Kind::Actor {
            let [x, h, z] = e.size();
            if (x - 0.66 * h / 1.8).abs() > 0.002 || (z - 0.4 * h / 1.8).abs() > 0.002 {
                return Err(issue(
                    &e.id,
                    "INVALID_DIMENSION",
                    "人偶按身高等比缩放，请保持 0.66 : 1.8 : 0.40 的比例",
                ));
            }
        }
    }
    if let Some(id) = &plan.focus
        && plan.entity(id).is_none()
    {
        return Err(Issue::new(
            "UNKNOWN_TARGET",
            "focus",
            format!("找不到当前指向的对象 {id}"),
        ));
    }
    Ok(())
}

fn place(p: &Placement, subject: Pose, parent: Pose, plan: &Intent) -> Vec3 {
    let front = match p.space {
        Space::World => Vec3::Z,
        Space::Local => parent.forward,
        Space::Screen => screen_right(plan).cross(Vec3::Y),
    };
    let right = if p.space == Space::Local {
        front.cross(Vec3::Y)
    } else {
        Vec3::Y.cross(front)
    };
    let axis = match p.side {
        Side::Left => -right,
        Side::Right => right,
        Side::Front => front,
        Side::Behind => -front,
        Side::Center | Side::On => Vec3::ZERO,
    };
    let gap = p
        .gap_m
        .unwrap_or(if p.anchor == "door" && p.side == Side::Front {
            1.18
        } else {
            0.38
        });
    let mut origin = parent.origin + axis * (parent.radius(axis) + subject.radius(axis) + gap);
    if p.side == Side::On {
        origin.y += parent.size.y;
    }
    // Place lateral props just in front of a wall, with a clear threshold.
    if p.anchor == "door" && matches!(p.side, Side::Left | Side::Right) {
        origin.z = origin.z.max(0.34 + subject.size.z * 0.5);
    }
    origin + vec3(p.offset_m[0], 0., p.offset_m[1])
}

/// Resolve positional dependencies first. Aiming A at B and B at A is fine;
/// a cycle of positions, or a local offset requiring its own heading, is not.
struct Solver<'a> {
    plan: &'a Intent,
    poses: Layout,
    active: Vec<String>,
    oriented: BTreeSet<String>,
}

impl Solver<'_> {
    fn resolve(&mut self, id: &str, orient: bool) -> Result<Pose> {
        let entity = self.plan.entity(id);
        if let Some(&state) = self.poses.get(id)
            && (!orient || self.oriented.contains(id) || entity.is_none())
        {
            return Ok(state);
        }
        let e = entity.ok_or_else(|| {
            issue(
                id,
                "UNKNOWN_TARGET",
                format!("场景中没有对象或锚点 {id}，请检查引用"),
            )
        })?;
        if self.active.iter().any(|s| s == id) {
            let mut cycle = self.active.clone();
            cycle.push(id.to_owned());
            return Err(issue(
                id,
                "RELATION_CYCLE",
                format!("位置依赖形成环路 {}，请指定独立参照物", cycle.join(" → ")),
            ));
        }
        self.active.push(id.into());
        let mut result = if let Some(&state) = self.poses.get(id) {
            state
        } else {
            let anchor = &e.place.anchor;
            let parent = self.resolve(anchor, e.place.space == Space::Local)?;
            let mut p = Pose::new(Vec3::ZERO, e.size().into());
            if e.place.side == Side::On
                && (!self
                    .plan
                    .entity(anchor)
                    .is_some_and(|target| target.kind.supports())
                    || matches!(e.kind, Kind::Actor | Kind::Car))
            {
                return Err(issue(
                    id,
                    "NO_SUPPORT",
                    format!("{anchor} 无法支撑 {id}，请选择桌面、柜顶、凳面或箱顶"),
                ));
            }
            p.origin = place(&e.place, p, parent, self.plan);
            self.poses.insert(id.into(), p);
            p
        };
        if orient {
            result.forward = match e.facing.as_deref() {
                Some("front") | None => Vec3::Z,
                Some("back") => -Vec3::Z,
                Some("left") => -Vec3::X,
                Some("right") => Vec3::X,
                Some("camera") => self.plan.shot.camera.as_ref().map_or_else(
                    || direction(self.plan.shot.view),
                    |c| {
                        let d = Vec3::from(c.eye) - result.origin;
                        vec3(d.x, 0., d.z).try_normalize().unwrap_or(Vec3::Z)
                    },
                ),
                Some(target) => {
                    if id == target {
                        return Err(issue(id, "INVALID_FACING", "对象不能面向自身"));
                    }
                    let d = self.resolve(target, false)?.origin - result.origin;
                    vec3(d.x, 0., d.z).try_normalize().ok_or_else(|| {
                        issue(
                            id,
                            "INVALID_FACING",
                            format!("{id} 与 {target} 的水平位置重合"),
                        )
                    })?
                }
            };
            self.poses.insert(id.into(), result);
            self.oriented.insert(id.into());
        }
        self.active.pop();
        Ok(result)
    }
}

fn overlaps(a: Pose, b: Pose) -> bool {
    if a.origin.y + a.size.y <= b.origin.y + 0.001 || b.origin.y + b.size.y <= a.origin.y + 0.001 {
        return false;
    }
    [
        a.forward,
        b.forward,
        a.forward.cross(Vec3::Y),
        b.forward.cross(Vec3::Y),
    ]
    .iter()
    .all(|&axis| (a.origin - b.origin).dot(axis).abs() + 0.001 < a.radius(axis) + b.radius(axis))
}

/// A straight track sweeps a rectangle whose long axis is the direction of
/// travel. This covers the entire path, even between sparse animation frames.
pub(super) fn check_path(plan: &Intent, poses: &Layout, id: &str, end: Vec3) -> Result<()> {
    let mut swept = poses[id];
    let travel = end - swept.origin;
    swept.origin += travel * 0.5;
    swept.size.z += travel.length();
    swept.forward = travel.normalize();
    for other in plan.entities.iter().filter(|item| item.id != id) {
        if overlaps(swept, poses[&other.id]) {
            return Err(issue(
                id,
                "PATH_BLOCKED",
                format!("{id} 的路径经过 {}，请移开道具或调整路线", other.id),
            ));
        }
    }
    let min_z = swept.origin.z - swept.radius(Vec3::Z);
    let max_z = swept.origin.z + swept.radius(Vec3::Z);
    if plan.world.template == Template::Doorway
        && min_z < 0.18
        && max_z > -0.18
        && (swept.origin.x.abs() + swept.radius(Vec3::X) > plan.world.door_width_m * 0.5
            || swept.origin.y + swept.size.y > plan.world.door_height_m)
    {
        return Err(issue(
            id,
            "PATH_BLOCKED",
            "路径与门框相交，请调整门洞尺寸或穿门方向",
        ));
    }
    if (plan.world.template == Template::Doorway && min_z < -3.04)
        || (plan.world.template == Template::Studio
            && !plan.sequence.as_ref().is_some_and(|s| s.slope.is_some())
            && min_z < -4.41)
    {
        return Err(issue(
            id,
            "PATH_BLOCKED",
            "路线穿过后墙，请缩短行程或更改起点",
        ));
    }
    Ok(())
}

fn check_layout(plan: &Intent, poses: &Layout) -> Result<()> {
    for (i, e) in plan.entities.iter().enumerate() {
        let a = poses[&e.id];
        for other in &plan.entities[..i] {
            if overlaps(a, poses[&other.id]) {
                return Err(issue(
                    &e.id,
                    "COLLISION",
                    format!("{} 和 {} 占地重叠，请增大间隔或更改方位", e.id, other.id),
                ));
            }
        }
        if e.place.side == Side::On {
            let parent = poses[&e.place.anchor];
            for axis in [parent.forward, parent.forward.cross(Vec3::Y)] {
                if (a.origin - parent.origin).dot(axis).abs() + a.radius(axis)
                    > parent.radius(axis) + 0.001
                {
                    return Err(issue(
                        &e.id,
                        "NO_SUPPORT",
                        format!(
                            "{} 超出 {} 的支撑面，请缩小尺寸或偏移量",
                            e.id, e.place.anchor
                        ),
                    ));
                }
            }
        }
        if plan.world.template == Template::Doorway {
            let x = a.origin.x.abs();
            let front = a.origin.z + a.radius(Vec3::Z);
            let back = a.origin.z - a.radius(Vec3::Z);
            let aperture = plan.world.door_width_m * 0.5;
            if back < 0.12
                && front > -0.12
                && (x + a.radius(Vec3::X) > aperture
                    || a.origin.y + a.size.y > plan.world.door_height_m)
            {
                return Err(issue(
                    &e.id,
                    "WALL_INTERSECTION",
                    format!("{} 穿过门框或墙面，请向前移动", e.id),
                ));
            }
            if e.kind != Kind::Actor
                && back < 0.78
                && front > -0.58
                && x - a.radius(Vec3::X) < aperture.min(0.60)
            {
                return Err(issue(
                    &e.id,
                    "BLOCKED_EXIT",
                    format!("{} 侵占门口通道，请向两侧移开", e.id),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn layout(plan: &Intent) -> Result<Layout> {
    checked(plan)?;
    let w = &plan.world;
    let mut poses = Layout::new();
    poses.insert("center".into(), Pose::new(vec3(0., 0., 1.45), Vec3::ZERO));
    match w.template {
        Template::Doorway => {
            poses.insert(
                "door".into(),
                Pose::new(Vec3::ZERO, vec3(w.door_width_m, w.door_height_m, 0.2)),
            );
        }
        Template::Street => {
            poses.insert("exit".into(), Pose::new(vec3(0., 0., 3.25), Vec3::ZERO));
            poses.insert(
                "road".into(),
                Pose::new(vec3(0., 0., -w.road_width_m * 0.5), Vec3::ZERO),
            );
        }
        Template::Studio => {}
    }
    let mut solver = Solver {
        plan,
        poses,
        active: vec![],
        oriented: BTreeSet::new(),
    };
    for e in &plan.entities {
        solver.resolve(&e.id, false)?;
    }
    for e in &plan.entities {
        solver.resolve(&e.id, true)?;
    }
    check_layout(plan, &solver.poses)?;
    Ok(solver.poses)
}
