use super::{Action, Animation, CameraMode, Clip, ResolvedClip, Timeline};
use crate::{
    Object, Scene, SceneError,
    validation::{check_id, finite},
};
use glam::{Vec3, vec3};
use std::collections::{BTreeMap, HashMap};

fn issue(i: usize, field: &str, code: &'static str, reason: impl Into<String>) -> SceneError {
    SceneError::new(code, format!("timeline.clips[{i}].{field}"), reason)
}

impl Timeline {
    fn frame_count(&self, scene: &Scene) -> Result<u32, SceneError> {
        if !(1..=120).contains(&self.fps) {
            return Err(SceneError::new(
                "INVALID_FPS",
                "timeline.fps",
                "expected an integer between 1 and 120",
            ));
        }
        let ticks = self.duration_s * self.fps as f64;
        if !ticks.is_finite()
            || !(1.0..=7200.0).contains(&ticks.round())
            || (ticks - ticks.round()).abs() > 1e-6
        {
            return Err(SceneError::new(
                "INVALID_DURATION",
                "timeline.duration_s",
                "duration × fps must give a whole number of frames in 1..=7200",
            ));
        }
        let count = ticks.round() as u32;
        let output = scene.output();
        if u64::from(output.width) * u64::from(output.height) * u64::from(count) > 4_000_000_000 {
            return Err(SceneError::new(
                "EXPORT_LIMIT",
                "timeline.duration_s",
                "shot exceeds four billion output pixels",
            ));
        }
        if self.clips.len() > 4096 {
            return Err(SceneError::new(
                "CLIP_LIMIT",
                "timeline.clips",
                "at most 4096 clips",
            ));
        }
        if self
            .preview_s
            .is_some_and(|s| !(0.0..self.duration_s).contains(&s))
        {
            return Err(SceneError::new(
                "TIME_OUT_OF_RANGE",
                "timeline.preview_s",
                "preview must be within the encoded interval",
            ));
        }
        if self.clips.is_empty()
            && self.transforms.is_empty()
            && self.rigs.is_empty()
            && self.duel.is_none()
            && !matches!(
                self.camera.mode,
                CameraMode::Dolly | CameraMode::Orbit | CameraMode::Keyframes
            )
        {
            return Err(SceneError::new(
                "EMPTY_TIMELINE",
                "timeline.clips",
                "add an action or a moving camera",
            ));
        }
        Ok(count)
    }
}

