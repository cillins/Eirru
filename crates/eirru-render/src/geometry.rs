use crate::{director, mesh::Mesh};
use bytemuck::{Pod, Zeroable};
use eirru_core::{Appearance, Object, Scene};
use glam::{
    Mat4, Quat, Vec3,
    camera::rh::{proj::directx, view},
    vec3,
};
use std::collections::BTreeMap;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

// Transform axes are orthogonal. Passing the scale separately lets the shader
// transform normals by the inverse transpose even on very thin boxes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Instance {
    origin_sin: [f32; 4],
    scale_cos: [f32; 4],
    tint: [f32; 3],
    rotation_xyzw: [f32; 4],
}

impl Instance {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x3, 6 => Float32x4],
    };

    fn new(origin: Vec3, scale: Vec3, yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        Self {
            origin_sin: origin.extend(s).to_array(),
            scale_cos: scale.extend(c).to_array(),
            tint: [1.; 3],
            rotation_xyzw: Quat::IDENTITY.to_array(),
        }
    }
}

pub(crate) struct Batch {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    index_count: u32,
    instance_count: u32,
}

impl Batch {
    fn upload(device: &wgpu::Device, mesh: &Mesh, instances: &[Instance]) -> Self {
        let buffer = |label, usage, contents| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                usage,
                contents,
            })
        };
        Self {
            vertices: buffer(
                "mesh vertices",
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&mesh.vertices),
            ),
            indices: buffer(
                "triangle indices",
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice(&mesh.indices),
            ),
            instances: buffer(
                "instance transforms",
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(instances),
            ),
            index_count: mesh.indices.len() as u32,
            instance_count: instances.len() as u32,
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..self.instance_count);
    }
}

pub(crate) struct Geometry {
    ground: Mesh,
    boxes: BTreeMap<(Option<eirru_core::Profile>, u32), Vec<Instance>>,
    posed: Vec<(Mesh, Instance)>,
    actors: Vec<Instance>,
    figures: BTreeMap<u32, Vec<Instance>>,
    vehicles: BTreeMap<u32, Vec<Instance>>,
    level: Appearance,
    min: Vec3,
    max: Vec3,
}

impl Geometry {
    #[cfg(test)]
    fn from_scene(scene: &Scene) -> Self {
        Self::for_appearance(scene, Appearance::Clay)
    }

