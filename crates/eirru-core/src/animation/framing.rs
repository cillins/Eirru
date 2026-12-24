//! Frame the declared subjects of each camera shot, not every wall or floor.
//! Intentional close-ups are valid edits, so these findings are advisory.
use super::{Animation, Sample, Timeline};
use crate::{Appearance, DirectorPart, Object, Profile, Scene, director_figure};
use glam::{Mat4, Vec3, vec3};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug)]
pub(super) struct Plan {
    shots: Vec<(f64, Vec<usize>)>,
    children: HashMap<usize, Vec<usize>>,
}

impl Timeline {
    pub(super) fn framing_targets(
        &self,
        count: u32,
        ids: &HashMap<&str, usize>,
        tracked: Option<usize>,
        transforms: &super::transform::Plan,
    ) -> Plan {
        // A lone moving prop can be checked even without a shot cue. Never
        // guess which actor is the intended focus of a multi-object scene.
        let mut moving = self
            .clips
            .iter()
            .map(|c| c.target.as_str())
            .chain(
                self.transforms
                    .iter()
                    .filter(|t| t.parent.is_none())
                    .map(|t| t.target.as_str()),
            )
            .chain(self.rigs.iter().map(|rig| rig.target.as_str()));
        let fallback = tracked
            .or_else(|| {
                let first = moving.next()?;
                moving.all(|id| id == first).then(|| ids[first])
            })
            .or_else(|| (ids.len() == 1).then(|| *ids.values().next().unwrap()));
        let mut cues = self.shots.iter().peekable();
        let shots = self
            .shot_starts(count)
            .into_iter()
            .map(|(frame, time)| {
                let mut slots = Vec::new();
                if let Some(cue) = cues.next_if(|c| c.start_frame == frame) {
                    slots.extend(cue.subjects.iter().map(|s| ids[s.as_str()]));
                }
                if slots.is_empty() {
                    slots.extend(fallback);
                }
                (time, slots)
            })
            .collect();

        // Bind a complete assembly once. Track validation already established
        // distinct slots and an acyclic hierarchy, including rig attachments.
        let mut children = HashMap::<usize, Vec<usize>>::new();
        for track in &self.transforms {
            if let Some(parent) = &track.parent {
                children
                    .entry(ids[parent.as_str()])
                    .or_default()
                    .push(ids[track.target.as_str()]);
            }
        }
        for rig in &transforms.rigs {
            let root = ids[rig.description.target.as_str()];
            children
                .entry(root)
                .or_default()
                .extend(rig.slots.iter().copied().filter(|&s| s != root));
        }
        Plan { shots, children }
    }
}

impl Animation {
    pub fn has_framing_subjects(&self) -> bool {
        self.framing_targets
            .shots
            .iter()
            .any(|(_, slots)| !slots.is_empty())
    }
}

/// One record per subject, shot and kind of crop. The part and edges describe
/// the worst sampled frame. Depth clipping has no meaningful pixel distance.
#[derive(Debug, Serialize)]
pub struct FramingWarning {
    pub code: &'static str,
    pub target: String,
    pub shot: usize,
    pub first_frame: u32,
    pub last_frame: u32,
    pub affected_frames: u32,
    pub worst_frame: u32,
    pub part: String,
    pub edges: Vec<&'static str>,
    pub overflow_px: Option<f32>,
}

