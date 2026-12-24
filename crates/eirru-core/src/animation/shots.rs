//! The camera edit is the only source of shot boundaries. Cues are optional
//! author input, anchored to rendered frames so a changed cut can't silently
//! move an event into the next shot.
use super::{Animation, Timeline};
use crate::SceneError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotEvent {
    pub frame: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotCue {
    pub start_frame: u32,
    pub intent: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<ShotEvent>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub highlight: bool,
}

/// Zero-based frame range [start_frame, end_frame). Shot numbers begin at 1.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Shot<'a> {
    pub index: usize,
    pub start_frame: u32,
    pub end_frame: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<&'a ShotCue>,
}

impl Timeline {
    // Keep the source time too: retimed compositions can sample between
    // frames, where the new camera is already active.
    pub(super) fn shot_starts(&self, count: u32) -> Vec<(u32, f64)> {
        let fps = f64::from(self.fps);
        let mut starts = vec![(0, 0.)];
        for t in self.camera.cuts() {
            // Match the comparison made by sample_frame, including fractional
            // cuts. Empty intervals between two samples have no video frame.
            let lower = (t * fps).floor() as u32;
            let first = lower + u32::from(f64::from(lower) / fps < t);
            if first < count {
                if let Some((frame, time)) = starts.last_mut()
                    && *frame == first
                {
                    *time = t;
                } else {
                    starts.push((first, t));
                }
            }
        }
        starts
    }

    fn boundaries(&self, count: u32) -> Vec<u32> {
        self.shot_starts(count)
            .into_iter()
            .map(|(frame, _)| frame)
            .chain([count])
            .collect()
    }

    pub(super) fn check_shots(
        &self,
        count: u32,
        ids: &HashMap<&str, usize>,
    ) -> Result<(), SceneError> {
        if self.shots.is_empty() {
            return Ok(());
        }
        let bounds = self.boundaries(count);
        let valid_text = |s: &str| {
            !s.trim().is_empty() && s.chars().count() <= 512 && !s.chars().any(char::is_control)
        };
        let mut previous = None;
        for (i, cue) in self.shots.iter().enumerate() {
            let invalid = |field: &str, message: &str| {
                SceneError::new(
                    "INVALID_SHOT",
                    format!("timeline.shots[{i}].{field}"),
                    message,
                )
            };
            let starts = &bounds[..bounds.len() - 1];
            let index = starts.binary_search(&cue.start_frame).map_err(|_| {
                let nearest = starts.iter().min_by_key(|f| f.abs_diff(cue.start_frame)).unwrap();
                invalid("start_frame", &format!(
                    "frame {} is not a shot boundary; nearest start is frame {nearest} at {} fps",
                    cue.start_frame, self.fps
                ))
            })?;
            if previous >= Some(cue.start_frame) {
                return Err(invalid(
                    "start_frame",
                    "shot cues must be unique and sorted by frame",
                ));
            }
            previous = Some(cue.start_frame);
            if !valid_text(&cue.intent) {
                return Err(invalid("intent", "expected 1..512 printable characters"));
            }
            let mut seen = HashSet::new();
            for (j, id) in cue.subjects.iter().enumerate() {
                if !ids.contains_key(id.as_str()) || !seen.insert(id) {
                    return Err(invalid(
                        &format!("subjects[{j}]"),
                        "expected a distinct object or instance ID",
                    ));
                }
            }
            let mut last = cue.start_frame;
            for (j, event) in cue.events.iter().enumerate() {
                if !(last..bounds[index + 1]).contains(&event.frame) {
                    return Err(invalid(
                        &format!("events[{j}].frame"),
                        "events must be ordered and inside this shot",
                    ));
                }
                if !valid_text(&event.text) {
                    return Err(invalid(
                        &format!("events[{j}].text"),
                        "expected 1..512 printable characters",
                    ));
                }
                last = event.frame;
            }
        }
        Ok(())
    }
}

impl Animation {
    pub fn shots(&self) -> Vec<Shot<'_>> {
        let mut cues = self.timeline.shots.iter().peekable();
        self.timeline
            .boundaries(self.frame_count())
            .windows(2)
            .enumerate()
            .map(|(i, pair)| Shot {
                index: i + 1,
                start_frame: pair[0],
                end_frame: pair[1],
                cue: cues.next_if(|c| c.start_frame == pair[0]),
            })
            .collect()
    }
}
