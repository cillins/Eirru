//! Scene and timeline data. Parsing, validation and projection do not need a GPU.
mod animation;
mod asset;
pub use asset::{
    ASSET_SCHEMA, Anchor, Asset, Bounds, Detail, Instance, SectionSurface, TriangleMesh, valid_key,
};
mod appearance;
mod camera;
mod profile;
pub use profile::{DirectorPart, director_figure};
mod terrain;
mod validation;

pub use animation::{
    ACTION_HEAD_RADIUS, ANIMATION_SCHEMA, Action, Animation, ArmIk, Beat, Body, Bone, CameraMode,
    Contact, Duel, FIST_RADIUS, FRAME_ALIGNMENT_TOLERANCE_S, Foot, FootIk, Framing, Grounding,
    Hand, JointSample, Motion, Pose, ResolvedClip, Response, Review, RiderSample, Rig,
    RigDescription, RigMotion, RigPart, RigSample, SOLE_RINGS, Sample, Shot, ShotCue, ShotEvent,
    Side, TIRE_RADIUS_RATIO, Target, TransformSample, VehicleKind, WALK_MODEL, Warning,
    WheelSample, align_frame_time, arm_centers, leg_centers,
};
pub use animation::{FramingReview, FramingWarning};
pub use appearance::Appearance;
pub use camera::{Camera, MannequinProjection};
pub use terrain::Terrain;
pub use validation::{MAX_INPUT_BYTES, MAX_OBJECTS, MAX_PIXELS, MAX_SIDE, SceneError};

