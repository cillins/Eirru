//! Measurements here use exported leg lengths and world space heel/toe
//! positions. No reference to the solver's planned foot location is needed.
use eirru_core::{Animation, Contact, Document, JointSample, Side, leg_centers};
use glam::{Quat, Vec3};
use serde_json::{Value, json};

const HILL: &[u8] = include_bytes!("../../../examples/footing-hill.json");
const TURN: &[u8] = include_bytes!("../../../examples/footing-turn.json");
const PIVOT: &[u8] = include_bytes!("../../../examples/footing-pivot.json");

fn source(data: &[u8]) -> Value {
    serde_json::from_slice(data).unwrap()
}
fn parse(v: &Value) -> Box<Animation> {
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(v).unwrap()).unwrap() else {
        panic!()
    };
    a
}

fn knee(s: &Side) -> f32 {
    let k = Vec3::from(s.knee_m);
    (Vec3::from(s.hip_m) - k)
        .angle_between(k - Vec3::from(s.ankle_m))
        .to_degrees()
}

fn bones(j: &JointSample, height: f32) {
    for (i, leg) in j.sides.iter().enumerate() {
        let [h, k, a] = leg_centers([-1., 1.][i]);
        for (p, q, length) in [
            (leg.hip_m, leg.knee_m, h.distance(k)),
            (leg.knee_m, leg.ankle_m, k.distance(a)),
        ] {
            assert!(
                (Vec3::from(p).distance(q.into()) - length * height / 1.8).abs() < 1e-5,
                "leg {i}: {p:?} {q:?}"
            );
        }
    }
}

fn check_plane(a: &Animation, height: f32) {
    let t = a.base().terrain().unwrap();
    let mut locks = [[None; 2]; 2];
    let mut samples = [0; 2];
    let mut both = 0;
    let mut one = 0;
    for tick in 0..=(a.duration_s() * 120.) as u32 {
        let s = a.sample_time(tick as f64 / 120.).unwrap().scene;
        let j = s.joints().next().unwrap();
        bones(&j, height);
        let root = s.motion(0).unwrap();
        let normal = t.normal(root.position.into());
        let f = root.forward.unwrap();
        let yaw = Quat::from_rotation_y(f[0].atan2(f[2]));
        match j.sides.iter().filter(|s| s.contact != Contact::Air).count() {
            1 => one += 1,
            2 => both += 1,
            _ => panic!("airborne at {tick}"),
        }
        for (i, leg) in j.sides.iter().enumerate() {
            let foot = j.pose.feet[i];
            let ik = foot.ik.unwrap();
            assert!(ik.on_geometry);
            assert_eq!(foot.planted, ik.anchor_m.is_some());
            assert!(ik.clearance_m >= 0.);
            let ends = match leg.contact {
                Contact::Air => [false, false],
                Contact::Heel => [true, false],
                Contact::Toe => [false, true],
                Contact::Sole => [true, true],
            };
            if leg.contact == Contact::Sole {
                let up = yaw * foot.rotation() * Vec3::Y;
                assert!(up.distance(normal) < 2e-6, "not flush: {up:?} {normal:?}");
            }
            for (n, p) in [leg.heel_m, leg.toe_m]
                .map(Vec3::from)
                .into_iter()
                .enumerate()
            {
                let gap = p.y - t.project(p).y;
                assert!(gap >= -2e-6, "penetration at {tick} {gap}");
                if ends[n] {
                    assert!(gap.abs() < 2e-6, "hover at {tick} {gap}");
                    let first = locks[i][n].get_or_insert(p);
                    assert!(
                        p.distance(*first) < 1e-5,
                        "slip at {tick} on {i}: {first:?} → {p:?}"
                    );
                    samples[i] += 1;
                } else {
                    locks[i][n] = None;
                }
            }
        }
    }
    assert!(both > 0 && one > 0 && samples.iter().all(|v| *v > 100));
}

