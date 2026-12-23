//! Small, declarative edits for an Agent that has already resolved references.
//! No scene is published until all operations and the final layout succeed.
use crate::{Draft, Entity, Intent, Issue, Kind, Placement, Result, Sequence, Shot, Story};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Add {
        entity: Entity,
    },
    Remove {
        id: String,
    },
    Place {
        id: String,
        place: Placement,
    },
    Move {
        id: String,
        offset_m: [f32; 2],
    },
    Face {
        id: String,
        target: Option<String>,
    },
    Resize {
        id: String,
        size_m: [f32; 3],
    },
    Retime {
        id: String,
        speed_factor: f64,
        keep_event: String,
    },
    Shot {
        shot: Shot,
    },
    Sequence {
        sequence: Option<Sequence>,
    },
}

pub fn parse_changes(bytes: &[u8]) -> Result<Vec<Change>> {
    if bytes.len() > eirru_core::MAX_INPUT_BYTES {
        return Err(Issue::new("INPUT_LIMIT", "changes", "修改清单超过 8 MiB"));
    }
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let changes = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        Issue::new(
            "INVALID_CHANGE",
            format!("changes{}", e.path()),
            e.to_string(),
        )
    })?;
    de.end()
        .map_err(|e| Issue::new("INVALID_CHANGE", "changes", e.to_string()))?;
    Ok(changes)
}

pub(crate) fn retime(plan: &mut Intent, factor: f64, absolute: Option<f64>) -> Result<String> {
    let seq = plan
        .sequence
        .as_ref()
        .filter(|s| s.story == Story::Crossing)
        .ok_or_else(|| Issue::new("UNKNOWN_CLIP", "sequence", "当前场景没有可调速的过街镜头"))?;
    let car = plan
        .entities
        .iter()
        .find(|e| e.kind == Kind::Car)
        .ok_or_else(|| Issue::new("UNKNOWN_TARGET", "sequence", "当前场景没有汽车"))?;
    let old = if let Some(speed) = seq.car_speed_m_s {
        speed
    } else {
        let start = crate::solve::position(plan, &car.id)?;
        f64::from(start[0].abs()) * 2. / (seq.duration_s * 0.375)
    };
    let speed = absolute.unwrap_or(old * factor);
    if !speed.is_finite() || speed <= 0. || !factor.is_finite() || factor <= 0. {
        return Err(Issue::new(
            "INVALID_FACTOR",
            "speed_factor",
            "车速与倍率必须是正数",
        ));
    }
    let pass = seq.duration_s * 0.35;
    plan.sequence.as_mut().unwrap().car_speed_m_s = Some(speed);
    Ok(format!(
        "车速从 {old:.3} 调整到 {speed:.3} 米/秒，保持 {pass:.3} 秒过路口"
    ))
}

pub fn patch(base: &Intent, changes: &[Change]) -> Result<Draft> {
    if changes.is_empty() || changes.len() > 64 {
        return Err(Issue::new(
            "INVALID_CHANGE",
            "changes",
            "请一次提交 1 至 64 项修改",
        ));
    }
    let mut p = base.clone();
    p.revision = base
        .revision
        .checked_add(1)
        .ok_or_else(|| Issue::new("REVISION_LIMIT", "revision", "版本号已用尽"))?;
    let mut assumptions = Vec::new();
    for (i, change) in changes.iter().enumerate() {
        match change {
            Change::Add { entity } => {
                if p.entity(&entity.id).is_some() || base.entity(&entity.id).is_some() {
                    return Err(Issue::new(
                        "DUPLICATE_ID",
                        format!("changes[{i}].entity.id"),
                        format!(
                            "对象 {} 已有稳定 ID，修改它时请使用 place 或 move",
                            entity.id
                        ),
                    ));
                }
                p.entities.push(entity.clone());
                p.focus = Some(entity.id.clone());
            }
            Change::Remove { id } => {
                p.entity_mut(id)?;
                p.entities.retain(|e| e.id != *id);
                if p.focus.as_ref() == Some(id) {
                    p.focus = None;
                }
            }
            Change::Place { id, place } => p.entity_mut(id)?.place = place.clone(),
            Change::Move { id, offset_m } => {
                let place = &mut p.entity_mut(id)?.place;
                place.offset_m[0] += offset_m[0];
                place.offset_m[1] += offset_m[1];
            }
            Change::Face { id, target } => p.entity_mut(id)?.facing = target.clone(),
            Change::Resize { id, size_m } => p.entity_mut(id)?.size_m = Some(*size_m),
            Change::Retime {
                id,
                speed_factor,
                keep_event,
            } => {
                if !matches!(id.as_str(), "drive" | "car_pass") || keep_event != "cross_center" {
                    return Err(Issue::new(
                        "UNKNOWN_CLIP",
                        format!("changes[{i}]"),
                        "过街调速请用 drive 和 cross_center",
                    ));
                }
                assumptions.push(retime(&mut p, *speed_factor, None)?);
            }
            Change::Shot { shot } => p.shot = shot.clone(),
            Change::Sequence { sequence } => p.sequence = sequence.clone(),
        }
    }
    Ok(Draft {
        intent: p,
        assumptions,
    })
}