    pub fn for_appearance(scene: &Scene, level: Appearance) -> Self {
        let cast = matches!(level, Appearance::Director | Appearance::Action)
            .then(|| director::cast(scene));
        let mut actor_index = 0;
        let mut vehicle_index = 0;
        let mut g = Self {
            ground: Mesh::default(),
            boxes: BTreeMap::new(),
            posed: vec![],
            actors: vec![],
            figures: BTreeMap::new(),
            vehicles: BTreeMap::new(),
            level,
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
        };
        for (index, object) in scene.objects().iter().enumerate() {
            let motion = scene.motion(index);
            let transform = motion.and_then(|m| m.transform.as_ref());
            if transform.is_some_and(|p| !p.visible) {
                continue;
            }
            if level == Appearance::Director
                && let Some(pose) = transform
                && let Some(part) = pose.rig_part
                && g.director_rider(scene, index, pose, part)
            {
                continue;
            }
            if !scene.show_part(index, level) {
                continue;
            }
            let (center, half) = match object {
                Object::Box {
                    center,
                    size,
                    tone,
                    tint,
                    rotation_deg,
                    profile,
                    yaw_deg,
                    ..
                } => {
                    let full = rotation_deg.is_some() || transform.is_some();
                    let rotation = if full {
                        scene.orientation(index)
                    } else {
                        Quat::IDENTITY
                    };
                    let half = if full {
                        glam::Mat3::from_quat(rotation).abs() * (Vec3::from(*size) * 0.5)
                    } else {
                        eirru_core::box_half_extents(*size, *yaw_deg)
                    };
                    let (center, size) = (Vec3::from(*center), Vec3::from(*size));
                    let tone = match level {
                        Appearance::Clay => tone.unwrap_or(0.62),
                        Appearance::Director | Appearance::Action => {
                            // Keep large contrast breaks (tyres, cockpit, handheld
                            // props) without reproducing authored surface shading.
                            if transform.is_some() && tone.is_some_and(|t| t < 0.14) {
                                0.085
                            } else {
                                director::set_tone(size, center.y, motion.is_some())
                            }
                        }
                        _ => reference_tone(level, size, center.y, motion.is_some()),
                    };
                    let mut instance = Instance::new(
                        center,
                        size,
                        if full {
                            0.
                        } else {
                            yaw_deg.unwrap_or_default().to_radians()
                        },
                    );
                    instance.rotation_xyzw = rotation.to_array();
                    if matches!(
                        level,
                        Appearance::Clay | Appearance::Action | Appearance::Director
                    ) {
                        instance.tint = tint.unwrap_or([1.; 3]);
                    }
                    if let Some(surface) = scene.surface(index) {
                        g.posed.push((Mesh::sections(surface, tone), instance));
                    } else if let Some(mesh) = scene.mesh(index) {
                        g.posed.push((Mesh::solid(mesh, size, tone), instance));
                    } else {
                        g.boxes
                            .entry((*profile, tone.to_bits()))
                            .or_default()
                            .push(instance);
                    }
                    (center, half)
                }
                Object::Car {
                    ground,
                    size,
                    forward,
                    ..
                } => {
                    let size = Vec3::from(*size);
                    let ground = Vec3::from(*ground);
                    let yaw = forward[0].atan2(forward[2]);
                    let roll = motion.and_then(|m| m.wheel_angle_rad).unwrap_or_default();
                    let mut instance = Instance::new(ground, size / crate::car::SIZE, yaw);
                    if let Some(pose) = transform {
                        instance.rotation_xyzw = pose.rotation_xyzw;
                    }
                    if level == Appearance::Clay {
                        g.posed.push((Mesh::car(roll), instance));
                    } else if cast.is_some() {
                        instance.tint = director::VEHICLE;
                        g.vehicles
                            .entry(1_f32.to_bits())
                            .or_default()
                            .push(instance);
                    } else {
                        let tone = [0.185_f32, 0.238, 0.145][vehicle_index % 3];
                        g.vehicles.entry(tone.to_bits()).or_default().push(instance);
                        vehicle_index += 1;
                    }
                    if transform.is_some() {
                        let q = scene.orientation(index);
                        (
                            ground + q * Vec3::Y * (size.y * 0.5),
                            glam::Mat3::from_quat(q).abs() * (size * 0.5),
                        )
                    } else {
                        let radius = size.x.hypot(size.z) * 0.5;
                        (
                            ground + Vec3::Y * size.y * 0.5,
                            vec3(radius, size.y * 0.5, radius),
                        )
                    }
                }
                Object::Mannequin {
                    id,
                    feet,
                    height,
                    forward,
                } => {
                    let feet = Vec3::from(*feet);
                    let yaw = forward[0].atan2(forward[2]);
                    let mut instance = Instance::new(feet, Vec3::splat(*height), yaw);
                    let pose = motion.and_then(|m| m.render_pose());
                    if let Some(colors) = &cast {
                        instance.tint = colors[id.as_str()];
                        if level == Appearance::Action
                            && let Some(p) = pose
                        {
                            g.posed
                                .push((Mesh::action_figure(Some(p), *height), instance));
                        } else {
                            g.actors.push(instance);
                        }
                    } else if level != Appearance::Clay {
                        g.contacts(scene, feet, yaw, *height, pose);
                        let tone = [0.037_f32, 0.091, 0.018, 0.065][actor_index % 4];
                        actor_index += 1;
                        if pose.is_some() {
                            g.posed.push((
                                Mesh::reference_figure(pose, *height, level, tone),
                                instance,
                            ));
                        } else {
                            g.figures.entry(tone.to_bits()).or_default().push(instance);
                        }
                    } else if let Some(pose) = pose {
                        g.posed.push((Mesh::posed(pose, *height), instance));
                    } else {
                        g.actors.push(instance);
                    }
                    // Conservative bounds for any horizontal rotation of the pose.
                    (
                        feet + Vec3::Y * (height * 0.5),
                        vec3(0.22, 0.5, 0.22) * *height,
                    )
                }
            };
            g.min = g.min.min(center - half);
            g.max = g.max.max(center + half);
        }
        if let Some(terrain) = scene.terrain() {
            g.ground.walking_surface(terrain, level);
        }
        if let Some((min, max)) = scene.light_bounds() {
            g.min = min;
            g.max = max;
        } else if !g.min.is_finite() {
            g.min = -Vec3::ONE;
            g.max = Vec3::ONE;
        }
        g
    }

