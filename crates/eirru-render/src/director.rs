//! Rigid blocking models. No pose, bone, foot or gait parameters enter this mesh.
use crate::mesh::Mesh;
use eirru_core::{Object, Scene};
use glam::{Quat, Vec3, vec3};
use std::collections::BTreeMap;

// Linear RGB. Identity is a property of the actor, not the order in which the
// camera sees the cast. Use a second slot for colliding IDs in the same shot.
const COLORS: [[f32; 3]; 8] = [
    [0.025, 0.28, 0.52],
    [0.85, 0.105, 0.048],
    [0.02, 0.42, 0.28],
    [0.90, 0.46, 0.028],
    [0.43, 0.115, 0.54],
    [0.08, 0.38, 0.58],
    [0.87, 0.25, 0.035],
    [0.67, 0.055, 0.145],
];
pub(super) const VEHICLE: [f32; 3] = [0.085, 0.215, 0.36];

/// Name the exact palette swatch used by the renderer, including collisions.
pub fn cast_color_name(color: [f32; 3]) -> Option<&'static str> {
    let names = [
        "深蓝色",
        "橙红色",
        "青绿色",
        "金黄色",
        "紫色",
        "天蓝色",
        "橙色",
        "玫红色",
    ];
    COLORS.iter().position(|c| *c == color).map(|i| names[i])
}

/// Linear RGB base colours assigned to the actors in director and action views.
pub fn cast(scene: &Scene) -> BTreeMap<&str, [f32; 3]> {
    let mut cast: BTreeMap<_, _> = scene
        .objects()
        .iter()
        .filter(|o| matches!(o, Object::Mannequin { .. }))
        .map(|o| (o.id(), [0.; 3]))
        .collect();
    let mut uses = [0usize; COLORS.len()];
    for (id, color) in &mut cast {
        let start = crc32fast::hash(id.as_bytes()) as usize % COLORS.len();
        let slot = (0..COLORS.len())
            .map(|i| (start + i) % COLORS.len())
            .min_by_key(|&i| uses[i])
            .unwrap();
        *color = COLORS[slot];
        uses[slot] += 1;
    }
    cast
}

// Keep actual occluders and the shapes of the set. Group them into a small
// neutral palette so small props don't compete with people or moving vehicles.
pub(super) fn set_tone(size: Vec3, center_y: f32, moving: bool) -> f32 {
    if moving {
        return 0.32;
    }
    let top = center_y + size.y * 0.5;
    if top <= 0.01 && size.y < 0.6 {
        if size.y < 0.025 && size.x.min(size.z) > 0.06 {
            return 0.91;
        }
        return if top < -0.0005 { 0.42 } else { 0.69 };
    }
    if size.y > 1.3 || size.x.max(size.z) > 2.0 {
        0.78
    } else {
        0.62
    }
}

// The cap overlaps the ball slightly so no sliver of sky can appear between
// them. Only the two rims are eased. The entire middle of the column is straight.
const HEAD_RADIUS: f32 = 0.11;
// A concentric sphere and cylinder are invariant under yaw. A small fixed
// forward offset makes a look left/right readable without adding facial marks.
const HEAD_CENTER: Vec3 = vec3(0., 1. - HEAD_RADIUS, 0.03);
const BODY_RADIUS: f32 = 0.133;
const BODY_TOP: f32 = 0.793;

impl Mesh {
    /// Unit height, rooted at the centre of the base on the support plane.
    pub(super) fn director_figure() -> Self {
        let mut m = Self::default();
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
        m.loft_with_sides::<64>(
            Vec3::ZERO,
            Quat::IDENTITY,
            &rings.map(|(y, r)| [y, r, r, 0.]),
            1.,
        );
        m.oval_with_segments::<33, 64>(HEAD_CENTER, Vec3::splat(HEAD_RADIUS), 1.);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vertex_belongs_to_a_single_spherical_head_or_cylindrical_body() {
        let m = Mesh::director_figure();
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        let mut head_bottom = f32::INFINITY;
        let mut column_top = f32::NEG_INFINITY;
        let mut side = 0;
        for v in &m.vertices {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
            if (p.distance(HEAD_CENTER) - HEAD_RADIUS).abs() < 1e-6 {
                head_bottom = head_bottom.min(p.y);
            } else {
                column_top = column_top.max(p.y);
                let r = p.x.hypot(p.z);
                assert!((0.0..=BODY_TOP).contains(&p.y) && r <= BODY_RADIUS + 1e-6);
                if (0.008..BODY_TOP - 0.014).contains(&p.y) {
                    assert!((r - BODY_RADIUS).abs() < 1e-6);
                    side += 1;
                }
            }
        }
        assert!(head_bottom < column_top && side > 0);
        assert_eq!((min.y, max.y), (0., 1.));
    }

    #[test]
    fn cast_colors_survive_reordering_and_handle_collisions() {
        let mut data: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../examples/staging.json")).unwrap();
        let first = Scene::parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        let palette = cast(&first);
        assert_ne!(palette["performer_a"], palette["performer_b"]);
        data["objects"].as_array_mut().unwrap().reverse();
        let second = Scene::parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(palette, cast(&second));

        let name = (0..100)
            .map(|n| format!("id{n}"))
            .find(|id| crc32fast::hash(id.as_bytes()) % 8 == crc32fast::hash(b"performer_a") % 8)
            .unwrap();
        data["objects"][0]["id"] = serde_json::json!(name);
        let third = Scene::parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        let palette = cast(&third);
        assert_ne!(palette["performer_a"], palette[name.as_str()]);
    }
}
