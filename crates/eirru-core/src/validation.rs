use crate::{
    ANIMATION_SCHEMA, Animation, Camera, Document, Object, Output, SCHEMA, Scene,
    animation::Timeline,
};
use glam::Vec3;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

pub const MAX_INPUT_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_OBJECTS: usize = 4096;
pub const MAX_SIDE: u32 = 8192;
pub const MAX_PIXELS: u64 = 4096 * 4096;

#[derive(Debug, thiserror::Error, Serialize)]
#[error("{path}: {message}")]
pub struct SceneError {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

impl SceneError {
    pub(crate) fn new(
        code: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }

    fn json(path: &str, error: serde_json::Error) -> Self {
        let message = error.to_string();
        let mut path = path.trim_matches('.').to_owned();
        // Serde reports missing/extra fields on their parent container.
        for prefix in ["missing field `", "unknown field `", "duplicate field `"] {
            if let Some((name, _)) = message.strip_prefix(prefix).and_then(|s| s.split_once('`')) {
                if path.rsplit('.').next() != Some(name) {
                    if !path.is_empty() {
                        path.push('.');
                    }
                    path.push_str(name);
                }
                break;
            }
        }
        if path.is_empty() {
            path.push('$');
        }
        let code = if error.is_data() {
            "INVALID_FIELD"
        } else {
            "INVALID_JSON"
        };
        Self::new(code, path, message)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    schema: String,
    id: String,
    revision: u64,
    seed: u64,
    objects: Vec<Fields>,
    #[serde(default)]
    instances: Vec<crate::Instance>,
    camera: Camera,
    output: Output,
    #[serde(default, deserialize_with = "present")]
    terrain: Option<crate::Terrain>,
    #[serde(default, deserialize_with = "present")]
    timeline: Option<Timeline>,
}

// Deserialize the fields directly to keep errors such as objects[2].feet[1]
// intact. Only the fields belonging to the selected kind survive validation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    id: String,
    kind: String,
    #[serde(default, deserialize_with = "present")]
    center: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    size: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    feet: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    forward: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    height: Option<f32>,
    #[serde(default, deserialize_with = "present")]
    ground: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    tone: Option<f32>,
    #[serde(default, deserialize_with = "present")]
    yaw_deg: Option<f32>,
    #[serde(default, deserialize_with = "present")]
    rotation_deg: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    tint: Option<[f32; 3]>,
    #[serde(default, deserialize_with = "present")]
    profile: Option<crate::Profile>,
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

pub(crate) fn finite(path: &str, values: [f32; 3]) -> Result<Vec3, SceneError> {
    for (i, v) in values.iter().enumerate() {
        if !v.is_finite() {
            return Err(SceneError::new(
                "NON_FINITE",
                format!("{path}[{i}]"),
                "expected a finite number",
            ));
        }
    }
    Ok(Vec3::from(values))
}

pub(crate) fn check_id(path: &str, id: &str) -> Result<(), SceneError> {
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return Err(SceneError::new(
            "INVALID_ID",
            path,
            "expected a non-blank ID without control characters",
        ));
    }
    Ok(())
}

impl Fields {
    fn checked(self, index: usize, extended: bool, oriented: bool) -> Result<Object, SceneError> {
        let path = |field: &str| format!("objects[{index}].{field}");
        let missing = |field: &str| {
            SceneError::new(
                "MISSING_FIELD",
                path(field),
                "required for this object kind",
            )
        };
        let extra = |field: &str, used: bool| {
            if used {
                return Err(SceneError::new(
                    "UNEXPECTED_FIELD",
                    path(field),
                    "field does not belong to this object kind",
                ));
            }
            Ok(())
        };
        extra(
            "ground",
            self.ground.is_some() && !(extended && self.kind == "car"),
        )?;
        extra(
            "tone",
            self.tone.is_some() && !(extended && self.kind == "box"),
        )?;
        extra(
            "yaw_deg",
            self.yaw_deg.is_some() && !(oriented && self.kind == "box"),
        )?;
        extra(
            "rotation_deg",
            self.rotation_deg.is_some() && !(oriented && self.kind == "box"),
        )?;
        extra(
            "tint",
            self.tint.is_some() && !(oriented && self.kind == "box"),
        )?;
        extra(
            "profile",
            self.profile.is_some() && !(oriented && self.kind == "box"),
        )?;
        match self.kind.as_str() {
            "car" if extended => {
                extra("feet", self.feet.is_some())?;
                extra("height", self.height.is_some())?;
                extra("center", self.center.is_some())?;
                let ground = self.ground.ok_or_else(|| missing("ground"))?;
                let forward = self.forward.ok_or_else(|| missing("forward"))?;
                let size = self.size.ok_or_else(|| missing("size"))?;
                finite(&path("ground"), ground)?;
                let dir = finite(&path("forward"), forward)?;
                if dir.x == 0.0 && dir.z == 0.0 {
                    return Err(SceneError::new(
                        "INVALID_FORWARD",
                        path("forward"),
                        "expected a horizontal direction",
                    ));
                }
                finite(&path("size"), size)?;
                for (axis, edge) in size.iter().enumerate() {
                    if *edge <= 0.0 || !(4.4 / *edge).is_finite() {
                        return Err(SceneError::new(
                            "INVALID_SIZE",
                            path(&format!("size[{axis}]")),
                            "car dimensions must be positive and support finite scaling",
                        ));
                    }
                }
                Ok(Object::Car {
                    id: self.id,
                    ground,
                    size,
                    forward,
                })
            }
            "box" => {
                extra("feet", self.feet.is_some())?;
                extra("height", self.height.is_some())?;
                extra("forward", self.forward.is_some())?;
                let center = self.center.ok_or_else(|| missing("center"))?;
                let size = self.size.ok_or_else(|| missing("size"))?;
                let c = finite(&path("center"), center)?;
                let s = finite(&path("size"), size)?;
                for (axis, v) in size.iter().enumerate() {
                    if *v <= 0.0 {
                        return Err(SceneError::new(
                            "INVALID_SIZE",
                            path(&format!("size[{axis}]")),
                            "box edge must be positive",
                        ));
                    }
                }
                if self.yaw_deg.is_some_and(|yaw| !yaw.is_finite()) {
                    return Err(SceneError::new(
                        "INVALID_YAW",
                        path("yaw_deg"),
                        "expected a finite rotation in degrees",
                    ));
                }
                if let Some(r) = self.rotation_deg {
                    finite(&path("rotation_deg"), r)?;
                }
                if self
                    .tint
                    .is_some_and(|rgb| rgb.iter().any(|v| !(0.0..=1.0).contains(v)))
                {
                    return Err(SceneError::new(
                        "INVALID_TINT",
                        path("tint"),
                        "expected three linear RGB factors in 0..1",
                    ));
                }
                let half =
                    crate::oriented_half_extents(s.to_array(), self.yaw_deg, self.rotation_deg);
                if !(c + half).is_finite() || !(c - half).is_finite() {
                    return Err(SceneError::new(
                        "INVALID_SIZE",
                        path("size"),
                        "box bounds overflow",
                    ));
                }
                if self.tone.is_some_and(|t| !(0.0..=1.0).contains(&t)) {
                    return Err(SceneError::new(
                        "INVALID_TONE",
                        path("tone"),
                        "linear gray must be within [0, 1]",
                    ));
                }
                Ok(Object::Box {
                    tone: self.tone,
                    yaw_deg: self.yaw_deg,
                    rotation_deg: self.rotation_deg,
                    tint: self.tint,
                    profile: self.profile,
                    id: self.id,
                    center,
                    size,
                })
            }
            "mannequin" => {
                extra("size", self.size.is_some())?;
                extra("center", self.center.is_some())?;
                let feet = self.feet.ok_or_else(|| missing("feet"))?;
                let height = self.height.ok_or_else(|| missing("height"))?;
                let forward = self.forward.ok_or_else(|| missing("forward"))?;
                let origin = finite(&path("feet"), feet)?;
                let direction = finite(&path("forward"), forward)?;
                if !height.is_finite()
                    || height <= 0.0
                    || !(origin + Vec3::Y * height).is_finite()
                    || (extended && !(1.8 / height).is_finite())
                {
                    return Err(SceneError::new(
                        "INVALID_HEIGHT",
                        path("height"),
                        "height must be finite and positive",
                    ));
                }
                if direction.x == 0.0 && direction.z == 0.0 {
                    return Err(SceneError::new(
                        "INVALID_FORWARD",
                        path("forward"),
                        "upright mannequin needs a nonzero horizontal direction",
                    ));
                }
                Ok(Object::Mannequin {
                    id: self.id,
                    feet,
                    height,
                    forward,
                })
            }
            _ => Err(SceneError::new(
                "UNKNOWN_KIND",
                path("kind"),
                if extended {
                    "expected box, mannequin or car"
                } else {
                    "expected box or mannequin"
                },
            )),
        }
    }
}

pub(crate) fn check_output(output: &Output) -> Result<(), SceneError> {
    if output.pass != "clay" {
        return Err(SceneError::new(
            "UNSUPPORTED_PASS",
            "output.pass",
            "only clay is supported",
        ));
    }
    for (field, side) in [("width", output.width), ("height", output.height)] {
        if !(1..=MAX_SIDE).contains(&side) {
            return Err(SceneError::new(
                "INVALID_RESOLUTION",
                format!("output.{field}"),
                format!("expected 1..={MAX_SIDE} pixels"),
            ));
        }
    }
    if u64::from(output.width) * u64::from(output.height) > MAX_PIXELS {
        return Err(SceneError::new(
            "PIXEL_LIMIT",
            "output",
            format!("at most {MAX_PIXELS} pixels"),
        ));
    }
    Ok(())
}

pub(crate) fn check_camera(camera: &Camera, aspect: f32) -> Result<(), SceneError> {
    let eye = finite("camera.eye", camera.eye)?;
    let target = finite("camera.target", camera.target)?;
    let up = finite("camera.up", camera.up)?
        .try_normalize()
        .ok_or_else(|| SceneError::new("INVALID_UP", "camera.up", "up must have nonzero length"))?;
    let view = (target - eye).try_normalize().ok_or_else(|| {
        SceneError::new(
            "INVALID_CAMERA",
            "camera.target",
            "target must differ from eye",
        )
    })?;
    if view.cross(up).length_squared() < 1e-12 {
        return Err(SceneError::new(
            "INVALID_UP",
            "camera.up",
            "up cannot be parallel to view direction",
        ));
    }
    if !(camera.fov_y_deg > 0.0 && camera.fov_y_deg < 180.0) {
        return Err(SceneError::new(
            "INVALID_FOV",
            "camera.fov_y_deg",
            "vertical FOV must be strictly between 0 and 180 degrees",
        ));
    }
    // Both the perspective scale and its product are needed to invert the
    // projection for depth reconstruction. Check the same f32 precision here.
    let focal = (camera.fov_y_deg.to_radians() * 0.5).tan().recip();
    if !((focal / aspect) * focal).is_finite() {
        return Err(SceneError::new(
            "INVALID_FOV",
            "camera.fov_y_deg",
            "vertical FOV is too small for the projection matrix",
        ));
    }
    if !camera.near.is_finite() || camera.near <= 0.0 {
        return Err(SceneError::new(
            "INVALID_CLIP",
            "camera.near",
            "near must be finite and positive",
        ));
    }
    if !camera.far.is_finite() || camera.far <= camera.near {
        return Err(SceneError::new(
            "INVALID_CLIP",
            "camera.far",
            "far must be finite and greater than near",
        ));
    }
    if !camera.near.recip().is_finite() || eye + view * camera.near == eye {
        return Err(SceneError::new(
            "INVALID_CLIP",
            "camera.near",
            "near plane is indistinguishable from the camera at this scale",
        ));
    }
    let matrix = camera.matrix(aspect);
    let det = matrix.determinant();
    if !matrix.is_finite() || !det.is_finite() || det == 0.0 || !matrix.inverse().is_finite() {
        return Err(SceneError::new(
            "INVALID_CAMERA",
            "camera",
            "camera projection must have a finite inverse",
        ));
    }
    Ok(())
}

pub(crate) fn decode<T: serde::de::DeserializeOwned>(json: &[u8]) -> Result<T, SceneError> {
    if json.len() > MAX_INPUT_BYTES {
        return Err(SceneError::new("INPUT_LIMIT", "$", "scene exceeds 8 MiB"));
    }
    let mut deserializer = serde_json::Deserializer::from_slice(json);
    let raw = serde_path_to_error::deserialize(&mut deserializer)
        .map_err(|e| SceneError::json(&e.path().to_string(), e.into_inner()))?;
    deserializer.end().map_err(|e| SceneError::json("$", e))?;
    Ok(raw)
}

pub(crate) fn parse(json: &[u8]) -> Result<Document, SceneError> {
    let mut raw: Input = decode(json)?;
    let oriented = matches!(
        raw.schema.as_str(),
        crate::LAYOUT_SCHEMA | crate::SHOT_SCHEMA
    );
    let animated = matches!(raw.schema.as_str(), ANIMATION_SCHEMA | crate::SHOT_SCHEMA);
    if !animated && !oriented && raw.schema != SCHEMA {
        return Err(SceneError::new(
            "UNSUPPORTED_SCHEMA",
            "schema",
            format!(
                "expected {SCHEMA}, {ANIMATION_SCHEMA}, {} or {}",
                crate::LAYOUT_SCHEMA,
                crate::SHOT_SCHEMA
            ),
        ));
    }
    if animated != raw.timeline.is_some() {
        return Err(SceneError::new(
            "INVALID_TIMELINE",
            "timeline",
            "a timeline is required only for animation input",
        ));
    }
    if !oriented && !raw.instances.is_empty() {
        return Err(SceneError::new(
            "UNEXPECTED_FIELD",
            "instances",
            "instances require a 0.3 scene or animation",
        ));
    }
    check_id("id", &raw.id)?;
    if raw.objects.len() > MAX_OBJECTS {
        return Err(SceneError::new(
            "OBJECT_LIMIT",
            "objects",
            format!("at most {MAX_OBJECTS} objects"),
        ));
    }
    let output = raw.output;
    check_output(&output)?;
    check_camera(&raw.camera, output.width as f32 / output.height as f32)?;
    let mut ids = HashMap::with_capacity(raw.objects.len());
    for (i, obj) in raw.objects.iter().enumerate() {
        let path = format!("objects[{i}].id");
        check_id(&path, &obj.id)?;
        if let Some(first) = ids.insert(&obj.id, i) {
            return Err(SceneError::new(
                "DUPLICATE_ID",
                path,
                format!("duplicates objects[{first}].id"),
            ));
        }
    }
    let mut objects: Vec<_> = raw
        .objects
        .into_iter()
        .enumerate()
        .map(|(index, obj)| obj.checked(index, animated || oriented, oriented))
        .collect::<Result<_, _>>()?;
    if let Some(terrain) = &raw.terrain {
        if !animated {
            return Err(SceneError::new(
                "INVALID_TERRAIN",
                "terrain",
                "terrain requires an animation",
            ));
        }
        terrain.check()?;
        for (i, obj) in objects.iter_mut().enumerate() {
            if let Object::Mannequin { feet, height, .. } = obj {
                if !terrain.contains((*feet).into(), *height * 0.17) {
                    return Err(SceneError::new(
                        "OFF_TERRAIN",
                        format!("objects[{i}].feet"),
                        "leave space for both feet inside the terrain boundary",
                    ));
                }
                *feet = terrain.project((*feet).into()).to_array();
            }
        }
    }
    crate::Instance::expand_all(&mut raw.instances, &mut objects)?;
    let scene = Scene {
        instances: raw.instances,
        terrain: raw.terrain,
        motions: Default::default(),
        light_bounds: None,
        schema: raw.schema,
        id: raw.id,
        revision: raw.revision,
        seed: raw.seed,
        objects,
        camera: raw.camera,
        output,
    };
    match raw.timeline {
        Some(timeline) => Ok(Document::Animated(Box::new(Animation::compile(
            scene, timeline,
        )?))),
        None => Ok(Document::Still(Box::new(scene))),
    }
}