    /// Draw a seated blocking figure in bone space. The torso follows the
    /// solved spine, and the offset sphere still indicates the look direction.
    /// Keep gestures and props connected throughout the edit.
    fn director_rider(
        &mut self,
        scene: &Scene,
        index: usize,
        pose: &eirru_core::TransformSample,
        part: eirru_core::RigPart,
    ) -> bool {
        use eirru_core::{Bone::*, Profile, VehicleKind};
        let (shape, offset, size) = match part.bone {
            Head => (Profile::Sphere, vec3(0., 0., -0.043), Vec3::splat(0.344)),
            Torso => (
                Profile::Cylinder,
                vec3(0., 0.189, 0.),
                vec3(0.37, 0.578, 0.37),
            ),
            Pelvis => return true,
            UpperArmL | UpperArmR | ForearmL | ForearmR | PalmL | PalmR => return !part.keep_arms,
            ThighL | ThighR | ShinL | ShinR | BootL | BootR => return !part.keep_legs,
            _ => return false,
        };
        if !scene.show_proxy(index, self.level) {
            return true;
        }
        let center = Vec3::from(pose.pivot) + pose.rotation() * (offset * pose.scale);
        let scale = size * pose.scale;
        let mut proxy = Instance::new(center, scale, 0.);
        proxy.rotation_xyzw = pose.rotation_xyzw;
        proxy.tint = match part.kind {
            VehicleKind::Motorcycle => [0.96, 0.145, 0.037],
            VehicleKind::Car => [0.06, 0.41, 0.63],
        };
        self.boxes
            .entry((
                Some(shape),
                if part.bone == Head {
                    0.95_f32
                } else {
                    0.60_f32
                }
                .to_bits(),
            ))
            .or_default()
            .push(proxy);
        let half = glam::Mat3::from_quat(pose.rotation()).abs() * (scale * 0.5);
        self.min = self.min.min(center - half);
        self.max = self.max.max(center + half);
        true
    }

    /// Short, neutral contact patches, only on a real supporting plane. The
    /// footprint contracts continuously as a foot lifts and follows its yaw.
    fn contacts(
        &mut self,
        scene: &Scene,
        feet: Vec3,
        yaw: f32,
        height: f32,
        pose: Option<&eirru_core::Pose>,
    ) {
        let scale = height / 1.8;
        for (index, side) in [-1., 1.].into_iter().enumerate() {
            let foot = pose.map(|p| p.feet[index]).unwrap_or_default();
            let [heel, toe] = foot.sole_ends(side);
            let clearance = foot
                .ik
                .map_or(foot.lift_m / scale + 0.092 + heel.y.min(toe.y), |ik| {
                    ik.clearance_m / scale
                });
            let roll = (foot.pitch_rad.sin() * 3.58).clamp(-1., 1.);
            let weight = (1. - clearance / 0.048).clamp(0., 1.) * (1. - 0.55 * roll.abs());
            if weight < 0.04 {
                continue;
            }
            let ankle = eirru_core::leg_centers(side)[2] * scale;
            let sole_yaw = yaw + foot.yaw_rad + 0.1 * side;
            let center = feet
                + Quat::from_rotation_y(yaw)
                    * (foot.ankle(ankle, 1.0) + heel.lerp(toe, 0.5 + 0.43 * roll) * scale);
            if let Some(ik) = foot.ik {
                if ik.on_geometry {
                    let normal = Vec3::from(ik.normal);
                    let projected = center - normal * normal.dot(center - Vec3::from(ik.surface_m));
                    let forward = Quat::from_rotation_y(sole_yaw) * Vec3::Z;
                    self.ground.contact_patch(
                        projected,
                        normal,
                        forward,
                        scale * weight,
                        scene.terrain(),
                    );
                }
                continue;
            }
            let on_floor = scene.objects().iter().enumerate().any(|(index, obj)| {
                if scene.transform(index).is_some() || !scene.horizontal_support(index) {
                    return false;
                }
                let Object::Box {
                    center: origin,
                    size,
                    ..
                } = obj
                else {
                    return false;
                };
                let top = origin[1] + 0.5 * size[1];
                if (top - feet.y).abs() > 0.0035 {
                    return false;
                }
                let d = obj.orientation().conjugate() * (center - Vec3::from(*origin));
                d.x.abs() + 0.075 * scale < size[0] * 0.5
                    && d.z.abs() + 0.075 * scale < size[2] * 0.5
            });
            if on_floor {
                let span = scale * weight;
                self.boxes
                    .entry((Some(eirru_core::Profile::Cylinder), 0.435_f32.to_bits()))
                    .or_default()
                    .push(Instance::new(
                        center.with_y(feet.y + 0.004),
                        vec3(0.167 * span, 0.0005, 0.330 * span),
                        sole_yaw,
                    ));
            }
        }
    }

