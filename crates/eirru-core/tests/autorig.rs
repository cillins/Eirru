//! Exercise the native solver without the SDK or a graphics adapter.
use eirru_core::{Animation, Bone, Document, RigSample, SceneError};
use glam::Vec3;
use serde_json::{Value, json};

fn scene(car: bool, human: bool) -> Value {
    let mut anchors = if car {
        json!({"front_left":[-0.8,0.35,-1.4],"front_right":[0.8,0.35,-1.4],
               "rear_left":[-0.8,0.35,1.4],"rear_right":[0.8,0.35,1.4],
               "steering":[-0.42,1.029,-0.423]})
    } else {
        json!({"front_wheel":[0,0.34,-0.74],"rear_wheel":[0,0.34,0.74],
               "steering":[0,1.073,-0.412]})
    };
    let mut roles: Vec<_> = anchors.as_object().unwrap().keys().cloned().collect();
    if human {
        let extra = if car {
            json!({"seat":[-0.418,0.645,0.129],"grip_l":[-0.6,1.07,-0.434],
                   "grip_r":[-0.24,1.07,-0.434],"foot_l":[-0.58,0.317,-0.57],"foot_r":[-0.25,0.317,-0.57]})
        } else {
            json!({"seat":[0,0.968,0.28],"grip_l":[-0.319,1.073,-0.412],
                   "grip_r":[0.319,1.073,-0.412],"foot_l":[-0.27,0.482,0.241],"foot_r":[0.27,0.482,0.241]})
        };
        anchors
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        roles.extend(["pelvis", "torso", "head"].map(String::from));
        for side in ["l", "r"] {
            for role in ["upper_arm", "forearm", "palm", "thigh", "shin", "boot"] {
                roles.push(format!("{role}_{side}"));
            }
        }
    }
    for p in anchors.as_object_mut().unwrap().values_mut() {
        *p = json!({"position":p});
    }
    let mut instances = Vec::new();
    let mut bones = json!({});
    for name in std::iter::once("vehicle").chain(roles.iter().map(String::as_str)) {
        let mut asset = json!({"schema":"eirru.asset/1","id":name,"label":name,"version":1,
            "parts":[{"id":"mesh","center":[0,0,0],"size":[0.15,0.15,0.15]}]});
        if name == "vehicle" {
            asset["anchors"] = anchors.clone()
        } else {
            bones[name] = json!(name)
        }
        instances.push(json!({"id":name,"asset":asset,"at":[0,0,0]}));
    }
    let mut d = json!({"schema":"director.animation/0.3","id":"autorig","revision":1,"seed":11,
        "objects":[{"id":"prop","kind":"box","center":[0,0,0],"size":[0.05,0.05,0.05]}],
        "instances":instances,
        "camera":{"eye":[10,5,7],"target":[0,1,-5],"up":[0,1,0],"near":0.03,"far":150,"fov_y_deg":52},
        "output":{"width":320,"height":180,"pass":"clay"},
        "timeline":{"fps":24,"duration_s":2,"rigs":[{"target":"vehicle",
            "kind":if car {"car"} else {"motorcycle"},"bones":bones,
            "path":[{"time_s":0,"at":[0,0,0]},{"time_s":2,"at":[0,0,-20]}]}]}});
    if human {
        d["timeline"]["rigs"][0]["height_m"] = json!(1.8)
    }
    d
}

fn parse(d: &Value) -> Result<Box<Animation>, SceneError> {
    match Document::parse(&serde_json::to_vec(d).unwrap())? {
        Document::Animated(a) => Ok(a),
        _ => panic!("expected animation"),
    }
}
fn near(p: [f32; 3], q: [f32; 3]) {
    assert!(Vec3::from(p).distance(q.into()) < 0.0001, "{p:?} != {q:?}");
}
fn check_limbs(rig: &RigSample) {
    use Bone::*;
    let r = rig.rider.as_ref().unwrap();
    let j = &rig.joints;
    for (idx, [a, b, c, d, e, f]) in [
        [UpperArmL, ForearmL, PalmL, ThighL, ShinL, BootL],
        [UpperArmR, ForearmR, PalmR, ThighR, ShinR, BootR],
    ]
    .into_iter()
    .enumerate()
    {
        for ([x, y, z], lengths) in [([a, b, c], r.arm_lengths_m), ([d, e, f], r.leg_lengths_m)] {
            for ((s, t), l) in [(x, y), (y, z)].into_iter().zip(lengths) {
                assert!((Vec3::from(j[&s]).distance(j[&t].into()) - l).abs() < 0.0001);
            }
        }
        if r.grip_weight[idx] == 1. && r.hand_error_m[idx] < 0.0001 {
            near(j[&c], r.grip_targets[idx]);
        }
        near(j[&f], r.foot_targets[idx]);
    }
}

