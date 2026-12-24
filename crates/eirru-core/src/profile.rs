//! The same unit geometry feeds the render mesh and CPU framing checks.
use crate::Profile;

impl Profile {
    pub const SIDES: u32 = 32;

    /// Bottom to top, [y, radius x, radius z, offset z].
    pub fn sections(self) -> Vec<[f32; 4]> {
        match self {
            Profile::Sphere => (0..=16)
                .map(|i| {
                    let (s, c) = (std::f32::consts::PI * i as f32 / 16.).sin_cos();
                    let r = if i == 0 || i == 16 { 0. } else { s * 0.5 };
                    [-0.5 * c, r, r, 0.]
                })
                .collect(),
            Profile::Leaf => vec![
                [-0.50, 0., 0., -0.49],
                [-0.40, 0.085, 0.036, -0.46],
                [-0.21, 0.34, 0.064, -0.38],
                [0.02, 0.50, 0.078, -0.24],
                [0.23, 0.435, 0.061, -0.026],
                [0.39, 0.25, 0.048, 0.196],
                [0.5, 0., 0., 0.49],
            ],
            _ => {
                let a = if self == Profile::NarrowBase {
                    0.37
                } else {
                    0.50
                };
                let b = if self == Profile::NarrowTop {
                    0.32
                } else {
                    0.50
                };
                vec![
                    [-0.5, 0., 0., 0.],
                    [-0.5, a - 0.015, a - 0.015, 0.],
                    [-0.485, a, a, 0.],
                    [0.485, b, b, 0.],
                    [0.5, b - 0.015, b - 0.015, 0.],
                    [0.5, 0., 0., 0.],
                ]
            }
        }
    }
}

/// The director's rigid blocking figure, in units of actor height.
pub mod director_figure {
    use glam::{Vec3, vec3};
    // The cap overlaps the ball slightly so no sliver of sky can appear between
    // them. Only the two rims are eased. The entire middle of the column is straight.
    pub const HEAD_RADIUS: f32 = 0.11;
    // A concentric sphere and cylinder are invariant under yaw. A small fixed
    // forward offset makes a look left/right readable without adding facial marks.
    pub const HEAD_CENTER: Vec3 = vec3(0., 1. - HEAD_RADIUS, 0.03);
    pub const BODY_RADIUS: f32 = 0.133;
    pub const BODY_TOP: f32 = 0.793;

    pub const SIDES: u32 = 64;

    pub fn column() -> [[f32; 4]; 9] {
        let (r, h) = (BODY_RADIUS, BODY_TOP);
        let rings = [
            (0., 0.),
            (0., r - 0.009),
            (0.003, r - 0.003),
            (0.009, r),
            (h - 0.015, r),
            (h - 0.006, r - 0.003),
            (h - 0.001, r - 0.009),
            (h, r - 0.015),
            (h, 0.),
        ];

        rings.map(|(y, r)| [y, r, r, 0.])
    }

    pub fn head() -> [[f32; 4]; 33] {
        std::array::from_fn(|i| {
            let (y, r) = ((i as f32 / 16. - 1.) * std::f32::consts::FRAC_PI_2).sin_cos();
            let r = if i == 0 || i == 32 {
                0.
            } else {
                HEAD_RADIUS * r
            };
            [HEAD_RADIUS * y, r, r, 0.]
        })
    }
}

/// The displayed geometry of a bone in director mode. Its proxy is local
/// to the solved pivot and replaces an entire instance, not each part.
pub enum DirectorPart {
    Original,
    Hidden,
    Proxy {
        shape: Profile,
        offset: glam::Vec3,
        size: glam::Vec3,
    },
}

impl crate::RigPart {
    pub fn director_part(self) -> DirectorPart {
        use crate::Bone::*;
        use glam::{Vec3, vec3};
        match self.bone {
            Head => DirectorPart::Proxy {
                shape: Profile::Sphere,
                offset: vec3(0., 0., -0.043),
                size: Vec3::splat(0.344),
            },
            Torso => DirectorPart::Proxy {
                shape: Profile::Cylinder,
                offset: vec3(0., 0.189, 0.),
                size: vec3(0.37, 0.578, 0.37),
            },
            Pelvis => DirectorPart::Hidden,
            UpperArmL | UpperArmR | ForearmL | ForearmR | PalmL | PalmR if !self.keep_arms => {
                DirectorPart::Hidden
            }
            ThighL | ThighR | ShinL | ShinR | BootL | BootR if !self.keep_legs => {
                DirectorPart::Hidden
            }
            _ => DirectorPart::Original,
        }
    }
}
