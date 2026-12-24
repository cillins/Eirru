//! Inert, local-space snapshots of procedural geometry. Generator code lives
//! outside the renderer. A scene can be rendered offline with no library.
mod mesh;
pub use mesh::TriangleMesh;

use crate::{
    MAX_OBJECTS, Object, Profile, Scene, SceneError, oriented_half_extents,
    validation::{check_id, finite},
};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
    sync::Arc,
};

pub const ASSET_SCHEMA: &str = "eirru.asset/1";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub position: [f32; 3],
    #[serde(default)]
    pub yaw_deg: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Part {
    id: String,
    #[serde(default, skip_serializing_if = "Detail::core")]
    detail: Detail,
    center: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    yaw_deg: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    profile: Option<Profile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    surface: Option<SectionSurface>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mesh: Option<TriangleMesh>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rotation_deg: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tint: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tone: Option<f32>,
}

/// Corresponding convex sections inside a part's unit box. Successive rings
/// wind towards the end of the path. Caps are implicit and never smoothed.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SectionSurface {
    rings: Vec<Vec<[f32; 3]>>,
    #[serde(default)]
    smooth: bool,
}

impl SectionSurface {
    pub fn rings(&self) -> &[Vec<[f32; 3]>] {
        &self.rings
    }
    pub fn smooth(&self) -> bool {
        self.smooth
    }

    fn check(&self, path: &str) -> Result<(), SceneError> {
        let rows = self.rings.len();
        let cols = self.rings.first().map_or(0, Vec::len);
        if !(2..=512).contains(&rows) || !(3..=64).contains(&cols) || rows * cols > 8192 {
            return Err(error(
                path,
                "expected 2..512 rings of 3..64 points, at most 8192 points",
            ));
        }
        let mut prev: Option<(&[[f32; 3]], Vec3)> = None;
        for (i, ring) in self.rings.iter().enumerate() {
            let here = format!("{path}.rings[{i}]");
            if ring.len() != cols || ring.iter().flatten().any(|v| !(-0.5..=0.5).contains(v)) {
                return Err(error(
                    here,
                    "rings must match in length and fit the unit box",
                ));
            }
            let point = |j: usize| Vec3::from(ring[j % cols]);
            // Use the whole ring for the plane, even on thin, high-sided tubes.
            let normal = (1..cols - 1)
                .map(|j| (point(j) - point(0)).cross(point(j + 1) - point(0)))
                .sum::<Vec3>()
                .try_normalize()
                .ok_or_else(|| error(&here, "collapsed section"))?;
            for (j, &vertex) in ring.iter().enumerate() {
                let (a, b, c) = (Vec3::from(vertex), point(j + 1), point(j + 2));
                if (b - a).cross(c - b).dot(normal) <= 0.
                    || (a - point(0)).dot(normal).abs() > 1e-5
                    || (j > 0
                        && j + 1 < cols
                        && (a - point(0)).cross(b - point(0)).dot(normal) <= 0.)
                {
                    return Err(error(
                        here,
                        "expected a planar convex section in winding order",
                    ));
                }
                if let Some((prior, previous)) = prev {
                    let step = a - Vec3::from(prior[j]);
                    if step.dot(normal) <= 0. || step.dot(previous) <= 0. {
                        return Err(error(
                            here,
                            "folded surface, increase bend radius or reduce profile size",
                        ));
                    }
                }
            }
            prev = Some((ring, normal));
        }
        Ok(())
    }
}

/// Parameters identify the chosen variant. Parts are the frozen result, never
/// instructions to evaluate expressions or import the original generator.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    schema: String,
    pub id: String,
    pub version: u32,
    pub label: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub parameters: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub anchors: BTreeMap<String, Anchor>,
    parts: Vec<Part>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub id: String,
    #[serde(default, skip_serializing_if = "Detail::core")]
    pub detail: Detail,
    pub asset: Arc<Asset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub at: [f32; 3],
    #[serde(default)]
    pub yaw_deg: f32,
    #[serde(default = "unit")]
    pub scale: f32,
    // The first physical slot also indexes the one logical motion track.
    #[serde(skip)]
    pub(crate) slots: Range<usize>,
    #[serde(skip)]
    pub(crate) animated_rotation: Option<Quat>,
}
/// Presentation only. Never remove a part from simulation or its anchors.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    #[default]
    Core,
    Action,
    Decor,
}