impl Clip {
    fn resolve(
        &self,
        i: usize,
        obj: &Object,
        pivot: Vec3,
        previous: Option<&ResolvedClip>,
        terrain: Option<&crate::Terrain>,
    ) -> Result<ResolvedClip, SceneError> {
        let bad = |field: &str, msg: &str| issue(i, field, "INVALID_ACTION", msg);
        let from = previous.map_or(pivot, |p| Vec3::from(p.to));
        let from_forward =
            previous.map_or_else(|| obj.forward().map(|v| v.to_array()), |p| p.to_forward);
        let mut to = from;
        let mut heading = from_forward;
        let mut length_m = 0.0;
        let mut route = vec![];
        let mut ramp = 0.0;
        let moving = matches!(self.action, Action::Walk | Action::Shuffle | Action::Move);
        if self.to.is_some() != moving {
            return Err(bad("to", "walk, shuffle and move require a destination"));
        }
        if self.forward.is_some() != (self.action == Action::Turn) {
            return Err(bad("forward", "only turn requires a new forward direction"));
        }
        if !moving && self.ramp_s.is_some() {
            return Err(bad(
                "ramp_s",
                "ramp_s applies only to walk, shuffle and move",
            ));
        }
        if self.after_clear.is_some() && !matches!(self.action, Action::Walk | Action::Shuffle) {
            return Err(bad(
                "after_clear",
                "only walk and shuffle may wait for a vehicle",
            ));
        }
        match (obj, self.action) {
            (
                Object::Mannequin { .. },
                Action::Idle | Action::Stop | Action::Walk | Action::Shuffle | Action::Turn,
            )
            | (Object::Box { .. } | Object::Car { .. }, Action::Move) => {}
            _ => {
                return Err(bad(
                    "action",
                    "mannequins use idle, walk, shuffle, turn or stop. Cars and boxes use move",
                ));
            }
        }
        if let Some(end) = self.to {
            to = finite(&format!("timeline.clips[{i}].to"), end)?;
            if let (Some(t), Object::Mannequin { height, .. }) = (terrain, obj) {
                if !t.contains(to, height * 0.17) {
                    return Err(issue(
                        i,
                        "to",
                        "OFF_TERRAIN",
                        "leave space for both feet inside the terrain boundary",
                    ));
                }
                to = t.project(to);
                route = t.route(from, to);
            }
            let delta = to - from;
            length_m = route.last().map_or_else(|| delta.length(), |v| v.0);
            if !length_m.is_finite() || length_m < 1e-5 {
                return Err(bad("to", "expected a distinct, reachable position"));
            }
            if !matches!(obj, Object::Box { .. }) && delta.y != 0.0 && route.is_empty() {
                return Err(bad(
                    "to",
                    "driving requires level ground, use terrain for a sloping walk",
                ));
            }
            if self.action == Action::Walk {
                heading = Some(if route.is_empty() {
                    (delta / length_m).to_array()
                } else {
                    delta.with_y(0.).normalize().to_array()
                });
            }
            if matches!(obj, Object::Car { .. })
                && obj.forward().unwrap().dot(delta / length_m) < 0.99999
            {
                return Err(bad("to", "car must travel along its forward axis"));
            }
            let span = self.end_s - self.start_s;
            if self.action == Action::Shuffle
                && (terrain.is_some()
                    || Vec3::from(heading.unwrap()).dot(delta / length_m).abs() > 0.65)
            {
                return Err(bad("to", "shuffle needs a lateral path on a level floor"));
            }
            let default = if matches!(self.action, Action::Walk | Action::Shuffle) {
                0.22f64.min(span * 0.25)
            } else {
                0.0
            };
            ramp = self.ramp_s.unwrap_or(default);
            if !ramp.is_finite() || ramp < 0.0 || ramp > span * 0.5 {
                return Err(bad(
                    "ramp_s",
                    "ramp time must be between zero and half the clip duration",
                ));
            }
        }
        if let Some(f) = self.forward {
            let v = finite(&format!("timeline.clips[{i}].forward"), f)?;
            let horizontal = vec3(v.x, 0.0, v.z)
                .try_normalize()
                .ok_or_else(|| bad("forward", "nonzero horizontal direction required"))?;
            heading = Some(horizontal.to_array());
        }
        let inherited = previous.and_then(|c| c.stagger_m);
        let from_stagger_m = inherited.unwrap_or(0.);
        if let Some(split) = self.stagger_m
            && !(self.action == Action::Turn
                && terrain.is_none()
                && matches!(obj,Object::Mannequin{height,..} if split.abs()<=0.12*height))
        {
            return Err(bad(
                "stagger_m",
                "change stance on a flat turn, at most 12% of height per foot",
            ));
        }
        if self.action == Action::Walk && from_stagger_m != 0. {
            return Err(bad(
                "action",
                "bring stagger_m back to zero on a turn before resuming a forward walk",
            ));
        }
        let offset_m = previous.map_or(0.0, |p| p.offset_m + p.length_m);
        Ok(ResolvedClip {
            id: self.id.clone(),
            target: self.target.clone(),
            action: self.action,
            requested_start_s: self.start_s,
            start_s: self.start_s,
            end_s: self.end_s,
            ramp_s: ramp,
            from: from.to_array(),
            to: to.to_array(),
            from_forward,
            to_forward: heading,
            length_m,
            route,
            offset_m,
            peak_speed_m_s: 0.0,
            clearance_s: None,
            from_stagger_m,
            stagger_m: self.stagger_m.or(inherited),
        })
    }
}

