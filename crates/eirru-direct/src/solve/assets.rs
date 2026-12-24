//! Modular clay furniture. Local measurements are fractions of the asset's
//! declared dimensions, measured upward from the supporting surface.
use super::layout::Pose;
use crate::{Entity, Kind, Template, World};
use eirru_core::{Object, Profile};
use glam::Vec3;

#[derive(Default)]
pub(super) struct Set(pub Vec<Object>);

impl Set {
    pub fn block(&mut self, name: impl Into<String>, center: [f32; 3], size: [f32; 3], gray: f32) {
        self.0.push(Object::Box {
            id: name.into(),
            center,
            size,
            tone: Some(gray),
            rotation_deg: None,
            tint: None,
            yaw_deg: None,
            profile: None,
        });
    }

    pub fn entity(&mut self, entity: &Entity, pose: Pose) {
        let id = entity.id.clone();
        match entity.kind {
            Kind::Actor => self.0.push(Object::Mannequin {
                id,
                feet: pose.origin.to_array(),
                height: pose.size.y,
                forward: pose.forward.to_array(),
            }),
            Kind::Car => self.0.push(Object::Car {
                id,
                ground: pose.origin.to_array(),
                size: pose.size.to_array(),
                forward: pose.forward.to_array(),
            }),
            kind => {
                let mut prop = Prop {
                    set: self,
                    id: &id,
                    pose,
                };
                prop.build(kind);
            }
        }
    }

    pub fn interior(&mut self, w: &World) {
        self.block("world.floor", [0., -0.06, 1.2], [26., 0.12, 20.], 0.49);
        let height = w.door_height_m + 2.4;
        if w.template == Template::Studio {
            self.block(
                "world.backdrop",
                [0., height * 0.5, -4.6],
                [26., height, 0.22],
                0.52,
            );
            self.block("world.plinth", [0., 0.13, -4.455], [26., 0.26, 0.09], 0.4);
            return;
        }
        let half = w.door_width_m * 0.5;
        let h = w.door_height_m;
        for (key, sign) in [("left", -1.), ("right", 1.)] {
            let extent = 10. - half;
            let x = sign * (half + extent * 0.5);
            self.block(
                format!("door.wall_{key}"),
                [x, height * 0.5, 0.],
                [extent, height, 0.20],
                0.5,
            );
            self.block(
                format!("door.jamb_{key}"),
                [sign * (half + 0.051), h * 0.5, 0.0],
                [0.102, h, 0.36],
                0.79,
            );
            self.block(
                format!("door.trim_{key}"),
                [sign * (half + 0.125), h * 0.5, 0.115],
                [0.046, h, 0.045],
                0.21,
            );
            self.block(
                format!("door.base_{key}"),
                [x, 0.066, 0.126],
                [extent - 0.23, 0.132, 0.052],
                0.69,
            );
            for i in 0..6 {
                let center = sign * (half + 0.196 + i as f32 * 1.18 + 0.58);
                self.block(
                    format!("door.panel_{key}_{i}"),
                    [center, 1.49, 0.104],
                    [1.168, 2.68, 0.008],
                    0.465,
                );
            }
        }
        self.block(
            "door.lintel",
            [0., (height + h) * 0.5, 0.],
            [w.door_width_m, height - h, 0.2],
            0.50,
        );
        self.block(
            "door.header",
            [0., h + 0.055, 0.],
            [w.door_width_m + 0.204, 0.11, 0.36],
            0.79,
        );
        self.block(
            "door.trim_top",
            [0., h + 0.134, 0.115],
            [w.door_width_m + 0.296, 0.048, 0.045],
            0.21,
        );
        self.block(
            "door.threshold",
            [0., 0.003, 0.],
            [w.door_width_m, 0.006, 0.32],
            0.34,
        );
        // A second depth plane makes the opening readable at oblique angles.
        self.block("world.far_wall", [0., 2.5, -3.28], [22., 5., 0.2], 0.27);
        self.block("world.far_sill", [0., 0.16, -3.11], [22., 0.32, 0.14], 0.43);
        for i in -4..=4 {
            self.block(
                format!("world.far_panel_{}", i + 4),
                [i as f32 * 1.38, 1.72, -3.28 + 0.14],
                [1.29, 2.56, 0.082],
                0.33,
            );
        }
    }
}