#[derive(Default)]
pub struct FramingReview {
    warnings: BTreeMap<(usize, usize, &'static str), FramingWarning>,
}

impl FramingReview {
    /// When cutting, the caller supplies the output shot and frame numbers,
    /// but subject selection still follows the source camera clock.
    pub fn observe(
        &mut self,
        a: &Animation,
        sample: &Sample,
        level: Appearance,
        output: Option<(usize, u32)>,
    ) {
        let index = a
            .framing_targets
            .shots
            .partition_point(|(t, _)| *t <= sample.time_s);
        let Some((_, targets)) = a.framing_targets.shots.get(index.saturating_sub(1)) else {
            return;
        };
        if targets.is_empty() {
            return;
        }
        let (shot, frame) = output.unwrap_or_else(|| {
            (
                index,
                sample.frame.unwrap_or_else(|| {
                    // At 25 fps, (29 / 25) * 25 is slightly less than 29.
                    // Compare on the same clock as the cut instead of truncating.
                    let fps = f64::from(a.fps());
                    let lower = (sample.time_s * fps).floor() as u32;
                    (lower + u32::from(f64::from(lower + 1) / fps <= sample.time_s))
                        .min(a.frame_count() - 1)
                }),
            )
        });
        let scene = &sample.scene;
        let view = View {
            scene,
            level,
            matrix: scene.view_projection(),
        };
        let mut pending = Vec::new();
        for &slot in targets {
            let target = scene.target_name(slot);
            let mut extent = Extent::default();
            view.subject(slot, &mut extent);
            if let Some(children) = a.framing_targets.children.get(&slot) {
                pending.extend_from_slice(children);
                while let Some(child) = pending.pop() {
                    view.subject(child, &mut extent);
                    if let Some(next) = a.framing_targets.children.get(&child) {
                        pending.extend_from_slice(next);
                    }
                }
            }
            if extent.edges == 0 {
                continue;
            }
            let code = if extent.intersects {
                "PARTIAL_OUT_OF_FRAME"
            } else {
                "OUT_OF_FRAME"
            };
            let peak = extent.overflow;
            let warning =
                self.warnings
                    .entry((shot, slot, code))
                    .or_insert_with(|| FramingWarning {
                        code,
                        target: target.to_owned(),
                        shot,
                        first_frame: frame,
                        last_frame: frame,
                        affected_frames: 0,
                        worst_frame: frame,
                        part: String::new(),
                        edges: Vec::new(),
                        overflow_px: None,
                    });
            warning.last_frame = frame;
            warning.affected_frames += 1;
            if warning.affected_frames == 1 || peak > warning.overflow_px {
                warning.worst_frame = frame;
                warning.part = scene.objects[extent.part].id().to_owned();
                warning.edges = EDGES
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &s)| (extent.edges & (1 << i) != 0).then_some(s))
                    .collect();
                warning.overflow_px = peak;
            }
        }
    }

    pub fn finish(self) -> Vec<FramingWarning> {
        self.warnings.into_values().collect()
    }
}

const EDGES: [&str; 6] = ["left", "right", "top", "bottom", "near", "far"];

#[derive(Default)]
struct Extent {
    edges: u8,
    intersects: bool,
    overflow: Option<f32>,
    part: usize,
}

struct View<'a> {
    scene: &'a Scene,
    level: Appearance,
    matrix: Mat4,
}

fn ring_vertices(rows: &[[f32; 4]], sides: u32) -> impl Iterator<Item = Vec3> + '_ {
    (0..sides).flat_map(move |col| {
        let (s, c) = (std::f32::consts::TAU * col as f32 / sides as f32).sin_cos();
        rows.iter()
            .map(move |&[y, rx, rz, dz]| vec3(rx * c, y, rz * s + dz))
    })
}