impl Animation {
    pub(crate) fn compile(mut base: Scene, mut timeline: Timeline) -> Result<Self, SceneError> {
        if base.schema() != crate::SHOT_SCHEMA
            && (!timeline.transforms.is_empty()
                || !timeline.rigs.is_empty()
                || !timeline.shots.is_empty()
                || timeline.camera.mode == CameraMode::Keyframes)
        {
            return Err(SceneError::new(
                "INVALID_FIELD",
                "timeline",
                "shot cues, rigs, transforms and camera keyframes require director.animation/0.3",
            ));
        }
        let authored_end = timeline.duration_s;
        super::keyframe::sync_time(&mut timeline.duration_s, timeline.fps);
        // A clip ending at the authored duration must end at the normalized
        // endpoint too. Preserve other continuous clip times and ramps.
        if timeline.duration_s != authored_end {
            for clip in &mut timeline.clips {
                if clip.end_s == authored_end {
                    clip.end_s = timeline.duration_s;
                }
            }
        }
        let count = timeline.frame_count(&base)?;
        for track in &mut timeline.transforms {
            track.sync_times(timeline.fps);
        }
        for key in &mut timeline.camera.keys {
            super::keyframe::sync_time(&mut key.time_s, timeline.fps);
        }
        let ids: HashMap<_, _> = base
            .loose_objects()
            .iter()
            .enumerate()
            .map(|(i, obj)| (obj.id(), i))
            .chain(
                base.instances()
                    .iter()
                    .map(|v| (v.id.as_str(), v.slots.start)),
            )
            .collect();
        let subject = timeline.camera.check(
            &ids,
            base.camera(),
            timeline.duration_s,
            base.output.width as f32 / base.output.height as f32,
        )?;
        timeline.check_shots(count, &ids)?;
        let mut clip_ids = HashMap::new();
        let mut tracks: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, c) in timeline.clips.iter().enumerate() {
            check_id(&format!("timeline.clips[{i}].id"), &c.id)?;
            if clip_ids.insert(c.id.as_str(), i).is_some() {
                return Err(issue(i, "id", "DUPLICATE_ID", "clip ID must be unique"));
            }
            let &object = ids.get(c.target.as_str()).ok_or_else(|| {
                issue(
                    i,
                    "target",
                    "UNKNOWN_TARGET",
                    format!("unknown object {}", c.target),
                )
            })?;
            if !(0.0..timeline.duration_s).contains(&c.start_s) {
                return Err(issue(
                    i,
                    "start_s",
                    "INVALID_TIME",
                    "start must be inside the shot",
                ));
            }
            if !(c.start_s < c.end_s && c.end_s <= timeline.duration_s) {
                return Err(issue(
                    i,
                    "end_s",
                    "INVALID_TIME",
                    "end must be after start and within the shot",
                ));
            }
            tracks.entry(object).or_default().push(i);
        }
        let pair = timeline
            .duel
            .as_ref()
            .map(|d| d.check(&base, &ids, timeline.duration_s))
            .transpose()?;
        if let Some(actors) = pair {
            for index in actors {
                tracks.entry(index).or_default();
            }
        }
        if base.terrain().is_some() {
            for (i, object) in base.objects.iter().enumerate() {
                if matches!(object, Object::Mannequin { .. }) {
                    tracks.entry(i).or_default();
                }
            }
        }
        if timeline.rigs.len()
            + base
                .objects
                .iter()
                .filter(|o| matches!(o, Object::Car { .. }))
                .count()
            + tracks
                .keys()
                .filter(|&&i| matches!(base.objects[i], Object::Mannequin { .. }))
                .count()
            > 64
        {
            return Err(SceneError::new(
                "ANIMATION_LIMIT",
                "objects",
                "at most 64 cars, vehicle rigs and articulated mannequins per animation",
            ));
        }
        let mut transforms =
            super::transform::Plan::compile(&base, &timeline, &ids, &tracks, count)?;
        let framing_targets = timeline.framing_targets(count, &ids, subject, &transforms);
        let mut slots: Vec<Option<ResolvedClip>> =
            (0..timeline.clips.len()).map(|_| None).collect();
        for (&object, track) in &mut tracks {
            track.sort_by(|&a, &b| {
                timeline.clips[a]
                    .start_s
                    .total_cmp(&timeline.clips[b].start_s)
            });
            let mut previous: Option<usize> = None;
            for &i in track.iter() {
                let clip = &timeline.clips[i];
                let prev = previous.and_then(|j| slots[j].as_ref());
                if let Some(prev) = prev
                    && prev.end_s > clip.start_s
                {
                    return Err(issue(
                        i,
                        "start_s",
                        "TIME_CONFLICT",
                        format!("{} and {} overlap on {}", prev.id, clip.id, clip.target),
                    ));
                }
                slots[i] = Some(clip.resolve(
                    i,
                    &base.objects[object],
                    base.pivot(object),
                    prev,
                    base.terrain(),
                )?);
                previous = Some(i);
            }
        }
        let mut resolved: Vec<_> = slots.into_iter().map(Option::unwrap).collect();
        for (i, clip) in timeline.clips.iter().enumerate() {
            if let Some(gate) = &clip.after_clear {
                let &j = clip_ids.get(gate.clip.as_str()).ok_or_else(|| {
                    issue(
                        i,
                        "after_clear.clip",
                        "UNKNOWN_CLIP",
                        "unknown vehicle clip",
                    )
                })?;
                let vehicle = ids[resolved[j].target.as_str()];
                let person = ids[clip.target.as_str()];
                let time = clearance(
                    i,
                    &resolved[i],
                    &resolved[j],
                    &base.objects[vehicle],
                    &base.objects[person],
                    gate.margin_m,
                )?;
                let plan = &mut resolved[i];
                plan.start_s = plan.start_s.max(time);
                plan.clearance_s = Some(time);
                if plan.start_s >= plan.end_s {
                    return Err(issue(
                        i,
                        "after_clear",
                        "TIME_CONFLICT",
                        format!("{} does not clear before {} ends", gate.clip, clip.id),
                    ));
                }
                plan.ramp_s = plan.ramp_s.min(plan.duration() * 0.5);
            }
            let plan = &mut resolved[i];
            plan.peak_speed_m_s =
                (f64::from(plan.length_m) / (plan.duration() - plan.ramp_s)) as f32;
            if !plan.peak_speed_m_s.is_finite() || !(plan.offset_m + plan.length_m).is_finite() {
                return Err(issue(
                    i,
                    "end_s",
                    "INVALID_TIME",
                    "motion speed or distance overflows",
                ));
            }
            if let Object::Car { size, .. } = base.objects[ids[clip.target.as_str()]]
                && !((plan.offset_m + plan.length_m) / (size[1] * super::TIRE_RADIUS_RATIO))
                    .is_finite()
            {
                return Err(issue(
                    i,
                    "to",
                    "INVALID_ACTION",
                    "wheel rotation exceeds numerical range",
                ));
            }
            if let Object::Mannequin { height, .. } = base.objects[ids[clip.target.as_str()]]
                && plan.peak_speed_m_s > 1.5 * height
            {
                return Err(issue(
                    i,
                    "end_s",
                    "TIME_CONFLICT",
                    format!(
                        "{} needs {:.2} m/s after scheduling. Extend the walk interval",
                        plan.id, plan.peak_speed_m_s
                    ),
                ));
            }
        }
        // Keep the shadow map fixed for the complete shot to prevent shimmer
        // as a moving object enters or leaves the camera's field of view.
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        for (i, object) in base.objects.iter().enumerate() {
            if transforms.contains(base.controller(i)) {
                continue;
            }
            let (low, high) = match object {
                Object::Box {
                    size,
                    yaw_deg,
                    rotation_deg,
                    ..
                } => {
                    let half = crate::oriented_half_extents(*size, *yaw_deg, *rotation_deg);
                    (-half, half)
                }
                Object::Car { size, .. } => {
                    let radius = size[0].hypot(size[2]) * 0.5;
                    (vec3(-radius, 0.0, -radius), vec3(radius, size[1], radius))
                }
                Object::Mannequin { height, .. } => (
                    vec3(-0.4, 0.0, -0.4) * *height,
                    vec3(0.4, 1.05, 0.4) * *height,
                ),
            };
            let relative = object.origin() - base.pivot(i);
            for p in std::iter::once(object.origin()).chain(
                tracks
                    .get(&base.controller(i))
                    .into_iter()
                    .flatten()
                    .flat_map(|&j| {
                        std::iter::once(Vec3::from(resolved[j].to) + relative)
                            .chain(resolved[j].route.iter().map(|k| k.1))
                    }),
            ) {
                min = min.min(p + low);
                max = max.max(p + high);
            }
        }
        transforms.prepare(&base, &timeline, count, &mut min, &mut max)?;
        if let Some(t) = base.terrain() {
            let (lo, hi) = t.bounds();
            min = min.min(lo - Vec3::Y * 0.15);
            max = max.max(hi);
        }
        if !base.objects.is_empty() {
            if !(max - min).length().is_finite() {
                return Err(SceneError::new(
                    "INVALID_BOUNDS",
                    "objects",
                    "animated bounds overflow",
                ));
            }
            base.light_bounds = Some((min, max));
        }
        let animation = Self {
            floor: super::support::Floor::from_scene(&base, &tracks, &transforms),
            framing_targets,
            transforms,
            base,
            timeline,
            count,
            resolved,
            tracks,
            subject,
            pair,
        };
        animation.check_contacts()?;
        // Catch degeneracy before the first frame is exported.
        for frame in 0..=count {
            animation.camera_at(frame as f64 / animation.fps() as f64)?;
        }
        Ok(animation)
    }
}