#[test]
fn turn_up_across_and_downhill_holds_each_loaded_heel_and_toe() {
    for (height, grade, sign) in [
        (1.8, 0.19, 1.),
        (1.4, 0.32, -1.),
        (2.1, -0.24, 1.),
        (1.9, 0.6, -1.),
    ] {
        let mut v = source(TURN);
        v["objects"][0]["height"] = json!(height);
        v["terrain"]["profile_m"] = json!([[-6, -6. * grade], [6, 6. * grade]]);
        v["timeline"]["clips"][2]["forward"] = json!([0, 0, sign]);
        if sign < 0. {
            v["objects"][0]["feet"][2] = json!(0.72);
            for n in [1, 3, 5] {
                let z = v["timeline"]["clips"][n]["to"][2].as_f64().unwrap();
                v["timeline"]["clips"][n]["to"][2] = json!(-z);
            }
        }
        check_plane(&parse(&v), height);
    }
}

#[test]
fn reverse_pivot_and_diagonal_walk_on_a_rotated_ramp_have_no_locked_foot_drift() {
    let mut v = source(PIVOT);
    v["objects"].as_array_mut().unwrap().truncate(1);
    v["terrain"] = json!({"direction_xz":[3,4],"origin_xz":[0.4,0.1],"width_m":8,
        "profile_m":[[-6,-1.2],[6,1.2]]});
    let a = parse(&v);
    check_plane(&a, 1.8);
    let j = a.sample_time(2.95).unwrap().scene.joints().next().unwrap();
    assert!(j.sides.iter().all(|s| s.contact == Contact::Sole));
    assert!((j.sides[0].ankle_m[1] - j.sides[1].ankle_m[1]).abs() > 0.02);
}

#[test]
fn unkeyed_actor_gaps_and_stationary_holds_are_grounded_too() {
    let mut v = source(TURN);
    v["objects"].as_array_mut().unwrap().push(json!({
        "id":"observer","kind":"mannequin","feet":[0,2,1.7],"forward":[0,0,1],"height":1.55
    }));
    v["timeline"]["clips"][2]["start_s"] = json!(3.25);
    let a = parse(&v);
    let mut first = None;
    for frame in 0..a.frame_count() {
        let sample = a.sample_frame(frame).unwrap();
        let actor = sample.scene.joints().nth(1).unwrap();
        bones(&actor, 1.55);
        let t = sample.scene.terrain().unwrap();
        let value = serde_json::to_value(&actor).unwrap();
        assert_eq!(*first.get_or_insert(value.clone()), value);
        for s in actor.sides {
            assert_eq!(s.contact, Contact::Sole);
            for p in [s.heel_m, s.toe_m].map(Vec3::from) {
                assert!(p.distance(t.project(p)) < 1e-6);
            }
        }
    }
    let review = a.review().unwrap();
    assert_eq!(
        review.grounding["observer"].double_support_frames,
        a.frame_count()
    );
    assert_eq!(review.grounding["walker"].supported_frames, a.frame_count());
}

#[test]
fn one_walk_follows_every_crease_and_counts_surface_distance_in_both_directions() {
    for dir in [1., -1.] {
        let mut v = source(HILL);
        v["objects"][0]["feet"] = json!([-4.8 * dir, 9, 0]);
        v["objects"][0]["forward"] = json!([dir, 0, 0]);
        v["timeline"]["clips"][1]["to"] = json!([4.8 * dir, -3, 0]);
        let a = parse(&v);
        let distance = 3. + 2. * 3.3_f32.hypot(0.66);
        assert!((a.clips()[1].length_m - distance).abs() < 2e-6);
        for tick in 0..=960 {
            let s = a.sample_time(tick as f64 / 120.).unwrap().scene;
            let j = s.joints().next().unwrap();
            bones(&j, 1.8);
            let root = s.motion(0).unwrap();
            let [x, y, _] = root.position;
            let expected = ((3.8 - x.abs()) * 0.2).clamp(0., 0.66);
            assert!((y - expected).abs() < 1e-6);
            assert!((s.camera().target[1] - 0.91 - y).abs() < 2e-6);
            assert!(j.sides.iter().any(|s| s.contact != Contact::Air));
            for foot in &j.pose.feet {
                let ik = foot.ik.unwrap();
                if let Some(p) = ik.anchor_m {
                    let q = Vec3::from(p);
                    assert!(q.distance(s.terrain().unwrap().project(q)) < 1e-6);
                }
            }
        }
    }
}