#[test]
fn seated_gesture_regrips_and_props_follow_the_wrist_across_seeks() {
    let mut d = scene(false, true);
    d["timeline"]["rigs"][0]["controls"] = json!([{"time_s":0},{"time_s":1,"look_deg":-85,
        "right_hand":{"at":[0.43,1.20,0.25],"rotation_deg":[-30,-80,0]}},{"time_s":2}]);
    d["timeline"]["transforms"] =
        json!([{"target":"prop","parent":"palm_r","keys":[{"time_s":0}]}]);
    let a = parse(&d).unwrap();
    let end = a.sample_time(2.).unwrap();
    assert_eq!(end.rigs[0].rider.as_ref().unwrap().grip_weight, [1., 1.]);
    let middle = a.sample_frame(24).unwrap();
    let r = &middle.rigs[0];
    assert_eq!(r.rider.as_ref().unwrap().grip_weight, [1., 0.]);
    near(r.joints[&Bone::PalmR], [0.43, 1.2, -9.75]);
    for t in [1.999, 0., 0.333, 1.68, 0.5, 1., 2.] {
        let sample = a.sample_time(t).unwrap();
        let rig = &sample.rigs[0];
        check_limbs(rig);
        assert!(
            rig.rider
                .as_ref()
                .unwrap()
                .hand_error_m
                .iter()
                .all(|&d| d < 0.0001)
        );
        near(
            sample.scene.objects()[0].origin().to_array(),
            rig.joints[&Bone::PalmR],
        );
    }
    let copy = parse(&json!(&a)).unwrap();
    assert_eq!(
        json!(copy.sample_time(1.).unwrap().rigs),
        json!(middle.rigs)
    );
    assert_eq!(json!(a.sample_frame(24).unwrap().rigs), json!(middle.rigs));
}

#[test]
fn cornering_loads_a_bike_and_car_in_opposite_directions() {
    for car in [false, true] {
        let mut d = scene(car, true);
        d["timeline"]["rigs"][0]["path"] = json!(
            (0..=8)
                .map(|i| {
                    let t = i as f32 / 4.;
                    json!({"time_s":t,"at":[-2.*t*t,0.,-10.*t]})
                })
                .collect::<Vec<_>>()
        );
        let a = parse(&d).unwrap();
        let sample = a.sample_time(1.).unwrap();
        let r = &sample.rigs[0];
        assert!(r.steer_deg > 1.);
        assert!(if car {
            r.bank_deg < -0.3
        } else {
            r.bank_deg > 5.
        });
        for w in &r.wheels {
            assert!(w.contact.unwrap()[1].abs() < 0.00001);
            assert!(w.spin_rad < -20.);
            if car {
                assert!((r.joints[&w.bone][1] - w.radius_m).abs() < 0.00001);
            }
        }
        if car {
            let [left, right, rl, rr] = r.wheels.as_slice() else {
                panic!()
            };
            assert!(left.steer_deg > right.steer_deg && right.steer_deg > 0.);
            assert!(rl.spin_rad.abs() < rr.spin_rad.abs());
        }
        for frame in 0..a.frame_count() {
            let sample = a.sample_frame(frame).unwrap();
            let rig = &sample.rigs[0];
            check_limbs(rig);
            assert!(
                rig.rider
                    .as_ref()
                    .unwrap()
                    .hand_error_m
                    .iter()
                    .all(|&v| v < 0.0001)
            );
        }
    }
}

