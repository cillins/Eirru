mod assets;
mod duel;
mod layout;
mod shot;
mod street;

use crate::{Intent, Issue, Movement, Result, Solved, Template};
use assets::Set;
use eirru_core::{Document, LAYOUT_SCHEMA, SHOT_SCHEMA};
use serde_json::{Value, json};

pub(crate) fn position(plan: &Intent, id: &str) -> Result<[f32; 3]> {
    layout::layout(plan)?
        .get(id)
        .map(|p| p.origin.to_array())
        .ok_or_else(|| Issue::new("UNKNOWN_TARGET", "entities", format!("没有找到 {id}")))
}

/// Compile editable relationships into a regular renderer input. The same
/// checked document path is used by render, animate and the project commands.
pub fn solve(plan: &mut Intent) -> Result<Solved> {
    let mut poses = layout::layout(plan)?;
    // An imported intent can omit counters. Reserve names already allocated
    // by an agent before a later edit deletes an item or restores a take.
    for e in &plan.entities {
        let key = e.kind.id();
        let ordinal = if e.id == key {
            Some(1)
        } else {
            e.id.strip_prefix(key)
                .and_then(|s| s.strip_prefix('_'))
                .and_then(|n| n.parse::<u32>().ok())
        };
        if let Some(n) = ordinal {
            let counter = plan.counters.entry(key.into()).or_default();
            *counter = (*counter).max(n);
        }
    }
    if plan.shot.camera.is_none() {
        plan.shot.camera = Some(shot::camera(plan, &poses)?);
        poses = layout::layout(plan)?;
    }
    let terrain = shot::terrain(plan, &poses)?;
    let mut set = Set::default();
    // A generated ramp replaces the studio floor and back wall.
    if terrain.is_none() {
        if plan.world.template == Template::Street {
            street::street(&mut set, &plan.world);
        } else {
            set.interior(&plan.world);
        }
    }
    for e in &plan.entities {
        set.entity(e, poses[&e.id]);
    }
    let [width, height] = plan.resolution;
    let mut scene = json!({
        "schema":LAYOUT_SCHEMA,"id":plan.id,"revision":plan.revision,"seed":plan.seed,
        "objects":set.0,"camera":plan.shot.camera,"output":{"width":width,"height":height,"pass":"clay"}
    });
    if let Some(t) = terrain {
        scene["terrain"] = json!(t);
    }
    if let Some(seq) = &plan.sequence {
        scene["schema"] = json!(SHOT_SCHEMA);
        scene["timeline"] = shot::timeline(plan, seq, &poses)?;
    } else if plan.shot.movement != Movement::Fixed {
        return Err(Issue::new(
            "INVALID_STORY",
            "shot.movement",
            "运镜需要指定时间线",
        ));
    }
    let doc = Document::parse(&serde_json::to_vec(&scene).expect("JSON value"))?;
    let (base, mut validation) = match &doc {
        Document::Still(s) => (
            s.as_ref(),
            json!({"warnings":[],"all_landmarks_in_frame":s.projections().iter().all(|p|p.in_frame)}),
        ),
        Document::Animated(a) => {
            let mut review = json!(a.review()?);
            review["clips"] = json!(a.clips());
            if let Some(duel) = a.duel() {
                review["duel"] = json!(duel);
            }
            review["fps"] = json!(a.fps());
            review["duration_s"] = json!(a.duration_s());
            (a.base(), review)
        }
    };
    let mut objects = Vec::new();
    for entity in &plan.entities {
        let pose = poses[&entity.id];
        let mut info = pose.info(entity);
        let mut center = pose.origin;
        center.y += pose.size.y * 0.5;
        let pixel = base.project(center.to_array());
        info["center_px"] = json!(pixel);
        if plan.sequence.is_none()
            && pixel.is_none_or(|[x, y]| {
                !(0.0..width as f32).contains(&x) || !(0.0..height as f32).contains(&y)
            })
        {
            validation["warnings"]
                .as_array_mut()
                .unwrap()
                .push(json!({"code":"OUT_OF_FRAME","target":entity.id}));
        }
        objects.push(info);
    }
    if plan.sequence.is_none() {
        for projection in base.projections().iter().filter(|p| !p.in_frame) {
            if !validation["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["target"] == projection.id)
            {
                validation["warnings"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"code":"OUT_OF_FRAME","target":projection.id}));
            }
        }
    }
    let mut anchors = json!({});
    for id in ["door", "center", "road", "exit"] {
        if let Some(pose) = poses.get(id) {
            anchors[id] = json!({"position":pose.origin.to_array(),"size_m":pose.size.to_array()});
        }
    }
    let layout: Value = json!({
        "scene_id":plan.id,"revision":plan.revision,"template":plan.world.template,
        "units":"m","world":plan.world,"world_anchors":anchors,"entities":objects,"camera":base.camera(),"output":base.output(),
        "projections":base.projections(),"primitive_count":base.objects().len()
    });
    validation["placement"] = json!({"overlap":false,"support":"checked","door_clearance_checked":plan.world.template==Template::Doorway});
    Ok(Solved {
        scene,
        layout,
        validation,
    })
}