#[test]
fn changing_fps_reverse_seeking_and_reloading_keep_the_same_ik_solution() {
    let mut v = source(TURN);
    let a = parse(&v);
    v["timeline"]["fps"] = json!(120);
    let b = parse(&v);
    let reloaded = parse(&serde_json::to_value(&a).unwrap());
    let pose = |anim: &Animation, f| {
        serde_json::to_value(anim.sample_frame(f).unwrap().scene.joints().next().unwrap()).unwrap()
    };
    for f in (0..a.frame_count()).rev() {
        let expected = pose(&a, f);
        assert_eq!(expected, pose(&b, 5 * f));
        assert_eq!(expected, pose(&reloaded, f));
    }
    let changed = a.retime("climb", 1.1, 1.5).unwrap();
    let at = |a: &Animation| {
        Vec3::from(
            a.sample_time(1.5)
                .unwrap()
                .scene
                .motion(0)
                .unwrap()
                .position,
        )
    };
    assert!(at(&a).distance(at(&changed)) < 1e-6);
    check_plane(&changed, 1.8);
}

#[test]
fn pressure_rolls_around_a_mat_edge_and_ignores_moving_boxes() {
    let a = parse(&source(PIVOT));
    let mut touched_edge = false;
    for i in 0..=720 {
        let j = a
            .sample_time(i as f64 / 120.)
            .unwrap()
            .scene
            .joints()
            .next()
            .unwrap();
        for (foot, leg) in j.pose.feet.iter().zip(j.sides) {
            let ik = foot.ik.unwrap();
            if let Some(p) = ik.anchor_m {
                assert!(ik.on_geometry);
                let h = if p[0] >= 0.09 - 1e-6 { 0.01 } else { 0. };
                assert!((p[1] - h).abs() < 1e-6);
                if (p[0] - 0.09).abs() < 1e-6 && foot.pitch_rad > 0.03 {
                    touched_edge = true;
                }
            }
            for p in [leg.heel_m, leg.toe_m] {
                let h = if p[0] >= 0.09 { 0.01 } else { 0. };
                assert!(p[1] >= h - 1e-6);
            }
        }
    }
    assert!(touched_edge);
    let mut v = source(PIVOT);
    v["timeline"]["clips"].as_array_mut().unwrap().push(json!({
        "id":"slide","target":"inlay","action":"move","start_s":0,"end_s":6,"to":[0.84,0.005,0]
    }));
    let a = parse(&v);
    for tick in 0..144 {
        let scene = a.sample_frame(tick).unwrap().scene;
        for foot in scene.joints().next().unwrap().pose.feet {
            assert_eq!(foot.ik.unwrap().surface_m[1], 0.);
        }
    }
}