#[test]
fn takeoff_coasts_on_the_physical_clock_and_landing_settles() {
    let mut d = scene(false, true);
    d["timeline"]["rigs"][0]["path"] = json!([
        {"time_s":0,"motion_s":0,"at":[0,0,0],"pitch_deg":0},
        {"time_s":0.5,"motion_s":0.5,"at":[0,0,-5],"pitch_deg":0,"airborne":true},
        {"time_s":1,"motion_s":0.6,"at":[0,0.4,-6],"pitch_deg":0,"airborne":true},
        {"time_s":1.5,"motion_s":0.7,"at":[0,0,-7],"pitch_deg":0},
        {"time_s":2,"motion_s":1.2,"at":[0,0,-12],"pitch_deg":0}
    ]);
    let a = parse(&d).unwrap();
    let get = |t| a.sample_time(t).unwrap().rigs.remove(0);
    let start = get(0.5);
    let mid = get(1.);
    let end = get(1.5);
    assert!(mid.airborne && mid.compression_m < 0.);
    assert!(mid.wheels.iter().all(|w| w.contact.is_none()));
    assert!((mid.speed_m_s - 10.).abs() < 0.1);
    let spin = |r: &RigSample| r.wheels[0].spin_rad;
    let rate = (spin(&start) - spin(&get(11. / 24.))) * 24.;
    assert!((spin(&mid) - spin(&start) - rate * 0.1).abs() < 1e-5);
    // Contact returns first. The sprung mass takes a few hundredths of
    // a physical second to settle onto the suspension.
    assert!(!end.airborne);
    let landing = get(1.5 + 1. / 24.);
    assert!(landing.compression_m > 0.01 && landing.suspension_pitch_deg < -0.5);
    assert!(end.wheels.iter().all(|w| w.contact.is_some()));
    assert!(get(2.).compression_m.abs() < 0.002);
    check_limbs(&mid);
    check_limbs(&end);
}

#[test]
fn brake_and_stop_keep_the_axles_on_the_grade_without_a_driver() {
    let mut d = scene(true, false);
    d["timeline"]["rigs"][0]["path"] = json!([
        {"time_s":0,"at":[0,0,0]},{"time_s":0.75,"at":[0,1.5,-7.5]},
        {"time_s":1.25,"at":[0,2,-10]},{"time_s":2,"at":[0,2,-10]}]);
    let a = parse(&d).unwrap();
    let get = |t| a.sample_time(t).unwrap().rigs.remove(0);
    let r = get(1.);
    assert!(r.suspension_pitch_deg < -0.5);
    assert!(r.rider.is_none());
    for w in &r.wheels {
        let [_, y, z] = w.contact.unwrap();
        assert!((y + 0.2 * z).abs() < 0.0001);
    }
    let end = get(2.);
    assert_eq!(end.joints.len(), 6);
    assert_eq!(end.speed_m_s, 0.);
    assert_eq!(get(1.5).wheels[0].spin_rad, end.wheels[0].spin_rad);
    assert!((end.wheels[0].spin_rad + 10f64.hypot(2.) / 0.35).abs() < 1e-4);
}

#[test]
fn unreachable_targets_report_residuals_without_stretching() {
    let mut d = scene(false, true);
    d["timeline"]["rigs"][0]["controls"] = json!([{"time_s":0,"left_hand":{"at":[-3,2,0]}}]);
    let a = parse(&d).unwrap();
    let r = a.sample_frame(0).unwrap().rigs.remove(0);
    check_limbs(&r);
    assert!(r.rider.unwrap().hand_error_m[0] > 1.);
    let report = a.review().unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "RIG_HAND_OUT_OF_REACH"
                && w.target == "vehicle"
                && w.affected_frames == 48)
    );
}

