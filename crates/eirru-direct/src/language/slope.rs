use super::{Issue, Result, any, lex::first, meters, quantity};
use crate::{Slope, SlopeMode};

const UP: &[&str] = &["上坡", "上斜坡", "沿坡向上", "爬坡", "上山坡"];
const DOWN: &[&str] = &["下坡", "下斜坡", "沿坡向下", "下山坡"];
const CREST: &[&str] = &["翻过坡顶", "越过坡顶", "翻过小坡", "翻过山坡", "上下坡"];
const ACROSS: &[&str] = &["横穿坡面", "横穿斜坡", "横过坡面"];
const BENDS: &[&str] = &["右转", "左转", "向右拐", "向左拐", "右拐", "左拐"];

pub(super) fn across(s: &str) -> bool {
    any(s, BENDS) || any(s, ACROSS)
}

// Only the stretch before the first turn specifies the longitudinal distance.
pub(super) fn approach(s: &str) -> &str {
    first(s, BENDS).map_or(s, |(i, _)| &s[..i])
}

pub(super) fn requested(s: &str) -> bool {
    any(s, UP) || any(s, DOWN) || any(s, CREST) || any(s, ACROSS)
}

pub(super) fn grade(s: &str) -> Result<Option<f32>> {
    for part in s.split('，').filter(|p| p.contains('坡')) {
        let percent = quantity(part, "%").map(|n| n / 100.);
        let degrees = part.split_once("坡度").and_then(|(_, tail)| {
            let end = first(tail, &["转", "拐", "掉头", "环绕", "镜头", "%"])
                .map_or(tail.len(), |(i, _)| i);
            quantity(&tail[..end], "度")
        });
        let Some(value) = percent.or_else(|| degrees.map(|angle| angle.to_radians().tan())) else {
            continue;
        };
        if degrees.is_some_and(|n| n >= 90.) || !(0. < value && value <= 0.6) {
            return Err(Issue::new(
                "INVALID_TERRAIN",
                "sequence.slope.grade",
                "坡度应大于 0 且不超过 60%",
            ));
        }
        return Ok(Some(value as f32));
    }
    Ok(None)
}

pub(super) fn parse(s: &str) -> Result<Option<Slope>> {
    if !requested(s) {
        return Ok(None);
    }
    let up = first(s, UP).map_or(usize::MAX, |p| p.0);
    let down = first(s, DOWN).map_or(usize::MAX, |p| p.0);
    let both = up != usize::MAX && down != usize::MAX;
    let mut reverse = any(s, &["折返", "掉头", "转身", "原路返回", "转回来"]);
    let mut across_m = None;
    if let Some((i, turn)) = first(s, BENDS) {
        let tail = &s[i + turn.len()..];
        let section = first(tail, BENDS).map_or(tail, |(n, _)| &tail[..n]);
        // Do not interpret a turn angle as the grade or a lateral distance.
        let turn_clause = section.split(['，', '坡']).next().unwrap();
        let angle = quantity(turn_clause, "度").unwrap_or(90.);
        if angle == 180. {
            reverse = true;
        } else {
            if angle != 90.
                || any(s, CREST)
                || first(tail, BENDS)
                    .is_some_and(|(_, next)| !both || next.contains('右') != turn.contains('右'))
            {
                return Err(Issue::new(
                    "UNSUPPORTED_STORY",
                    "sequence.slope",
                    "坡面横穿支持一次直角转弯，或两次同向直角转弯后沿坡返回",
                ));
            }
            let sign = if turn.contains('右') { 1. } else { -1. };
            across_m = Some(sign * meters(section).unwrap_or(1.4));
            reverse = both;
        }
    } else if across(s) {
        return Err(Issue::new(
            "UNSUPPORTED_STORY",
            "sequence.slope",
            "横穿坡面时请指定人物左转或右转",
        ));
    }
    let mode = if reverse {
        SlopeMode::Return
    } else if any(s, CREST) || both {
        SlopeMode::Crest
    } else {
        SlopeMode::Straight
    };
    let mut grade = grade(s)?.unwrap_or(0.18);
    if down < up && !any(s, CREST) {
        grade = -grade;
    }
    Ok(Some(Slope {
        grade,
        mode,
        across_m,
    }))
}
