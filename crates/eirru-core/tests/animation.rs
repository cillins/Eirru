use eirru_core::{Action, Animation, CameraMode, Document, Scene, SceneError};
use serde_json::{Value, json};

const CROSSING: &[u8] = include_bytes!("../../../examples/crossing.json");
const STUDY: &[u8] = include_bytes!("../../../examples/motion-study.json");

fn compile(input: &[u8]) -> Result<Box<Animation>, SceneError> {
    match Document::parse(input)? {
        Document::Animated(a) => Ok(a),
        _ => panic!("expected animation"),
    }
}

fn edited(f: impl FnOnce(&mut Value)) -> Result<Box<Animation>, SceneError> {
    let mut data: Value = serde_json::from_slice(CROSSING).unwrap();
    f(&mut data);
    compile(&serde_json::to_vec(&data).unwrap())
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.00002, "expected {b}, got {a}");
}

#[test]
fn frame_clock_excludes_endpoint_and_seeks_are_stateless() {
    let a = compile(CROSSING).unwrap();
    assert_eq!((a.fps(), a.frame_count(), a.preview_frame()), (24, 192, 67));
    assert_eq!(a.sample_frame(191).unwrap().time_s, 191.0 / 24.0);
    assert_eq!(a.sample_frame(192).unwrap_err().code, "FRAME_OUT_OF_RANGE");
    for t in [-0.001, 8.01, f64::NAN] {
        assert_eq!(a.sample_time(t).unwrap_err().code, "TIME_OUT_OF_RANGE");
    }
    let end = a.sample_time(8.0).unwrap();
    assert_eq!(end.frame, None);
    let actor = end.scene.motion(0).unwrap();
    assert_eq!(actor.action, Action::Stop);
    near(actor.position[2], -6.3);
    near(actor.travel_m, 9.55);
    let sample = |t| {
        let s = a.sample_frame(t).unwrap().scene;
        json!([s.camera(), s.motion(0), s.motion(1)])
    };
    let reference = sample(18);
    assert_ne!(sample(103), reference);
    assert_eq!(sample(18), reference);
    let b = compile(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert_eq!(json!(a.clips()), json!(b.clips()));
}

#[test]
fn subject_waits_until_the_entire_vehicle_passes() {
    let a = compile(CROSSING).unwrap();
    let plan = &a.clips()[8];
    near(
        plan.clearance_s.unwrap() as f32,
        2.8 + (2.2 + 0.36 + 0.45) / 8.0,
    );
    assert_eq!(plan.start_s, 3.7);
    let mut x = f32::NEG_INFINITY;
    for i in 0..192 {
        let s = a.sample_frame(i).unwrap();
        let m = s.scene.motion(0).unwrap();
        let car = s.scene.motion(1).unwrap();
        assert!(s.scene.projections()[0].in_frame, "frame {i}");
        assert_eq!(s.scene.light_bounds(), a.base().light_bounds());
        if (2.0..3.7).contains(&s.time_s) {
            near(m.position[2], 0.25);
            near(m.speed_m_s, 0.0);
            near(m.travel_m, 3.0);
        }
        if s.time_s >= 3.7 {
            assert!(car.position[0] - 2.2 > 0.36 + 0.45);
        }
        if (2.3..3.3).contains(&s.time_s) {
            let pixel = s.scene.project([car.position[0], 0.735, -3.0]).unwrap();
            assert!(pixel[0] > x);
            x = pixel[0];
        }
    }
    let s = a.sample_time(2.8).unwrap();
    let car = s.scene.motion(1).unwrap();
    near(car.position[0], 0.0);
    near(car.wheel_angle_rad.unwrap(), 12.0 / 0.325);
    near(car.speed_m_s, 8.0);
    assert_eq!(s.scene.motion(0).unwrap().action, Action::Turn);
}

#[test]
fn slow_car_delays_the_walk_and_infeasible_plans_fail() {
    let a = edited(|v| {
        v["timeline"]["clips"][1]["end_s"] = json!(5.7);
        v["timeline"]["clips"][1]["ramp_s"] = json!(0.3);
    })
    .unwrap();
    let walk = &a.clips()[8];
    assert!(walk.start_s > 3.7);
    assert_eq!(walk.requested_start_s, 3.7);
    assert!(walk.peak_speed_m_s > 1.62);
    let s = a.sample_time(walk.start_s).unwrap();
    near(s.scene.motion(1).unwrap().position[0], 3.01);
    near(s.scene.motion(0).unwrap().position[2], 0.25);
    assert_eq!(
        a.sample_time(walk.start_s - 0.01)
            .unwrap()
            .scene
            .motion(0)
            .unwrap()
            .action,
        Action::Stop
    );
    let conflict = edited(|v| v["timeline"]["clips"][1]["end_s"] = json!(7.9)).unwrap_err();
    assert_eq!(conflict.code, "TIME_CONFLICT");
    assert!(conflict.message.contains("cross"));
    let blocked = edited(|v| v["timeline"]["clips"][1]["to"][0] = json!(2.9)).unwrap_err();
    assert_eq!(blocked.code, "CLEARANCE_BLOCKED");
}

#[test]
fn gait_holds_each_support_foot_at_a_fixed_world_position() {
    let a = compile(CROSSING).unwrap();
    let mut anchors = [None; 2];
    let mut lifted = [0; 2];
    for i in 0..200 {
        let s = a.sample_time(i as f64 * 0.01).unwrap();
        let m = s.scene.motion(0).unwrap();
        let pose = m.pose.as_ref().unwrap();
        assert!(pose.feet.iter().any(|f| f.planted));
        for (j, foot) in pose.feet.iter().enumerate() {
            if foot.planted {
                let z = m.position[2] - foot.forward_m;
                near(*anchors[j].get_or_insert(z), z);
                near(foot.lift_m, 0.0);
            } else {
                anchors[j] = None;
                lifted[j] += 1;
                assert!(foot.lift_m >= 0.0);
            }
            assert!(pose.arm_swing_rad[j] * foot.forward_m >= 0.0);
        }
    }
    assert!(lifted.into_iter().all(|n| n > 50));
}

#[test]
fn fixed_follow_dolly_and_orbit_obey_the_same_clock() {
    let follow = compile(CROSSING).unwrap();
    let s = follow.sample_time(1.1).unwrap();
    near(s.scene.camera().eye[2], 6.8 - 1.5);
    let fixed = edited(|v| v["timeline"]["camera"] = json!({"mode":"fixed"})).unwrap();
    assert_eq!(fixed.camera_mode(), CameraMode::Fixed);
    assert_eq!(
        fixed.sample_time(1.1).unwrap().scene.camera().eye,
        fixed.base().camera().eye
    );
    let dolly =
        edited(|v| v["timeline"]["camera"] = json!({"mode":"dolly","distance_m":1})).unwrap();
    let delta = glam::Vec3::from(dolly.base().camera().eye)
        - glam::Vec3::from(dolly.sample_time(4.0).unwrap().scene.camera().eye);
    near(delta.length(), 0.5);
    let orbit = compile(STUDY).unwrap();
    for i in 0..orbit.frame_count() {
        let s = orbit.sample_frame(i).unwrap();
        let camera = s.scene.camera();
        let distance = glam::Vec3::from(camera.eye).distance(glam::Vec3::from(camera.target));
        near(distance, 1.70_f32.hypot(0.34).hypot(3.21));
        assert!(s.scene.projections()[0].in_frame);
    }
}

#[test]
fn bad_timing_references_and_mixed_formats_have_specific_errors() {
    let err = edited(|v| v["timeline"]["clips"][2]["start_s"] = json!(1.95)).unwrap_err();
    assert_eq!(err.code, "TIME_CONFLICT");
    assert_eq!(err.path, "timeline.clips[2].start_s");
    assert!(err.message.contains("approach") && err.message.contains("wait"));
    for (path, value, code) in [
        ("/timeline/fps", json!(0), "INVALID_FPS"),
        ("/timeline/duration_s", json!(8.01), "INVALID_DURATION"),
        (
            "/timeline/camera/subject",
            json!("missing"),
            "INVALID_CAMERA_TRACK",
        ),
        (
            "/timeline/clips/1/target",
            json!("unknown"),
            "UNKNOWN_TARGET",
        ),
        ("/timeline/clips/1/id", json!("approach"), "DUPLICATE_ID"),
        ("/timeline/clips/1/to/2", json!(4), "INVALID_ACTION"),
        (
            "/timeline/clips/8/after_clear/clip",
            json!("absent"),
            "UNKNOWN_CLIP",
        ),
        (
            "/timeline/clips/8/after_clear/clip",
            json!("approach"),
            "INVALID_GATE",
        ),
        ("/schema", json!("director.scene/0.1"), "INVALID_TIMELINE"),
    ] {
        let err = edited(|v| *v.pointer_mut(path).unwrap() = value).unwrap_err();
        assert_eq!(err.code, code, "{err}");
    }
    assert_eq!(Scene::parse(CROSSING).unwrap_err().code, "ANIMATION_INPUT");
}

#[test]
fn turning_and_changing_heading_keep_planted_ankles_still() {
    use glam::{Quat, Vec3, vec3};
    let a = edited(|v| v["objects"][0]["forward"] = json!([1, 0, 0])).unwrap();
    let mut anchors: [Option<Vec3>; 2] = [None; 2];
    for tick in 0..400 {
        let s = a.sample_time(f64::from(tick) / 100.0).unwrap();
        let m = s.scene.motion(0).unwrap();
        let forward = m.forward.unwrap();
        let rotation = Quat::from_rotation_y(forward[0].atan2(forward[2]));
        for (i, anchor) in anchors.iter_mut().enumerate() {
            let rest = vec3(if i == 0 { -0.121 } else { 0.121 }, 0.092, -0.009);
            let ankle = match &m.pose {
                Some(p) if !p.feet[i].planted => {
                    *anchor = None;
                    continue;
                }
                Some(p) => p.feet[i].ankle(rest, 1.0),
                None => rest,
            };
            let world = Vec3::from(m.position) + rotation * ankle;
            let fixed = *anchor.get_or_insert(world);
            assert!(
                fixed.distance(world) < 0.00001,
                "slid at tick {tick}, side {i}, {fixed:?} → {world:?}"
            );
        }
    }
}

#[test]
fn car_retiming_at_a_fixed_event_does_not_move_camera_or_person() {
    let a = compile(CROSSING).unwrap();
    let b = edited(|v| {
        let drive = &mut v["timeline"]["clips"][1];
        drive["start_s"] = json!(1.55);
        drive["end_s"] = json!(4.05);
    })
    .unwrap();
    for i in 0..192 {
        let old = a.sample_frame(i).unwrap();
        let new = b.sample_frame(i).unwrap();
        assert_eq!(json!(old.scene.camera()), json!(new.scene.camera()));
        assert_eq!(json!(old.scene.motion(0)), json!(new.scene.motion(0)));
    }
    let t = b.sample_time(2.8).unwrap();
    let car = t.scene.motion(1).unwrap();
    near(car.position[0], 0.0);
    near(car.speed_m_s, 9.6);
}

#[test]
fn scene_drives_motion_even_with_reordered_refs_and_nonstandard_ids() {
    let a = edited(|v| {
        v["objects"][0]["id"] = json!("甲");
        v["objects"][1]["id"] = json!("乙");
        for clip in v["timeline"]["clips"].as_array_mut().unwrap() {
            clip["target"] = if clip["target"] == "sedan" {
                json!("乙")
            } else {
                json!("甲")
            };
        }
        v["timeline"]["camera"]["subject"] = json!("甲");
        v["timeline"]["clips"].as_array_mut().unwrap().reverse();
        v["objects"].as_array_mut().unwrap().swap(0, 1);
    })
    .unwrap();
    let s = a.sample_time(1.0).unwrap();
    near(s.scene.motion(1).unwrap().position[2], 1.75);
    let s = a.sample_time(2.8).unwrap();
    near(s.scene.motion(0).unwrap().position[0], 0.0);
    assert_eq!(a.clips()[0].id, "cross");
    near(a.clips()[0].clearance_s.unwrap() as f32, 3.17625);
}

#[test]
fn retime_respects_ramps_other_clips_and_camera_locks() {
    let original = edited(|v| v["timeline"]["clips"][1]["ramp_s"] = json!(0.5)).unwrap();
    let fast = original.retime("drive", 1.2, 1.48).unwrap();
    assert_eq!(fast.base().revision(), 2);
    assert_eq!(original.base().revision(), 1);
    let a = original.sample_time(1.48).unwrap();
    let b = fast.sample_time(1.48).unwrap();
    near(
        a.scene.motion(1).unwrap().position[0],
        b.scene.motion(1).unwrap().position[0],
    );
    near(
        a.scene.motion(1).unwrap().speed_m_s * 1.2,
        b.scene.motion(1).unwrap().speed_m_s,
    );
    let a = compile(CROSSING).unwrap();
    for (name, factor, t, code) in [
        ("gone", 1.2, 1.6, "UNKNOWN_CLIP"),
        ("drive", 0.0, 2.8, "INVALID_FACTOR"),
        ("drive", 1.2, 5.0, "INVALID_ANCHOR"),
        ("wait", 1.2, 2.05, "INVALID_ACTION"),
        ("approach", 1.1, 1.0, "RETIME_CONFLICT"),
        ("drive", 0.6, 1.3, "RETIME_CONFLICT"),
    ] {
        assert_eq!(a.retime(name, factor, t).unwrap_err().code, code);
    }
}

#[test]
fn full_review_detects_a_wall_between_frames_and_distinguishes_occlusion() {
    let a = compile(CROSSING).unwrap();
    let report = a.review().unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.framing["walker"].in_frame_count, 192);
    let z = |i| a.sample_frame(i).unwrap().scene.camera().eye[2];
    let midpoint = (z(24) + z(25)) * 0.5;
    assert!((midpoint - z(24)).abs() > 0.01 && (midpoint - z(25)).abs() > 0.01);
    let blocked = edited(|v| {
        v["objects"].as_array_mut().unwrap().push(json!({
            "kind":"box","id":"panel","center":[0,1.4,midpoint],"size":[4,2.8,0.001]
        }));
    })
    .unwrap();
    let report = blocked.review().unwrap();
    assert!(report.all_landmarks_in_frame);
    let collision = report
        .warnings
        .iter()
        .find(|w| w.code == "CAMERA_INTERSECTION")
        .unwrap();
    assert_eq!(collision.by.as_deref(), Some("panel"));
    assert_eq!(collision.first_frame, 25);
    assert_eq!(collision.affected_frames, 1);
    let hidden = report
        .warnings
        .iter()
        .find(|w| w.code == "POSSIBLE_OCCLUSION")
        .unwrap();
    assert_eq!(hidden.target, "walker");
    assert_eq!(hidden.by.as_deref(), Some("panel"));
    assert!(hidden.affected_frames > 1);
    let missed = edited(|v| v["camera"]["target"] = json!([5.0, 1.0, 6.6])).unwrap();
    let report = missed.review().unwrap();
    assert!(!report.all_landmarks_in_frame);
    assert!(report.warnings.iter().any(|w| w.code == "OUT_OF_FRAME"));
}

