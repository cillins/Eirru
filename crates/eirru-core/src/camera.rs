use crate::{Object, Rig, Scene};
use glam::{
    Mat4, Quat, Vec3,
    camera::rh::{proj::directx, view},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_y_deg: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub(crate) fn matrix(&self, aspect: f32) -> Mat4 {
        // wgpu uses a [0, 1] clip depth range and Y up.
        let projection =
            directx::perspective(self.fov_y_deg.to_radians(), aspect, self.near, self.far);
        let view = view::look_at_mat4(
            self.eye.into(),
            self.target.into(),
            Vec3::from(self.up).normalize(),
        );
        projection * view
    }
}

/// These are geometric landmarks, not measurements of visible or unoccluded pixels.
#[derive(Debug, PartialEq, Serialize)]
pub struct MannequinProjection<'a> {
    pub id: &'a str,
    pub head_px: Option<[f32; 2]>,
    pub feet_px: Option<[f32; 2]>,
    pub height_px: Option<f32>,
    pub in_frame: bool,
}

impl Scene {
    /// The very same matrix is sent to the GPU as a column-major uniform.
    pub fn view_projection(&self) -> Mat4 {
        self.camera
            .matrix(self.output.width as f32 / self.output.height as f32)
    }

    /// Pixel positions are unclamped so clients can track off-screen entries.
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        self.project_with(self.view_projection(), point.into()).0
    }

    fn project_with(&self, matrix: Mat4, point: Vec3) -> (Option<[f32; 2]>, bool) {
        let clip = matrix * point.extend(1.0);
        if clip.w <= 0.0 || !clip.is_finite() {
            return (None, false);
        }
        let ndc = clip.truncate() / clip.w;
        let x = (ndc.x + 1.0) * 0.5 * self.output.width as f32;
        let y = (1.0 - ndc.y) * 0.5 * self.output.height as f32;
        let visible = ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0 && (0.0..=1.0).contains(&ndc.z);
        ((x.is_finite() && y.is_finite()).then_some([x, y]), visible)
    }

    pub fn projections(&self) -> Vec<MannequinProjection<'_>> {
        self.landmarks(false)
    }

    /// Historical root and head controls, kept stable in trajectory.jsonl.
    pub fn control_projections(&self) -> Vec<MannequinProjection<'_>> {
        self.landmarks(true)
    }

    fn landmarks(&self, controls: bool) -> Vec<MannequinProjection<'_>> {
        let matrix = self.view_projection();
        self.objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| {
                let Object::Mannequin {
                    id,
                    feet,
                    height,
                    forward,
                } = object
                else {
                    return None;
                };
                let feet = Vec3::from(*feet);
                let mut head = feet + Vec3::Y * *height;
                if let Some(motion) = self.motion(index) {
                    let yaw = Quat::from_rotation_y(forward[0].atan2(forward[2]));
                    if controls {
                        if let Some(pose) = &motion.pose {
                            head += yaw * Vec3::from(pose.pelvis_offset_m);
                        }
                    } else if let Some(pose) = motion.render_pose() {
                        let rig = Rig::new(pose, *height);
                        head = feet + yaw * (rig.crown() / rig.scale);
                    }
                }
                let (head_px, head_in) = self.project_with(matrix, head);
                let (feet_px, feet_in) = self.project_with(matrix, feet);
                let height_px = head_px
                    .zip(feet_px)
                    .map(|(head, feet)| (feet[1] - head[1]).abs())
                    .filter(|value| value.is_finite());
                Some(MannequinProjection {
                    id,
                    head_px,
                    feet_px,
                    height_px,
                    in_frame: head_in && feet_in,
                })
            })
            .collect()
    }
}
