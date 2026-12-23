//! Check the actual indexed triangles given to the GPU, not just IK targets.
use super::*;
use eirru_core::{Document, Terrain};

fn gap(p: Vec3, terrain: Option<&Terrain>) -> f32 {
    if let Some(t) = terrain {
        return p.y - t.project(p).y;
    }
    // The 10 mm mat in footing-pivot. All shoe vertices are within its width.
    p.y - if (0.09..=1.79).contains(&p.x) {
        0.010
    } else {
        0.
    }
}

fn mesh_gap(mesh: &Mesh, instance: &Instance, scene: &Scene) -> f32 {
    let [x, y, z, s] = instance.origin_sin;
    let origin = vec3(x, y, z);
    let yaw = Quat::from_rotation_y(s.atan2(instance.scale_cos[3]));
    let world = |v: [f32; 3]| origin + yaw * (Vec3::from(v) * instance.scale_cos[0]);
    let terrain = scene.terrain();
    let mut closest = f32::INFINITY;
    let positions: Vec<_> = mesh
        .vertices
        .iter()
        .map(|v| {
            let p = world(v.position);
            assert!(p.is_finite());
            closest = closest.min(gap(p, terrain));
            p
        })
        .collect();
    // A good global minimum alone could hide a floating second foot
    // during double support. Locate each loaded point on the actual mesh.
    for foot in scene.joints().next().unwrap().pose.feet {
        let Some(anchor) = foot.ik.unwrap().anchor_m else {
            continue;
        };
        let p = Vec3::from(anchor);
        let on_vertex = positions.iter().any(|v| v.distance_squared(p) < 1e-10);
        if !on_vertex {
            let on_edge = mesh.indices.as_chunks::<3>().0.iter().any(|face| {
                let points = face.map(|i| positions[i as usize]);
                (0..3).any(|i| {
                    let a = points[i];
                    let d = points[(i + 1) % 3] - a;
                    let u = (p - a).dot(d) / d.length_squared();
                    (0.0..=1.0).contains(&u) && (a + d * u).distance_squared(p) < 1e-10
                })
            });
            assert!(on_edge, "missing contact at {p:?}");
        }
    }
    let knots: &[[f32; 2]] = terrain.map_or(&[[0.09, 0.01], [1.79, 0.01]], |t| &t.profile_m);
    for &[run, elevation] in knots {
        if (run - terrain.map_or(x, |t| t.run(origin))).abs() > 0.9 {
            continue;
        }
        let delta = |p: Vec3| terrain.map_or(p.x, |t| t.run(p)) - run;
        // On a crease the first point to touch can lie between two vertices.
        for tri in mesh.indices.as_chunks::<3>().0 {
            let ps = tri.map(|i| positions[i as usize]);
            if ps.iter().all(|p| p.y > elevation + 0.02) {
                continue;
            }
            for i in 0..3 {
                let a = ps[i];
                let b = ps[(i + 1) % 3];
                let (d, e) = (delta(a), delta(b));
                if d * e < 0. {
                    let at = a.lerp(b, d / (d - e));
                    closest = closest.min(at.y - elevation);
                }
            }
        }
    }
    closest
}

#[test]
fn every_articulated_appearance_touches_the_rendered_slope_crease_and_mat_without_clipping() {
    for data in [
        include_bytes!("../../../../examples/footing-turn.json").as_slice(),
        include_bytes!("../../../../examples/footing-hill.json").as_slice(),
        include_bytes!("../../../../examples/footing-pivot.json").as_slice(),
    ] {
        let Document::Animated(a) = Document::parse(data).unwrap() else {
            panic!()
        };
        let mut worst = [0_f32; Appearance::ARTICULATED.len()];
        for f in 0..a.frame_count() {
            let scene = a.sample_frame(f).unwrap().scene;
            for (index, level) in Appearance::ARTICULATED.into_iter().enumerate() {
                let g = Geometry::for_appearance(&scene, level);
                let (mesh, instance) = &g.posed[0];
                let min = mesh_gap(mesh, instance, &scene);
                worst[index] = worst[index].max(min.abs());
                assert!(
                    min.abs() < 0.00001,
                    "{} frame {f}, {level}, min gap {min} m",
                    scene.id()
                );
            }
        }
        println!(
            "{} · peak absolute mesh error in metres {worst:?}",
            a.base().id()
        );
    }
}

#[test]
fn rotated_terrain_and_measurement_marks_share_the_same_walkable_top() {
    let mut data: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../examples/footing-turn.json")).unwrap();
    data["terrain"]["direction_xz"] = serde_json::json!([0.8, -0.6]);
    data["terrain"]["width_m"] = serde_json::json!(7);
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(&data).unwrap()).unwrap()
    else {
        panic!()
    };
    let t = a.base().terrain().unwrap();
    for level in Appearance::ALL {
        let mut ground = Mesh::default();
        ground.walking_surface(t, level);
        let mut count = 0;
        for face in ground.indices.as_chunks::<3>().0 {
            let [a, b, c] = face.map(|i| Vec3::from(ground.vertices[i as usize].position));
            let n = (b - a).cross(c - a).normalize();
            assert!(n.is_finite());
            if n.y.abs() < 1e-5 {
                continue;
            }
            count += 1;
            let p = (a + b + c) / 3.;
            assert!(p.distance(t.project(p)) < 2e-6);
            assert!(n.dot(t.normal(p)) > 0.99999);
        }
        assert!(count > 80);
    }
}

#[test]
fn turning_on_a_sharp_crest_or_valley_never_cuts_the_foot_through_the_fold() {
    let mut data: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../examples/footing-pivot.json")).unwrap();
    data["objects"].as_array_mut().unwrap().truncate(1);
    // Deliberately plant directly over a sharp change, including a diagonal
    // one. The other two test shots cross most creases during swing.
    for (slope, dir) in [(0.42, [1., 0.]), (-0.38, [0.8, 0.6]), (0.6, [0.6, -0.8])] {
        data["terrain"] = serde_json::json!({"direction_xz":dir,"origin_xz":[0.95,0.],"width_m":6.,
            "profile_m":[[-4.,-4.*slope],[0.,0.],[4.,-4.*slope]]});
        let Document::Animated(a) = Document::parse(&serde_json::to_vec(&data).unwrap()).unwrap()
        else {
            panic!()
        };
        for f in (40..104).step_by(2) {
            let scene = a.sample_frame(f).unwrap().scene;
            for level in Appearance::ARTICULATED {
                let g = Geometry::for_appearance(&scene, level);
                let (mesh, instance) = &g.posed[0];
                let min = mesh_gap(mesh, instance, &scene);
                assert!(
                    min.abs() < 1e-5,
                    "slope {slope} frame {f}, {level}, min gap {min} m"
                );
            }
        }
    }
}