#[test]
fn varying_fps_preserves_world_positions_and_gait_at_shared_times() {
    let a = compile(CROSSING).unwrap();
    let b = edited(|v| v["timeline"]["fps"] = json!(60)).unwrap();
    assert_eq!(b.frame_count(), 480);
    for i in 0..96 {
        let old = a.sample_frame(2 * i).unwrap();
        let new = b.sample_frame(5 * i).unwrap();
        assert_eq!(old.time_s, new.time_s);
        assert_eq!(json!(old.scene.motion(0)), json!(new.scene.motion(0)));
        assert_eq!(json!(old.scene.motion(1)), json!(new.scene.motion(1)));
        assert_eq!(json!(old.scene.camera()), json!(new.scene.camera()));
    }
}

#[test]
fn clip_and_output_budgets_precede_any_expensive_work() {
    assert_eq!(
        edited(|v| v["timeline"]["duration_s"] = json!(301))
            .unwrap_err()
            .code,
        "INVALID_DURATION"
    );
    assert_eq!(
        edited(|v| v["timeline"]["fps"] = json!(121))
            .unwrap_err()
            .code,
        "INVALID_FPS"
    );
    assert_eq!(
        edited(|v| {
            v["output"]["width"] = json!(4096);
            v["output"]["height"] = json!(4096);
            v["timeline"]["fps"] = json!(60);
        })
        .unwrap_err()
        .code,
        "EXPORT_LIMIT"
    );
    assert_eq!(
        edited(|v| {
            let clip = v["timeline"]["clips"][0].clone();
            v["timeline"]["clips"] = Value::Array(vec![clip; 4097]);
        })
        .unwrap_err()
        .code,
        "CLIP_LIMIT"
    );
}