impl Detail {
    fn core(&self) -> bool {
        *self == Self::Core
    }
    pub fn shown(self, level: crate::Appearance) -> bool {
        use crate::Appearance::*;
        match self {
            Self::Core => true,
            Self::Action => matches!(level, Action | Clay),
            Self::Decor => level == Clay,
        }
    }
}

fn unit() -> f32 {
    1.0
}

fn error(path: impl Into<String>, why: impl Into<String>) -> SceneError {
    SceneError::new("INVALID_ASSET", path, why)
}

fn name(path: &str, s: &str) -> Result<(), SceneError> {
    check_id(path, s)?;
    if s.len() > 192 || s.trim() != s {
        return Err(error(path, "expected a trimmed name up to 192 bytes"));
    }
    Ok(())
}
pub fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_'))
}

#[derive(Debug, Serialize)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub size_m: [f32; 3],
}

impl Asset {
    pub fn parse(bytes: &[u8]) -> Result<Self, SceneError> {
        let a: Self = crate::validation::decode(bytes)?;
        a.check("asset")?;
        Ok(a)
    }
    pub fn part_count(&self) -> usize {
        self.parts.len()
    }
    /// Solve a placement from a named attachment point instead of its origin.
    pub fn align(
        &self,
        anchor: &str,
        at: [f32; 3],
        yaw_deg: f32,
        scale: f32,
    ) -> Result<[f32; 3], SceneError> {
        let a = self.anchors.get(anchor).ok_or_else(|| {
            SceneError::new(
                "UNKNOWN_ANCHOR",
                "anchor",
                format!("unknown anchor {anchor}"),
            )
        })?;
        let offset = Quat::from_rotation_y(yaw_deg.to_radians()) * (Vec3::from(a.position) * scale);
        Ok(finite("at", (Vec3::from(at) - offset).to_array())?.to_array())
    }
    pub fn bounds(&self) -> Bounds {
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        for p in &self.parts {
            let h = oriented_half_extents(p.size, Some(p.yaw_deg), p.rotation_deg);
            let c = Vec3::from(p.center);
            min = min.min(c - h);
            max = max.max(c + h);
        }
        Bounds {
            min: min.to_array(),
            max: max.to_array(),
            size_m: (max - min).to_array(),
        }
    }
    fn check(&self, path: &str) -> Result<(), SceneError> {
        if self.schema != ASSET_SCHEMA {
            return Err(error(format!("{path}.schema"), ASSET_SCHEMA));
        }
        if !valid_key(&self.id) {
            return Err(error(
                format!("{path}.id"),
                "use 1..80 ASCII letters, digits, - or _",
            ));
        }
        if self.version == 0 {
            return Err(error(format!("{path}.version"), "versions start at 1"));
        }
        name(&format!("{path}.label"), &self.label)?;
        for (i, s) in self.tags.iter().enumerate() {
            name(&format!("{path}.tags[{i}]"), s)?;
        }
        for (k, v) in &self.parameters {
            name(&format!("{path}.parameters"), k)?;
            if !(v.is_boolean() || v.is_number() || v.is_string()) {
                return Err(error(
                    format!("{path}.parameters.{k}"),
                    "expected a number, boolean or string",
                ));
            }
        }
        for (k, a) in &self.anchors {
            let here = format!("{path}.anchors.{k}");
            name(&format!("{path}.anchors"), k)?;
            finite(&format!("{here}.position"), a.position)?;
            if !a.yaw_deg.is_finite() {
                return Err(error(here, "invalid yaw"));
            }
        }
        if !(1..=MAX_OBJECTS).contains(&self.parts.len()) {
            return Err(error(
                format!("{path}.parts"),
                format!("expected 1..={MAX_OBJECTS} parts"),
            ));
        }
        let mut ids = HashSet::new();
        for (i, p) in self.parts.iter().enumerate() {
            let here = format!("{path}.parts[{i}]");
            name(&format!("{here}.id"), &p.id)?;
            if !ids.insert(&p.id) {
                return Err(error(format!("{here}.id"), "duplicate part ID"));
            }
            finite(&format!("{here}.center"), p.center)?;
            finite(&format!("{here}.size"), p.size)?;
            if p.size.iter().any(|n| *n <= 0.) {
                return Err(error(format!("{here}.size"), "edges must be positive"));
            }
            if !p.yaw_deg.is_finite() {
                return Err(error(format!("{here}.yaw_deg"), "invalid yaw"));
            }
            if let Some(r) = p.rotation_deg {
                finite(&format!("{here}.rotation_deg"), r)?;
            }
            if let Some(surface) = &p.surface {
                if p.profile.is_some() {
                    return Err(error(
                        format!("{here}.surface"),
                        "choose either surface or profile",
                    ));
                }
                surface.check(&format!("{here}.surface"))?;
            }
            if let Some(mesh) = &p.mesh {
                if p.surface.is_some() || p.profile.is_some() {
                    return Err(error(
                        format!("{here}.mesh"),
                        "choose only one of mesh, surface or profile",
                    ));
                }
                mesh.check(&format!("{here}.mesh"))?;
            }
            if p.tint
                .is_some_and(|rgb| rgb.iter().any(|v| !(0.0..=1.0).contains(v)))
            {
                return Err(error(
                    format!("{here}.tint"),
                    "expected three linear RGB factors in 0..1",
                ));
            }
            if p.tone.is_some_and(|t| !(0.0..=1.).contains(&t)) {
                return Err(error(format!("{here}.tone"), "expected 0..1"));
            }
        }
        if !Vec3::from(self.bounds().size_m).is_finite() {
            return Err(error(path, "bounds overflow"));
        }
        Ok(())
    }
}