#[test]
fn conflicts_and_invalid_rig_input_are_rejected_before_render() {
    let source = scene(false, true);
    for (path, value, code) in [
        ("/timeline/rigs/0/path", json!([]), "EMPTY_TRACK"),
        ("/timeline/rigs/0/path/1/time_s", json!(0), "INVALID_TIME"),
        (
            "/timeline/rigs/0/bones/palm_r",
            json!("palm_l"),
            "INVALID_RIG",
        ),
        (
            "/timeline/rigs/0/bones/head",
            json!("missing"),
            "INVALID_RIG",
        ),
        (
            "/timeline/rigs/0/bones/steering",
            json!("prop"),
            "INVALID_RIG",
        ),
        ("/timeline/rigs/0/kind", json!("car"), "INVALID_RIG"),
        ("/timeline/rigs/0/height_m", json!(0), "INVALID_RIG"),
        ("/instances/0/at", json!([0, 1, 0]), "INVALID_RIG"),
        (
            "/instances/0/asset/anchors/front_wheel/position",
            json!([0, 0, -1]),
            "INVALID_RIG",
        ),
        ("/instances/0/asset/anchors", json!({}), "INVALID_RIG"),
    ] {
        let mut d = source.clone();
        *d.pointer_mut(path).unwrap() = value;
        assert_eq!(parse(&d).unwrap_err().code, code, "{path}");
    }
    for bad in [
        json!({"look_deg":181}),
        json!({"tuck":1.1}),
        json!({"duck":-1.1}),
        json!({"left_hand":{"at":[0,0,0],"weight":-1}}),
    ] {
        let mut d = source.clone();
        d["timeline"]["rigs"][0]["controls"] = json!([bad]);
        d["timeline"]["rigs"][0]["controls"][0]["time_s"] = json!(0);
        assert_eq!(parse(&d).unwrap_err().code, "INVALID_RIG");
    }
    for (key, value) in [("yaw_deg", 1.), ("motion_s", 0.), ("pitch_deg", -90.)] {
        let mut d = source.clone();
        d["timeline"]["rigs"][0]["path"][1][key] = json!(value);
        assert_eq!(parse(&d).unwrap_err().code, "INVALID_RIG");
    }
    let mut d = source.clone();
    d["timeline"]["rigs"][0]["path"][0]["motion_s"] = json!(1);
    d["timeline"]["rigs"][0]["path"][1]["motion_s"] = json!(0.5);
    assert_eq!(parse(&d).unwrap_err().code, "INVALID_RIG");
    let mut d = source;
    d["timeline"]["transforms"] = json!([{"target":"head","keys":[{"time_s":0}]}]);
    assert_eq!(parse(&d).unwrap_err().code, "TIME_CONFLICT");
    let mut d = scene(false, false);
    d["timeline"]["rigs"][0]["controls"] = json!([{"time_s":0}]);
    assert_eq!(parse(&d).unwrap_err().code, "INVALID_RIG");
}

#[test]
fn fork_telescopes_along_the_steering_axis_and_does_not_spin() {
    use Bone::*;
    let mut d = scene(false, false);
    let mut part = d["instances"][1].clone();
    part["id"] = json!("slider");
    d["instances"].as_array_mut().unwrap().push(part);
    d["timeline"]["rigs"][0]["bones"]["front_fork"] = json!("slider");
    d["timeline"]["rigs"][0]["path"] = json!([
        {"time_s":0,"at":[0,0,0]},{"time_s":1,"at":[0,0,-10]},
        {"time_s":1.5,"at":[-0.5,0,-12]},{"time_s":2,"at":[-0.5,0,-12]}]);
    let a = parse(&d).unwrap();
    let get_slot = |id| {
        1 + d["instances"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v["id"] == id)
            .unwrap()
    };
    let slider = get_slot("slider");
    let steering = get_slot("steering");
    let axis = Vec3::new(0., 1.073 - 0.34, 0.74 - 0.412);
    let mut compressed = false;
    for frame in 0..a.frame_count() {
        let sample = a.sample_frame(frame).unwrap();
        let j = &sample.rigs[0].joints;
        near(j[&FrontFork], j[&FrontWheel]);
        let arm = Vec3::from(j[&Steering]) - Vec3::from(j[&FrontFork]);
        let q = sample.scene.orientation(slider);
        assert!(q.dot(sample.scene.orientation(steering)).abs() > 0.99999);
        let error = (q * axis.normalize()).distance(arm.normalize());
        assert!(
            error < 0.0001,
            "frame {frame}, axis error {error}, {q:?} vs {arm:?}"
        );
        compressed |= arm.length() < axis.length() - 0.008;
    }
    assert!(compressed);
}

#[test]
fn directed_bank_preserves_authored_angles_and_remains_seekable() {
    for car in [false, true] {
        let mut d = scene(car, true);
        d["timeline"]["rigs"][0]["path"][0]["bank_deg"] = json!(-12);
        assert!(
            parse(&d).is_err(),
            "explicit bank needs a value at every key"
        );
        for angle in [-91, -90, 90, 91] {
            d["timeline"]["rigs"][0]["path"][1]["bank_deg"] = json!(angle);
            assert!(parse(&d).is_err());
        }
        d["timeline"]["rigs"][0]["path"][1]["bank_deg"] = json!(12);
        let a = parse(&d).unwrap();
        for f in [36, 0, 12, 24, 36] {
            let sample = a.sample_frame(f).unwrap();
            let r = &sample.rigs[0];
            assert!((r.bank_deg - (f as f32 * 0.5 - 12.)).abs() < 1e-4);
            check_limbs(r);
            assert!(
                r.wheels
                    .iter()
                    .all(|wheel| wheel.contact.unwrap()[1].abs() < 1e-5)
            );
        }
    }
}