    pub fn upload(&self, device: &wgpu::Device) -> Vec<Batch> {
        let mut batches = Vec::new();
        if !self.ground.indices.is_empty() {
            batches.push(Batch::upload(
                device,
                &self.ground,
                &[Instance::new(Vec3::ZERO, Vec3::ONE, 0.)],
            ));
        }
        for (&(profile, tone), instances) in &self.boxes {
            batches.push(Batch::upload(
                device,
                &Mesh::prop(profile, f32::from_bits(tone)),
                instances,
            ));
        }
        for (mesh, instance) in &self.posed {
            batches.push(Batch::upload(device, mesh, std::slice::from_ref(instance)));
        }
        for (&tone, instances) in &self.vehicles {
            batches.push(Batch::upload(
                device,
                &Mesh::reference_car(f32::from_bits(tone)),
                instances,
            ));
        }
        for (&tone, instances) in &self.figures {
            let mesh = Mesh::reference_figure(None, 1.8, self.level, f32::from_bits(tone));
            batches.push(Batch::upload(device, &mesh, instances));
        }
        if !self.actors.is_empty() {
            let mesh = match self.level {
                Appearance::Director => Mesh::director_figure(),
                Appearance::Action => Mesh::action_figure(None, 1.8),
                _ => Mesh::mannequin(),
            };
            batches.push(Batch::upload(device, &mesh, &self.actors));
        }
        batches
    }

    /// Fit a directional-light frustum around the scene, independent of its IDs.
    pub fn light_matrix(&self, direction: Vec3) -> (Mat4, f32) {
        let center = self.min * 0.5 + self.max * 0.5;
        let radius = (self.max - center).length().max(0.01) * 1.02;
        let eye = center + direction * (2.0 * radius);
        let view = view::look_at_mat4(eye, center, Vec3::Y);
        let projection =
            directx::orthographic(-radius, radius, -radius, radius, radius * 0.9, radius * 3.1);
        (projection * view, 2.0 * radius)
    }
}