impl Instance {
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.asset.label)
    }
    fn rotate(&self, p: [f32; 3]) -> Vec3 {
        let local = Quat::from_rotation_y(self.yaw_deg.to_radians()) * (Vec3::from(p) * self.scale);
        self.animated_rotation.map_or(local, |q| q * local)
    }
    fn anchor_heading(&self, local_yaw: f32) -> f32 {
        let yaw = self.yaw_deg + local_yaw;
        self.animated_rotation.map_or(yaw, |q| {
            let f = q * (Quat::from_rotation_y(yaw.to_radians()) * Vec3::Z);
            f.x.atan2(f.z).to_degrees()
        })
    }
    pub fn anchors(&self) -> BTreeMap<&str, Anchor> {
        self.asset
            .anchors
            .iter()
            .map(|(k, a)| {
                (
                    k.as_str(),
                    Anchor {
                        position: (Vec3::from(self.at) + self.rotate(a.position)).to_array(),
                        yaw_deg: self.anchor_heading(a.yaw_deg),
                    },
                )
            })
            .collect()
    }
    pub(crate) fn expand_all(
        instances: &mut [Self],
        objects: &mut Vec<Object>,
    ) -> Result<(), SceneError> {
        if instances.is_empty() {
            return Ok(());
        }
        let mut ids: HashSet<String> = objects.iter().map(|o| o.id().to_owned()).collect();
        for (i, instance) in instances.iter_mut().enumerate() {
            let path = format!("instances[{i}]");
            instance.asset.check(&format!("{path}.asset"))?;
            name(&format!("{path}.id"), &instance.id)?;
            if let Some(label) = &instance.label {
                name(&format!("{path}.label"), label)?
            }
            if !ids.insert(instance.id.clone()) {
                return Err(SceneError::new(
                    "DUPLICATE_ID",
                    format!("{path}.id"),
                    "instance ID already used",
                ));
            }
            let at = finite(&format!("{path}.at"), instance.at)?;
            if !(instance.scale > 0. && instance.scale.is_finite() && instance.yaw_deg.is_finite())
            {
                return Err(error(&path, "expected a positive scale and a finite yaw"));
            }
            if objects.len() + instance.asset.part_count() > MAX_OBJECTS {
                return Err(SceneError::new(
                    "OBJECT_LIMIT",
                    &path,
                    "expanded scene exceeds object limit",
                ));
            }
            for (key, anchor) in instance.anchors() {
                finite(&format!("{path}.anchors.{key}"), anchor.position)?;
                if !anchor.yaw_deg.is_finite() {
                    return Err(error(&path, "anchor yaw overflow"));
                }
            }
            instance.slots = objects.len()..objects.len() + instance.asset.part_count();
            for p in &instance.asset.parts {
                let id = format!("{}.{}", instance.id, p.id);
                if !ids.insert(id.clone()) {
                    return Err(SceneError::new(
                        "DUPLICATE_ID",
                        &path,
                        format!("duplicate expanded ID {id}"),
                    ));
                }
                let center = at + instance.rotate(p.center);
                let size = Vec3::from(p.size) * instance.scale;
                let yaw = p.yaw_deg + instance.yaw_deg;
                let half = oriented_half_extents(size.to_array(), Some(yaw), p.rotation_deg);
                if size.min_element() <= 0.
                    || !(center.abs() + half).is_finite()
                    || !yaw.is_finite()
                {
                    return Err(error(&path, "part transform exceeds valid range"));
                }
                objects.push(Object::Box {
                    id,
                    center: center.to_array(),
                    size: size.to_array(),
                    yaw_deg: (yaw != 0.).then_some(yaw),
                    profile: p.profile,
                    rotation_deg: p.rotation_deg,
                    tint: p.tint,
                    tone: p.tone,
                });
            }
        }
        Ok(())
    }
}