fn clearance(
    i: usize,
    walk: &ResolvedClip,
    drive: &ResolvedClip,
    vehicle: &Object,
    walker: &Object,
    margin: f32,
) -> Result<f64, SceneError> {
    let Object::Car { size, .. } = vehicle else {
        return Err(issue(
            i,
            "after_clear.clip",
            "INVALID_GATE",
            "expected a car's move clip",
        ));
    };
    let Object::Mannequin { height, .. } = walker else {
        unreachable!()
    };
    if !margin.is_finite() || margin < 0.0 {
        return Err(issue(
            i,
            "after_clear.margin_m",
            "INVALID_GATE",
            "clearance margin must be nonnegative",
        ));
    }
    let origin = Vec3::from(drive.from);
    let dir = (Vec3::from(drive.to) - origin).normalize();
    let fwd = vehicle.forward().unwrap();
    let extent = 0.5 * (fwd.dot(dir).abs() * size[2] + fwd.cross(Vec3::Y).dot(dir).abs() * size[0]);
    // Require the rear bumper to be beyond the entire projected walking
    // corridor, including the actor's half-width, not just its centerline.
    let far = (Vec3::from(walk.from) - origin)
        .dot(dir)
        .max((Vec3::from(walk.to) - origin).dot(dir));
    let distance = far + extent + height * 0.20 + margin;
    if distance > drive.length_m {
        return Err(issue(
            i,
            "after_clear",
            "CLEARANCE_BLOCKED",
            format!(
                "{} ends before the rear clears the walking corridor",
                drive.id
            ),
        ));
    }
    Ok(if distance <= 0.0 {
        0.0
    } else {
        drive.arrival(f64::from(distance) / f64::from(drive.length_m))
    })
}
