use super::{Action, Animation};
use crate::SceneError;

impl Animation {
    /// Stretch a movement around one fixed time. Scaling both ramps by the same
    /// factor keeps the path position at the anchor, even during acceleration.
    /// The camera, all other actions and the original document remain locked.
    pub fn retime(&self, clip_id: &str, factor: f64, anchor_s: f64) -> Result<Self, SceneError> {
        let index = self
            .clips()
            .iter()
            .position(|clip| clip.id == clip_id)
            .ok_or_else(|| {
                SceneError::new("UNKNOWN_CLIP", "clip", format!("unknown clip {clip_id}"))
            })?;
        let before = &self.clips()[index];
        if !matches!(before.action, Action::Move | Action::Walk | Action::Shuffle) {
            return Err(SceneError::new(
                "INVALID_ACTION",
                "clip",
                "only walk, shuffle and move have a path speed",
            ));
        }
        if !factor.is_finite() || factor <= 0.0 {
            return Err(SceneError::new(
                "INVALID_FACTOR",
                "factor",
                "expected a finite, positive speed multiplier",
            ));
        }
        if !(before.start_s..=before.end_s).contains(&anchor_s) {
            return Err(SceneError::new(
                "INVALID_ANCHOR",
                "anchor",
                format!(
                    "anchor must be in the resolved interval {}..={} s",
                    before.start_s, before.end_s
                ),
            ));
        }
        let conflict = |msg: String| {
            SceneError::new("RETIME_CONFLICT", format!("timeline.clips[{index}]"), msg)
        };
        if factor != 1.0 && self.timeline.camera.subject.as_deref() == Some(&before.target) {
            return Err(conflict(format!(
                "the locked camera tracks {}. Use a fixed shot or edit the camera track",
                before.target
            )));
        }
        let mut timeline = self.timeline.clone();
        let change = &mut timeline.clips[index];
        change.start_s = anchor_s + (before.start_s - anchor_s) / factor;
        change.end_s = anchor_s + (before.end_s - anchor_s) / factor;
        change.ramp_s = Some((before.ramp_s / factor).min((change.end_s - change.start_s) * 0.5));
        let requested = change.start_s;
        let mut base = self.base.clone();
        base.revision = base.revision.checked_add(1).ok_or_else(|| {
            SceneError::new("REVISION_LIMIT", "revision", "revision counter exhausted")
        })?;
        let output = Self::compile(base, timeline)?;
        for (i, (old, new)) in self.clips().iter().zip(output.clips()).enumerate() {
            let expected = if i == index { requested } else { old.start_s };
            if new.start_s != expected {
                return Err(conflict(format!(
                    "{} would change the start of {} from {:.6} to {:.6} s to clear the road. Choose a smaller change",
                    before.id, new.id, expected, new.start_s
                )));
            }
        }
        Ok(output)
    }
}