impl Scene {
    // The oriented box supplies the transform and bounds. Geometry stays in
    // the asset, shared across all animation samples.
    fn part(&self, slot: usize) -> Option<&Part> {
        let instance = &self.instances[self.owner(slot)?];
        Some(&instance.asset.parts[slot - instance.slots.start])
    }

    pub fn surface(&self, slot: usize) -> Option<&SectionSurface> {
        self.part(slot)?.surface.as_ref()
    }

    pub fn mesh(&self, slot: usize) -> Option<&TriangleMesh> {
        self.part(slot)?.mesh.as_ref()
    }

    pub fn horizontal_support(&self, slot: usize) -> bool {
        self.objects[slot].horizontal_box()
            && self
                .part(slot)
                .is_none_or(|p| p.surface.is_none() && p.mesh.is_none())
    }

    /// Filter the instance and the local part independently. Loose primitives
    /// have no asset detail policy. Indexing follows Scene::objects().
    pub fn show_part(&self, slot: usize, level: crate::Appearance) -> bool {
        let Some(index) = self.owner(slot) else {
            return true;
        };
        let instance = &self.instances[index];
        instance.detail.shown(level)
            && instance.asset.parts[slot - instance.slots.start]
                .detail
                .shown(level)
    }
    /// A whole-instance proxy replaces every visible part but is emitted only
    /// once, even when the first local part is decorative.
    pub fn show_proxy(&self, slot: usize, level: crate::Appearance) -> bool {
        self.owner(slot).is_some_and(|i| {
            let v = &self.instances[i];
            v.slots.start == slot
                && v.detail.shown(level)
                && v.asset.parts.iter().any(|part| part.detail.shown(level))
        })
    }

    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }
    pub fn loose_objects(&self) -> &[Object] {
        let n = self
            .instances
            .first()
            .map_or(self.objects.len(), |v| v.slots.start);
        &self.objects[..n]
    }
    pub(crate) fn owner(&self, index: usize) -> Option<usize> {
        if index >= self.objects.len() {
            return None;
        }
        self.instances
            .partition_point(|a| a.slots.start <= index)
            .checked_sub(1)
    }
    pub(crate) fn controller(&self, index: usize) -> usize {
        self.owner(index)
            .map_or(index, |i| self.instances[i].slots.start)
    }
    pub(crate) fn pivot(&self, index: usize) -> Vec3 {
        match self.owner(index) {
            Some(i) => self.instances[i].at.into(),
            None => self.objects[index].origin(),
        }
    }
    pub(crate) fn target_name(&self, index: usize) -> &str {
        match self.owner(index) {
            Some(i) => &self.instances[i].id,
            None => self.objects[index].id(),
        }
    }
    pub(crate) fn translate(&mut self, index: usize, at: [f32; 3]) -> bool {
        let Some(i) = self.owner(index) else {
            return false;
        };
        let instance = &mut self.instances[i];
        instance.at = at;
        for (slot, p) in instance.slots.clone().zip(&instance.asset.parts) {
            let Object::Box { center, .. } = &mut self.objects[slot] else {
                unreachable!()
            };
            *center = (Vec3::from(at) + instance.rotate(p.center)).to_array();
        }
        true
    }
}