#[test]
fn terrain_validation_rejects_bad_surfaces_and_unreachable_footprints() {
    for (field, bad) in [
        ("direction_xz", json!([0, 0])),
        ("width_m", json!(0)),
        ("profile_m", json!([[0, 0]])),
        ("profile_m", json!([[0, 0], [0, 0]])),
        ("profile_m", json!([[0, 0], [1, 0.61]])),
        ("markers_m", json!(0.01)),
        ("markers_m", json!(0.05)),
        ("direction_xz", json!([1e30, 1e30])),
    ] {
        let mut v = source(TURN);
        if field == "markers_m" && bad == json!(0.05) {
            v["terrain"]["profile_m"] = json!([[-70, 0], [70, 0]]);
        }
        v["terrain"][field] = bad;
        let err = Document::parse(&serde_json::to_vec(&v).unwrap()).unwrap_err();
        assert_eq!(err.code, "INVALID_TERRAIN", "{err}");
    }
    let mut v = source(TURN);
    v["timeline"]["clips"][1]["to"] = json!([5.95, 0, 0]);
    let err = Document::parse(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert_eq!(err.code, "OFF_TERRAIN");
    v["objects"][0]["feet"] = json!([0, 0, 2.39]);
    let err = Document::parse(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert_eq!(
        (err.code, err.path.as_str()),
        ("OFF_TERRAIN", "objects[0].feet")
    );
    v["objects"][0]["feet"] = json!([0, 0, 0]);
    v.as_object_mut().unwrap().remove("terrain");
    v["timeline"]["clips"][1]["to"] = json!([1, 0.25, 0]);
    let err = Document::parse(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert_eq!(err.code, "INVALID_ACTION");
}

#[test]
fn review_measures_loaded_contacts_and_limits_knee_snaps_at_24_fps() {
    for data in [TURN, HILL, PIVOT] {
        let a = parse(&source(data));
        let review = a.review().unwrap();
        assert!(review.all_landmarks_in_frame && review.warnings.is_empty());
        let g = &review.grounding["walker"];
        assert_eq!(g.supported_frames, a.frame_count());
        assert!(g.double_support_frames > 10 && g.locked_samples > a.frame_count() / 2);
        assert!(g.max_locked_drift_mm < 0.001, "{g:?}");
        assert!(
            g.max_support_error_mm < 0.002 && g.max_landmark_penetration_mm < 0.002,
            "{g:?}"
        );
        assert!(g.max_leg_length_error_mm < 0.002, "{g:?}");
        let mut prev: Option<[f32; 2]> = None;
        for f in 0..a.frame_count() {
            let j = a.sample_frame(f).unwrap().scene.joints().next().unwrap();
            let bends = j.sides.each_ref().map(knee);
            if let Some(before) = prev {
                for (x, y) in bends.into_iter().zip(before) {
                    assert!((x - y).abs() < 16., "frame {f}: {x} vs {y}");
                }
            }
            prev = Some(bends);
        }
    }
}

#[test]
fn all_fifteen_ramp_cases_keep_weight_bearing_and_smooth_leg_recovery() {
    // Signed slope, a sharp crest under the pivot, and an ascent followed
    // by two 90° turns. All tests use the original 24 fps clock.
    for grade in [0.12, 0.20, 0.35, 0.45, 0.60] {
        for bytes in [HILL, TURN, PIVOT] {
            let mut v = source(bytes);
            let name = v["id"].as_str().unwrap().to_string();
            match name.as_str() {
                "footing-hill" => {
                    v["terrain"]["profile_m"] = json!([
                        [-9, 0],
                        [-3.8, 0],
                        [-0.5, 3.3 * grade],
                        [0.5, 3.3 * grade],
                        [3.8, 0],
                        [9, 0]
                    ])
                }
                "footing-pivot" => {
                    v["objects"].as_array_mut().unwrap().truncate(1);
                    v["terrain"] = json!({"direction_xz":[0.65,-0.6],"origin_xz":[0.95,0],"width_m":6,
                        "profile_m":[[-4,-4.*grade],[0,0],[4,-4.*grade]]});
                }
                _ => v["terrain"]["profile_m"] = json!([[-6, -6. * grade], [6, 6. * grade]]),
            }
            let a = parse(&v);
            let mut peak = 0_f32;
            let mut lift = 0_f32;
            let mut prev: Option<([f32; 2], f32)> = None;
            let mut max_error = 0_f32;
            for f in 0..a.frame_count() {
                let scene = a.sample_frame(f).unwrap().scene;
                let j = scene.joints().next().unwrap();
                let t = scene.terrain().unwrap();
                let m = scene.motion(0).unwrap();
                let forward = m.forward.unwrap();
                let yaw = Quat::from_rotation_y(forward[0].atan2(forward[2]));
                bones(&j, 1.8);
                let mut support = 0;
                for (s, foot) in j.sides.iter().zip(j.pose.feet) {
                    let data = foot.ik.unwrap();
                    for p in [s.heel_m, s.toe_m].map(Vec3::from) {
                        assert!(p.y >= t.project(p).y - 2e-6);
                    }
                    if foot.planted {
                        support += 1;
                        let p = Vec3::from(s.ankle_m)
                            + yaw * (foot.rotation() * Vec3::from(data.sole_point_m));
                        max_error = max_error.max(p.distance(t.project(p)));
                    }
                }
                assert!(support > 0, "{name}, grade {grade}, frame {f}");
                let angles = j.sides.each_ref().map(knee);
                let y = j.pose.pelvis_offset_m[1];
                if let Some((last, h)) = prev {
                    lift = lift.max((y - h).abs());
                    for i in [0, 1] {
                        peak = peak.max((angles[i] - last[i]).abs())
                    }
                }
                prev = Some((angles, y));
            }
            println!(
                "{name} grade {grade:.2} frames {} knee_deg {peak:.4} pelvis_step_mm {:.4} contact_mm {:.6}",
                a.frame_count(),
                lift * 1000.,
                max_error * 1000.
            );
            assert!(
                peak < 16. && lift < 0.024 && max_error < 2e-6,
                "{name} grade {grade}: {peak} {lift} {max_error}"
            );
        }
    }
}

#[test]
fn turn_shifts_weight_onto_the_still_leg_before_the_other_foot_moves() {
    let a = parse(&source(PIVOT));
    let mut seen = [false; 2];
    for tick in 0..=192 {
        let s = a.sample_time(2.15 + tick as f64 / 120.).unwrap().scene;
        let j = s.joints().next().unwrap();
        let pose = &j.pose;
        for (i, foot) in pose.feet.iter().enumerate() {
            if foot.ik.unwrap().clearance_m < 0.028 {
                continue;
            }
            let sign = [1., -1.][i];
            assert!(pose.feet[1 - i].planted);
            assert!(pose.pelvis_offset_m[0] * sign > 0.025);
            assert!(pose.body.unwrap().gaze_yaw_rad.abs() > pose.chest_yaw_rad.abs());
            seen[i] = true;
        }
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn adjacent_walk_clips_turn_on_the_support_foot_without_an_idle_frame() {
    for direction in [-1., 1.] {
        let mut v = source(TURN);
        v["terrain"] = json!({"direction_xz":[4,3], "width_m":8.,
            "profile_m":[[-6,-1.5],[6,1.5]]});
        v["objects"][0]["feet"] = json!([-1.6, 0., 0.]);
        v["timeline"]["duration_s"] = json!(6.);
        v["timeline"]["clips"] = json!([
            {"id":"approach","target":"walker","action":"walk",
             "start_s":0., "end_s":2.5, "to":[1.,0.,0.]},
            {"id":"corner","target":"walker","action":"walk",
             "start_s":2.5, "end_s":4.0, "to":[1.,0.,1.5*direction]},
            {"id":"exit","target":"walker","action":"walk",
             "start_s":4., "end_s":6., "to":[-1.,0.,1.5*direction]}
        ]);
        let a = parse(&v);
        check_plane(&a, 1.8);
        for t in [2.5, 4.] {
            let joint = |t| a.sample_time(t).unwrap().scene.joints().next().unwrap();
            let (before, after) = (joint(t - 1e-5), joint(t + 1e-5));
            for (p, q) in before.sides.iter().zip(&after.sides) {
                assert!(Vec3::from(p.heel_m).distance(q.heel_m.into()) < 1e-5);
                assert!(Vec3::from(p.toe_m).distance(q.toe_m.into()) < 1e-5);
            }
        }
    }
}