#[test]
fn rejects_unrepresentable_rig_and_wheel_scales() {
    let tiny = edited(|v| v["objects"][0]["height"] = json!(1.0e-40)).unwrap_err();
    assert_eq!(tiny.code, "INVALID_HEIGHT");
    let overflow = edited(|v| v["objects"][1]["size"][1] = json!(1.0e-37)).unwrap_err();
    assert_eq!(overflow.code, "INVALID_ACTION");
    assert!(overflow.message.contains("wheel rotation"));
}

#[test]
fn box_motion_and_camera_only_shots_accept_non_default_timing() {
    let a = edited(|v| {
        v["timeline"] =
            json!({"fps":30,"duration_s":2.5,"camera":{"mode":"dolly","distance_m":-1.2}});
    })
    .unwrap();
    assert_eq!(a.frame_count(), 75);
    assert_eq!(a.sample_frame(20).unwrap().scene.motions().count(), 0);
    let a=edited(|v|{
        v["timeline"]=json!({"fps":12,"duration_s":2,"clips":[
            {"id":"shift","target":"mat","action":"move","start_s":0,"end_s":1,"to":[2.0,0.001,3.53]}
        ]});
    }).unwrap();
    let s = a.sample_frame(6).unwrap();
    let motion = s.scene.motions().next().unwrap();
    assert_eq!(motion.id, "mat");
    near(motion.position[0], 1.0);
    near(
        a.sample_frame(23)
            .unwrap()
            .scene
            .motions()
            .next()
            .unwrap()
            .position[0],
        2.0,
    );
    assert!(motion.pose.is_none() && motion.wheel_angle_rad.is_none());
}