struct Prop<'a> {
    set: &'a mut Set,
    id: &'a str,
    pose: Pose,
}
impl Prop<'_> {
    fn part(&mut self, name: &str, pos: [f32; 3], size: [f32; 3], gray: f32) {
        self.shape(name, pos, size, gray, None, 0.);
    }
    fn shape(
        &mut self,
        name: &str,
        pos: [f32; 3],
        size: [f32; 3],
        gray: f32,
        profile: Option<Profile>,
        turn: f32,
    ) {
        let p = self.pose;
        let yaw = p.forward.x.atan2(p.forward.z).to_degrees() + turn;
        self.set.0.push(Object::Box {
            id: format!("{}.{}", self.id, name),
            center: (p.origin + p.rotation() * (p.size * Vec3::from(pos))).to_array(),
            size: (p.size * Vec3::from(size)).to_array(),
            tone: Some(gray),
            rotation_deg: None,
            tint: None,
            yaw_deg: (yaw != 0.).then_some(yaw),
            profile,
        });
    }
    fn legs(&mut self, height: f32, width: f32, depth: f32) {
        for (i, (x, z)) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)]
            .into_iter()
            .enumerate()
        {
            self.part(
                &format!("leg_{i}"),
                [
                    x * (0.46 - width * 0.5),
                    height * 0.5,
                    z * (0.46 - depth * 0.5),
                ],
                [width, height, depth],
                0.32,
            );
        }
    }
    fn build(&mut self, kind: Kind) {
        match kind {
            Kind::Chair => {
                self.legs(0.41, 0.095, 0.09);
                self.part("apron", [0., 0.391, 0.], [0.92, 0.064, 0.91], 0.37);
                self.part("seat", [0., 0.456, 0.025], [1., 0.068, 0.95], 0.74);
                for (i, x) in [-0.422, 0.422].into_iter().enumerate() {
                    self.part(
                        &format!("upright_{i}"),
                        [x, 0.709, -0.45],
                        [0.083, 0.545, 0.093],
                        0.34,
                    );
                }
                self.part("crest", [0., 0.949, -0.439], [0.954, 0.102, 0.104], 0.52);
                for i in 0..4 {
                    self.part(
                        &format!("slat_{i}"),
                        [i as f32 * 0.185 - 0.2775, 0.718, -0.445],
                        [0.097, 0.40, 0.048],
                        0.53,
                    );
                }
                self.part("rail", [0., 0.555, -0.44], [0.84, 0.055, 0.08], 0.42);
            }
            Kind::Table => {
                self.legs(0.926, 0.042, 0.077);
                self.part("apron", [0., 0.861, 0.], [0.9, 0.105, 0.86], 0.36);
                self.part("edge", [0., 0.931, 0.], [0.986, 0.028, 0.972], 0.32);
                self.part("top", [0., 0.972, 0.], [1., 0.056, 1.], 0.68);
            }
            Kind::Stool => {
                self.legs(0.86, 0.103, 0.103);
                self.part("seat", [0., 0.93, 0.], [1., 0.14, 1.], 0.72);
                for (i, x) in [-0.41, 0.41].into_iter().enumerate() {
                    self.part(
                        &format!("rail_{i}"),
                        [x, 0.34, 0.],
                        [0.08, 0.11, 0.81],
                        0.38,
                    );
                }
            }
            Kind::Bench => {
                self.legs(0.46, 0.054, 0.115);
                for i in 0..4 {
                    self.part(
                        &format!("slab_{i}"),
                        [0., 0.496, i as f32 * 0.235 - 0.332],
                        [1., 0.068, 0.222],
                        0.58,
                    );
                }
                for i in 0..3 {
                    self.part(
                        &format!("back_{i}"),
                        [0., 0.655 + i as f32 * 0.146, -0.435],
                        [1., 0.106, 0.085],
                        0.56,
                    );
                }
                for (i, x) in [-0.406, 0.406].into_iter().enumerate() {
                    self.part(
                        &format!("upright_{i}"),
                        [x, 0.713, -0.47],
                        [0.042, 0.52, 0.06],
                        0.21,
                    );
                }
            }
            Kind::Box => {
                self.part("body", [0., 0.46, 0.], [0.98, 0.92, 0.98], 0.46);
                self.part("lid", [0., 0.96, 0.], [1., 0.08, 1.], 0.64);
                self.part("pull", [0., 0.72, 0.495], [0.32, 0.085, 0.01], 0.16);
            }
            Kind::Lamp => {
                self.shape(
                    "base",
                    [0., 0.025, 0.],
                    [0.64, 0.05, 0.64],
                    0.31,
                    Some(Profile::Cylinder),
                    0.,
                );
                self.shape(
                    "stem",
                    [0., 0.42, 0.],
                    [0.072, 0.78, 0.072],
                    0.20,
                    Some(Profile::Cylinder),
                    0.,
                );
                self.shape(
                    "shade",
                    [0., 0.86, 0.],
                    [1., 0.28, 1.],
                    0.88,
                    Some(Profile::NarrowTop),
                    0.,
                );
                self.shape(
                    "lip",
                    [0., 0.725, 0.],
                    [1., 0.016, 1.],
                    0.43,
                    Some(Profile::Cylinder),
                    0.,
                );
                self.shape(
                    "collar",
                    [0., 0.695, 0.],
                    [0.16, 0.08, 0.16],
                    0.27,
                    Some(Profile::Cylinder),
                    0.,
                );
            }
            Kind::Plant => {
                self.shape(
                    "pot",
                    [0., 0.155, 0.],
                    [0.58, 0.31, 0.58],
                    0.63,
                    Some(Profile::NarrowBase),
                    0.,
                );
                self.shape(
                    "rim",
                    [0., 0.312, 0.],
                    [0.62, 0.054, 0.62],
                    0.79,
                    Some(Profile::Cylinder),
                    0.,
                );
                self.shape(
                    "soil",
                    [0., 0.336, 0.],
                    [0.535, 0.012, 0.535],
                    0.14,
                    Some(Profile::Cylinder),
                    0.,
                );
                self.shape(
                    "stem",
                    [0., 0.483, 0.],
                    [0.045, 0.298, 0.045],
                    0.21,
                    Some(Profile::Cylinder),
                    0.,
                );
                // Three whorls of tapered leaves with offset tips. Each blade
                // starts at the stem and is instanced around the vertical axis.
                for i in 0..15 {
                    let turn = i as f32 * 137.508;
                    let (s, c) = turn.to_radians().sin_cos();
                    let (root, reach, rise, span) = match i {
                        0..=5 => (0.342, 0.462, 0.27, 0.23),
                        6..=10 => (0.405, 0.361, 0.416, 0.224),
                        _ => (0.463, 0.217, 0.516, 0.18),
                    };
                    let h = rise + 0.02 * (i as f32).cos();
                    self.shape(
                        &format!("leaf_{i}"),
                        [s * reach * 0.5, root + h * 0.5, c * reach * 0.5],
                        [span, h, reach],
                        0.14 + (i % 4) as f32 * 0.051,
                        Some(Profile::Leaf),
                        turn,
                    );
                }
            }
            Kind::Sofa => {
                self.legs(0.127, 0.043, 0.079);
                self.part("base", [0., 0.214, 0.], [0.98, 0.204, 0.961], 0.37);
                self.part("shell", [0., 0.612, -0.401], [1., 0.654, 0.198], 0.43);
                for (i, s) in [-1., 1.].into_iter().enumerate() {
                    self.part(
                        &format!("arm_{i}"),
                        [s * 0.449, 0.475, 0.045],
                        [0.102, 0.431, 0.91],
                        0.51,
                    );
                    self.part(
                        &format!("cushion_{i}"),
                        [s * 0.2, 0.398, 0.109],
                        [0.389, 0.164, 0.764],
                        0.68,
                    );
                    self.part(
                        &format!("back_{i}"),
                        [s * 0.2, 0.738, -0.27],
                        [0.39, 0.524, 0.23],
                        0.62,
                    );
                }
            }
            Kind::Cabinet => {
                self.part("plinth", [0., 0.031, 0.], [0.88, 0.062, 0.85], 0.26);
                self.part("case", [0., 0.52, -0.049], [0.977, 0.919, 0.9], 0.41);
                self.part("top", [0., 0.981, 0.], [1., 0.038, 1.], 0.61);
                for (i, s) in [-1., 1.].into_iter().enumerate() {
                    self.part(
                        &format!("door_{i}"),
                        [s * 0.246, 0.51, 0.428],
                        [0.481, 0.873, 0.06],
                        0.57,
                    );
                    self.part(
                        &format!("pull_{i}"),
                        [s * 0.052, 0.52, 0.479],
                        [0.024, 0.146, 0.042],
                        0.21,
                    );
                }
            }
            Kind::Bed => {
                self.legs(0.20, 0.045, 0.043);
                self.part("base", [0., 0.244, 0.], [1., 0.21, 1.], 0.34);
                self.part("mattress", [0., 0.44, 0.022], [0.993, 0.194, 0.955], 0.76);
                self.part("headboard", [0., 0.57, -0.478], [1., 0.86, 0.044], 0.41);
                self.part("duvet", [0., 0.546, 0.162], [0.993, 0.048, 0.672], 0.63);
                for (i, s) in [-1., 1.].into_iter().enumerate() {
                    self.part(
                        &format!("pillow_{i}"),
                        [s * 0.232, 0.594, -0.311],
                        [0.386, 0.116, 0.211],
                        0.88,
                    );
                }
            }
            Kind::Actor | Kind::Car => unreachable!(),
        }
    }
}