// Retain *all* solid occluders, including tiny props and thin partitions. Group
// surfaces by dimensions in metres, never by name, source material or apparent
// screen size. Moving objects keep their tone even when crossing a threshold.
fn reference_tone(level: Appearance, size: Vec3, y: f32, moving: bool) -> f32 {
    if moving {
        return 0.29;
    }
    let long = size.x.max(size.z);
    let short = size.x.min(size.z);
    let flat = size.y < 0.025;
    let ground = y + size.y * 0.5 <= 0.01;
    if ground && flat && short >= 0.16 && long >= 0.9 {
        // Broad ground markings still convey distance and perspective.
        return if level == Appearance::Pose {
            0.79
        } else {
            0.87
        };
    }
    if ground && size.y < 0.6 {
        return 0.69;
    }
    if (size.y >= 1.35 && long >= 0.12)
        || (long >= 1.35 && y > 1.4)
        || (y > 2.0 && short >= 0.08)
        || (long > 2. && size.y > 0.5 && short < 0.32)
    {
        // -1 marks a wall, other negative values mark static foreground props.
        return -1.0;
    }
    if long >= 2.0 && size.y < 0.35 && y < 0.25 {
        return 0.61;
    }
    if level == Appearance::Pose {
        -0.37
    } else {
        -0.30
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_detail_filters_instances_and_parts_without_changing_scene_geometry() {
        use eirru_core::Document;
        use serde_json::json;
        let mut doc: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../examples/agent/scene.json")).unwrap();
        doc["objects"] = json!([]);
        let asset = json!({"schema":"eirru.asset/1","id":"test","label":"车轮","version":1,"parts":[
            {"id":"badge","center":[0,0,0],"size":[0.1,0.1,0.1],"detail":"decor"},
            {"id":"tyre","center":[0,0,0],"size":[1,1,1]},
            {"id":"spoke","center":[0,0,0],"size":[0.1,1,0.1],"detail":"action"}
        ]});
        doc["instances"] = json!([{"id":"left","asset":asset,"at":[-1,0,0]},
                                {"id":"right","asset":asset,"at":[1,0,0],"detail":"decor"}]);
        let Document::Still(scene) = Document::parse(&serde_json::to_vec(&doc).unwrap()).unwrap()
        else {
            panic!()
        };
        for (level, n) in [
            (Appearance::Director, 1),
            (Appearance::Minimal, 1),
            (Appearance::Action, 2),
            (Appearance::Clay, 6),
        ] {
            let g = Geometry::for_appearance(&scene, level);
            assert_eq!(g.boxes.values().map(Vec::len).sum::<usize>(), n);
            assert_eq!(scene.objects().len(), 6);
            assert!(scene.show_proxy(0, level));
            assert!(!scene.show_proxy(1, level));
            assert_eq!(scene.show_proxy(3, level), level == Appearance::Clay);
        }
        doc["instances"][0]["detail"] = json!("unknown");
        assert!(Document::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
    }

    #[test]
    fn seated_proxies_keep_the_authored_hand_action_and_physical_contacts() {
        use eirru_core::{Bone, Document, Profile};
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/canal-chase/undertow.json"
        ))
        .unwrap();
        let Document::Animated(a) = Document::parse(&data).unwrap() else {
            panic!()
        };
        for f in [144, 259, 288, 544] {
            let sample = a.sample_frame(f).unwrap();
            let positions = serde_json::to_value(&sample.rigs).unwrap();
            let scene = &sample.scene;
            let director = Geometry::for_appearance(scene, Appearance::Director);
            let action = Geometry::for_appearance(scene, Appearance::Action);
            let clay = Geometry::for_appearance(scene, Appearance::Clay);
            let count = |g: &Geometry| g.boxes.values().map(Vec::len).sum::<usize>();
            assert!(count(&director) < count(&action) && count(&action) < count(&clay));
            for rig in &sample.rigs {
                let head = Vec3::from(rig.joints[&Bone::Head]);
                let near = |i: &&Instance| Vec3::from_slice(&i.origin_sin).distance(head) < 0.06;
                assert_eq!(
                    director
                        .boxes
                        .iter()
                        .filter(|((p, _), _)| *p == Some(Profile::Sphere))
                        .flat_map(|(_, v)| v)
                        .filter(near)
                        .count(),
                    1
                );
                let palm = Vec3::from(rig.joints[&Bone::PalmR]);
                let drawn = director
                    .boxes
                    .values()
                    .flatten()
                    .any(|i| Vec3::from_slice(&i.origin_sin).distance(palm) < 0.01);
                assert_eq!(
                    drawn,
                    rig.target == "bike",
                    "bind hands only where the action needs them"
                );
            }
            assert_eq!(positions, serde_json::to_value(&sample.rigs).unwrap());
        }
    }

    #[test]
    fn director_follows_only_the_root_including_walk_stop_and_turn() {
        for data in [
            include_bytes!("../../../examples/crossing.json").as_slice(),
            include_bytes!("../../../examples/motion-study.json").as_slice(),
        ] {
            let eirru_core::Document::Animated(a) = eirru_core::Document::parse(data).unwrap()
            else {
                panic!()
            };
            let mut color = None;
            for f in 0..a.frame_count() {
                let scene = a.sample_frame(f).unwrap().scene;
                let g = Geometry::for_appearance(&scene, Appearance::Director);
                assert!(g.posed.is_empty() && g.figures.is_empty());
                assert!(g.ground.vertices.is_empty());
                let props = scene
                    .objects()
                    .iter()
                    .filter(|o| matches!(o, Object::Box { .. }))
                    .count();
                assert_eq!(
                    g.boxes.values().map(Vec::len).sum::<usize>(),
                    props,
                    "no foot decals"
                );
                let [instance] = g.actors.as_slice() else {
                    panic!("expected one blocking figure")
                };
                let (feet, height, forward) = scene
                    .objects()
                    .iter()
                    .find_map(|o| match o {
                        Object::Mannequin {
                            feet,
                            height,
                            forward,
                            ..
                        } => Some((feet, height, forward)),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(instance.origin_sin[..3], *feet);
                assert_eq!(instance.scale_cos[..3], [*height; 3]);
                let (s, c) = forward[0].atan2(forward[2]).sin_cos();
                assert_eq!((instance.origin_sin[3], instance.scale_cos[3]), (s, c));
                assert_eq!(instance.tint, *color.get_or_insert(instance.tint));
            }
        }
    }

    #[test]
    fn walking_mesh_matches_the_exported_head_heels_and_toes_at_every_articulated_level() {
        let eirru_core::Document::Animated(a) =
            eirru_core::Document::parse(include_bytes!("../../../examples/walk-profile.json"))
                .unwrap()
        else {
            panic!()
        };
        for f in 9..129 {
            let scene = a.sample_frame(f).unwrap().scene;
            let actor = scene.joints().next().unwrap();
            let [left, right] = actor.sides;
            let targets = [
                actor.crown_m,
                left.heel_m,
                left.toe_m,
                right.heel_m,
                right.toe_m,
            ];
            for level in Appearance::ARTICULATED {
                let geometry = Geometry::for_appearance(&scene, level);
                let (mesh, instance) = &geometry.posed[0];
                let [x, y, z, s] = instance.origin_sin;
                let yaw = Quat::from_rotation_y(s.atan2(instance.scale_cos[3]));
                let origin = vec3(x, y, z);
                let mut closest = [f32::INFINITY; 5];
                let mut floor = f32::INFINITY;
                for v in &mesh.vertices {
                    let p = origin + yaw * (Vec3::from(v.position) * instance.scale_cos[0]);
                    assert!(p.is_finite());
                    floor = floor.min(p.y);
                    for (distance, target) in closest.iter_mut().zip(targets) {
                        *distance = distance.min(p.distance_squared(target.into()));
                    }
                }
                assert!(floor.abs() < 1e-6, "frame {f} {level}: floor {floor}");
                assert!(
                    closest.iter().all(|&d| d < 1e-10),
                    "frame {f} {level}: {closest:?}"
                );
            }
        }
    }

    #[test]
    fn action_mesh_has_two_distinct_actors_and_spherical_fists_at_the_exported_wrist_positions() {
        use eirru_core::{Document, FIST_RADIUS};
        let Document::Animated(a) =
            Document::parse(include_bytes!("../../../examples/duel.json")).unwrap()
        else {
            panic!()
        };
        let mut cast = None;
        for frame in [0, 48, 58, 67, 79, 104, 121, 136, 155, 171, 191] {
            let scene = a.sample_frame(frame).unwrap().scene;
            let g = Geometry::for_appearance(&scene, Appearance::Action);
            assert_eq!(g.posed.len(), 2);
            let colors = [g.posed[0].1.tint, g.posed[1].1.tint];
            assert_ne!(colors[0], colors[1]);
            assert_eq!(*cast.get_or_insert(colors), colors);
            for ((mesh, instance), joints) in g.posed.iter().zip(scene.joints()) {
                let [x, y, z, s] = instance.origin_sin;
                let yaw = Quat::from_rotation_y(s.atan2(instance.scale_cos[3]));
                let height = instance.scale_cos[0];
                let radius = FIST_RADIUS * height / 1.8;
                for side in &joints.sides {
                    let wrist = Vec3::from(side.wrist_m);
                    let offsets: Vec<_> = mesh
                        .vertices
                        .iter()
                        .map(|v| vec3(x, y, z) + yaw * (Vec3::from(v.position) * height) - wrist)
                        .filter(|d| (d.length() - radius).abs() < 1e-5)
                        .collect();
                    assert!(offsets.len() > 650, "missing fist at frame {frame}");
                    for dir in [Vec3::X, Vec3::Y, Vec3::Z] {
                        for sign in [-1., 1.] {
                            assert!(offsets.iter().any(|d| d.dot(dir) * sign > radius - 0.001));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scene_bounds_fit_the_shadow_volume() {
        let scene = Scene::parse(include_bytes!("../../../examples/doorway.json")).unwrap();
        let geometry = Geometry::from_scene(&scene);
        let (matrix, _) = geometry.light_matrix(vec3(-0.55, 1.0, 0.66).normalize());
        for x in [geometry.min.x, geometry.max.x] {
            for y in [geometry.min.y, geometry.max.y] {
                for z in [geometry.min.z, geometry.max.z] {
                    let p = matrix.project_point3(vec3(x, y, z));
                    assert!(p.x.abs() < 1.0 && p.y.abs() < 1.0 && (0.0..=1.0).contains(&p.z));
                }
            }
        }
    }
}

#[cfg(test)]
mod footing;