impl View<'_> {
    fn project(&self, point: Vec3) -> (u8, Option<f32>) {
        let clip = self.matrix * point.extend(1.);
        // Depth edges have no meaningful pixel extent. In particular never
        // divide by zero or mirror geometry behind the lens into the image.
        if clip.w < self.scene.camera.near || !clip.is_finite() {
            return (1 << 4, None);
        }
        if clip.w > self.scene.camera.far {
            return (1 << 5, None);
        }
        let x = clip.x / clip.w;
        let y = clip.y / clip.w;
        let limit = 1. + 8. * f32::EPSILON;
        let mut edges = 0;
        if x.abs() > limit {
            edges |= if x < 0. { 1 } else { 2 };
        }
        if y.abs() > limit {
            edges |= if y > 0. { 4 } else { 8 };
        }
        if edges == 0 {
            return (0, None);
        }
        let px = ((x.abs() - 1.) * self.scene.output.width as f32)
            .max((y.abs() - 1.) * self.scene.output.height as f32)
            * 0.5;
        (edges, px.is_finite().then_some(px))
    }

    fn vertices(
        &self,
        extent: &mut Extent,
        index: usize,
        vertices: impl IntoIterator<Item = Vec3>,
    ) {
        let mut common = u8::MAX;
        for point in vertices {
            let (edges, overflow) = self.project(point);
            common &= edges;
            if edges != 0 && (extent.edges == 0 || overflow > extent.overflow) {
                extent.part = index;
                extent.overflow = overflow;
            }
            extent.edges |= edges;
        }
        // Test each part separately: two completely off-screen parts on
        // opposite sides of the screen do not imply a visible subject.
        extent.intersects |= common == 0;
    }

    fn subject(&self, slot: usize, extent: &mut Extent) {
        let scene = self.scene;
        if !scene.visible(slot) {
            return;
        }
        let mut proxy = None;
        if self.level == Appearance::Director
            && let Some(pose) = scene.transform(slot)
            && let Some(part) = pose.rig_part
        {
            match part.director_part() {
                DirectorPart::Hidden => return,
                DirectorPart::Proxy {
                    shape,
                    offset,
                    size,
                } => {
                    if !scene.show_proxy(slot, self.level) {
                        return;
                    }
                    let center = Vec3::from(pose.pivot) + pose.rotation() * (offset * pose.scale);
                    proxy = Some((size * pose.scale, center, Some(shape), pose.rotation()));
                }
                DirectorPart::Original => {}
            }
        }
        let end = if proxy.is_some() {
            slot + 1
        } else {
            scene
                .owner(slot)
                .map_or(slot + 1, |index| scene.instances[index].slots.end)
        };
        for index in slot..end {
            if proxy.is_none() && !scene.show_part(index, self.level) {
                continue;
            }
            let object = &scene.objects[index];
            let rotation = scene.orientation(index);
            let origin = object.origin();
            let (size, center, profile, rotation) = match object {
                Object::Box { size, profile, .. } => {
                    proxy.unwrap_or((Vec3::from(*size), origin, *profile, rotation))
                }
                Object::Car { size, .. } => (
                    Vec3::from(*size),
                    origin + rotation * Vec3::Y * (size[1] * 0.5),
                    None,
                    rotation,
                ),
                Object::Mannequin { height, .. } if self.level == Appearance::Director => (
                    vec3(0.28, 1., 0.28) * *height,
                    origin + Vec3::Y * (0.5 * height),
                    None,
                    rotation,
                ),
                Object::Mannequin { .. } => {
                    if let Some(joints) = scene.joint_sample(index) {
                        let points = joints
                            .sides
                            .iter()
                            .flat_map(|side| {
                                [
                                    side.shoulder_m,
                                    side.elbow_m,
                                    side.wrist_m,
                                    side.hip_m,
                                    side.knee_m,
                                    side.ankle_m,
                                    side.heel_m,
                                    side.toe_m,
                                ]
                            })
                            .chain([joints.crown_m])
                            .map(Vec3::from);
                        self.vertices(extent, index, points);
                    }
                    continue;
                }
            };
            let world = |local: Vec3| center + rotation * (size * local);
            let corners = std::array::from_fn::<_, 8, _>(|i| {
                world(vec3(
                    (i & 1) as f32 - 0.5,
                    ((i >> 1) & 1) as f32 - 0.5,
                    ((i >> 2) & 1) as f32 - 0.5,
                ))
            });
            let mesh = scene.mesh(index).filter(|_| proxy.is_none());
            let surface = scene.surface(index).filter(|_| proxy.is_none());
            let actor = matches!(object, Object::Mannequin { .. });
            if !actor && profile.is_none() && surface.is_none() && mesh.is_none() {
                self.vertices(extent, index, corners);
                continue;
            }
            // Coarse acceptance only. A corner outside the viewport does
            // not imply that the curved or tapered shape is actually cropped.
            if corners.iter().all(|&p| self.project(p).0 == 0) {
                extent.intersects = true;
                continue;
            }
            if let Some(mesh) = mesh {
                self.vertices(
                    extent,
                    index,
                    mesh.vertices().iter().map(|&p| world(p.into())),
                );
            } else if let Some(surface) = surface {
                self.vertices(
                    extent,
                    index,
                    surface.rings().iter().flatten().map(|&p| world(p.into())),
                );
            } else if let Some(profile) = profile {
                self.vertices(
                    extent,
                    index,
                    ring_vertices(&profile.sections(), Profile::SIDES).map(world),
                );
            } else if let Object::Mannequin { height, .. } = object {
                use director_figure::{HEAD_CENTER, SIDES};
                let body = director_figure::column();
                let head = director_figure::head();
                let points = ring_vertices(&body, SIDES)
                    .chain(ring_vertices(&head, SIDES).map(|p| p + HEAD_CENTER));
                self.vertices(
                    extent,
                    index,
                    points.map(|p| origin + rotation * (p * *height)),
                );
            }
        }
    }
}