use glam::{Mat3, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Static input and animation input have distinct, strict schema identifiers.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Document {
    Still(Box<Scene>),
    Animated(Box<Animation>),
}

impl Document {
    pub fn parse(json: &[u8]) -> Result<Self, SceneError> {
        validation::parse(json)
    }
}

pub const SCHEMA: &str = "director.scene/0.1";
pub const LAYOUT_SCHEMA: &str = "director.scene/0.3";
pub const SHOT_SCHEMA: &str = "director.animation/0.3";

/// A box rotated about its own vertical axis, expressed as world half-extents.
pub fn box_half_extents(size: [f32; 3], yaw_deg: Option<f32>) -> Vec3 {
    let half = Vec3::from(size) * 0.5;
    let Some(yaw) = yaw_deg else { return half };
    let (s, c) = yaw.to_radians().sin_cos();
    Vec3::new(
        c.abs() * half.x + s.abs() * half.z,
        half.y,
        s.abs() * half.x + c.abs() * half.z,
    )
}

/// Right handed degrees, [pitch about X, yaw about Y, roll about Z].
/// Apply local roll, then pitch, then yaw about the vertical axis.
pub fn rotation_xyz([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_rotation_y(y.to_radians())
        * Quat::from_rotation_x(x.to_radians())
        * Quat::from_rotation_z(z.to_radians())
}

pub fn oriented_half_extents(
    size: [f32; 3],
    yaw_deg: Option<f32>,
    rotation_deg: Option<[f32; 3]>,
) -> Vec3 {
    let Some(angles) = rotation_deg else {
        return box_half_extents(size, yaw_deg);
    };
    let rotation =
        Quat::from_rotation_y(yaw_deg.unwrap_or_default().to_radians()) * rotation_xyz(angles);
    Mat3::from_quat(rotation).abs() * (Vec3::from(size) * 0.5)
}

/// V0.3 alternatives inscribed in the same oriented collision box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Cylinder,
    Sphere,
    NarrowTop,
    NarrowBase,
    Leaf,
}

/// Only constructed after validation. Consumers cannot mutate the checked data.
#[derive(Debug, Clone)]
pub struct Scene {
    schema: String,
    id: String,
    revision: u64,
    seed: u64,
    objects: Vec<Object>,
    camera: Camera,
    output: Output,
    terrain: Option<Terrain>,
    instances: Vec<Instance>,
    /// Populated only by sampling an animation.
    motions: BTreeMap<usize, Motion>,
    light_bounds: Option<(Vec3, Vec3)>,
}

// Expanded parts are a runtime cache. Persist the original definitions and
// positions only, so re-parsing a retimed or exported shot never doubles them.
impl Serialize for Scene {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut out = s.serialize_struct(
            "Scene",
            7 + usize::from(self.terrain.is_some()) + usize::from(!self.instances.is_empty()),
        )?;
        out.serialize_field("schema", &self.schema)?;
        out.serialize_field("id", &self.id)?;
        out.serialize_field("revision", &self.revision)?;
        out.serialize_field("seed", &self.seed)?;
        out.serialize_field("objects", self.loose_objects())?;
        out.serialize_field("camera", &self.camera)?;
        out.serialize_field("output", &self.output)?;
        if let Some(t) = &self.terrain {
            out.serialize_field("terrain", t)?;
        }
        if !self.instances.is_empty() {
            out.serialize_field("instances", &self.instances)?;
        }
        out.end()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Object {
    Box {
        id: String,
        center: [f32; 3],
        size: [f32; 3],
        #[serde(skip_serializing_if = "Option::is_none")]
        tone: Option<f32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        yaw_deg: Option<f32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        rotation_deg: Option<[f32; 3]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        tint: Option<[f32; 3]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        profile: Option<Profile>,
    },
    Car {
        id: String,
        ground: [f32; 3],
        size: [f32; 3],
        forward: [f32; 3],
    },
    Mannequin {
        id: String,
        feet: [f32; 3],
        height: f32,
        forward: [f32; 3],
    },
}

impl Object {
    pub fn id(&self) -> &str {
        match self {
            Self::Box { id, .. } | Self::Car { id, .. } | Self::Mannequin { id, .. } => id,
        }
    }
    pub fn origin(&self) -> Vec3 {
        Vec3::from(match self {
            Self::Box { center, .. } => *center,
            Self::Mannequin { feet, .. } => *feet,
            Self::Car { ground, .. } => *ground,
        })
    }
    /// Orientation of the geometry before any timeline transform.
    pub fn orientation(&self) -> Quat {
        match self {
            Self::Box {
                yaw_deg,
                rotation_deg,
                ..
            } => {
                let yaw = Quat::from_rotation_y(yaw_deg.unwrap_or_default().to_radians());
                rotation_deg.map_or(yaw, |angles| yaw * rotation_xyz(angles))
            }
            Self::Car { forward, .. } | Self::Mannequin { forward, .. } => {
                Quat::from_rotation_y(forward[0].atan2(forward[2]))
            }
        }
    }

    /// Static support can be yawed but must have a flat horizontal top.
    pub fn horizontal_box(&self) -> bool {
        matches!(self, Self::Box {profile: None, rotation_deg, ..}
            if rotation_deg.is_none_or(|[x, _, z]| x == 0. && z == 0.))
    }

    pub fn forward(&self) -> Option<Vec3> {
        match self {
            Self::Box { .. } => None,
            Self::Mannequin { forward, .. } | Self::Car { forward, .. } => {
                let yaw = forward[0].atan2(forward[2]);
                Some(Vec3::new(yaw.sin(), 0.0, yaw.cos()))
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub width: u32,
    pub height: u32,
    pub pass: String,
}

impl Scene {
    pub fn parse(json: &[u8]) -> Result<Self, SceneError> {
        match Document::parse(json)? {
            Document::Still(scene) => Ok(*scene),
            Document::Animated(_) => Err(SceneError::new(
                "ANIMATION_INPUT",
                "schema",
                "use Document::parse and sample the timeline before rendering",
            )),
        }
    }

    /// Raw rendering of the original scene and animation protocols remains
    /// reproducible. New director documents use the primary blocking model.
    pub fn render_appearance(&self) -> Appearance {
        match self.schema() {
            SCHEMA | ANIMATION_SCHEMA => Appearance::Clay,
            _ => Appearance::PRIMARY,
        }
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }

    pub fn motion(&self, index: usize) -> Option<&Motion> {
        self.motions.get(&self.controller(index))
    }

    /// World orientation shared by the GPU, collision checks and inspection.
    pub fn orientation(&self, index: usize) -> Quat {
        let rest = self.objects[index].orientation();
        self.transform(index).map_or(rest, |t| t.rotation() * rest)
    }

    pub fn transform(&self, index: usize) -> Option<&TransformSample> {
        self.motion(index)
            .and_then(|motion| motion.transform.as_ref())
    }

    pub fn visible(&self, index: usize) -> bool {
        self.transform(index).is_none_or(|t| t.visible)
    }

    /// Physical slot and motion, once per logical subject.
    pub fn motion_records(&self) -> impl Iterator<Item = (&Object, &Motion)> {
        self.motions.iter().map(|(&i, m)| (&self.objects[i], m))
    }
    pub fn motions(&self) -> impl Iterator<Item = &Motion> {
        self.motions.values()
    }

    pub fn light_bounds(&self) -> Option<(Vec3, Vec3)> {
        self.light_bounds
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    pub fn terrain(&self) -> Option<&Terrain> {
        self.terrain.as_ref()
    }

    /// Reframe a sampled pose without serializing away its motion or light bounds.
    pub fn reframe(&self, camera: Camera, width: u32, height: u32) -> Result<Self, SceneError> {
        let output = Output {
            width,
            height,
            pass: self.output.pass.clone(),
        };
        validation::check_output(&output)?;
        validation::check_camera(&camera, width as f32 / height as f32)?;
        Ok(Self {
            camera,
            output,
            ..self.clone()
        })
    }

    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    pub fn output(&self) -> &Output {
        &self.output
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;
    #[test]
    fn reframing_preserves_animated_joints_and_validates_the_new_view() {
        let Document::Animated(a) =
            Document::parse(include_bytes!("../../../examples/motion-study.json")).unwrap()
        else {
            panic!()
        };
        let original = a.sample_frame(27).unwrap().scene;
        let camera = Camera {
            eye: [0., 10., 0.],
            target: [0.; 3],
            up: [0., 0., -1.],
            near: 0.05,
            far: 300.,
            fov_y_deg: 45.,
        };
        let view = original.reframe(camera.clone(), 960, 640).unwrap();
        assert_ne!(view.camera().eye, original.camera().eye);
        assert_eq!(view.output().width, 960);
        assert!(view.motion(0).unwrap().pose.is_some());
        assert_eq!(
            serde_json::to_value(view.motion(0)).unwrap(),
            serde_json::to_value(original.motion(0)).unwrap()
        );
        assert_eq!(
            original.reframe(camera.clone(), 0, 640).unwrap_err().code,
            "INVALID_RESOLUTION"
        );
        assert_eq!(
            original
                .reframe(
                    Camera {
                        up: [0., 1., 0.],
                        ..camera
                    },
                    960,
                    640
                )
                .unwrap_err()
                .code,
            "INVALID_UP"
        );
    }
}
