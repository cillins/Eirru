use eirru_core::{Animation, Asset, Document, Object, SceneError};
use glam::Vec3;
use serde_json::{Value, json};

fn source() -> Value {
    json!({"schema":"director.animation/0.3","id":"motion","revision":1,"seed":42,
    "objects":[
        {"id":"deck","kind":"box","center":[0,0,2],"size":[4,0.2,4]},
        {"id":"arm","kind":"box","center":[0,0,1],"size":[0.2,0.2,2]},
        {"id":"bulb","kind":"box","center":[0,0,2],"size":[0.25,0.25,0.25],"profile":"sphere","tint":[1,0.3,0.05]}
    ],
    "camera":{"eye":[8,6,12],"target":[0,1,2],"up":[0,1,0],"near":0.05,"far":400,"fov_y_deg":48},
    "output":{"width":320,"height":180,"pass":"clay"},
    "timeline":{"fps":24,"duration_s":2,"transforms":[
        {"target":"bulb","parent":"arm","keys":[{"time_s":0}]},
        {"target":"arm","parent":"deck","pivot":[0,0,0],
         "keys":[{"time_s":0,"at":[0,0,4]},{"time_s":2,"at":[0,0,4],"rotation_deg":[0,90,0]}]},
        {"target":"deck","pivot":[0,0,0],
         "keys":[{"time_s":0},{"time_s":2,"rotation_deg":[-90,0,0]}]}
    ]}})
}
fn parse(data: &Value) -> Result<Box<Animation>, SceneError> {
    match Document::parse(&serde_json::to_vec(data).unwrap())? {
        Document::Animated(a) => Ok(a),
        _ => panic!("expected animation"),
    }
}
fn near(p: Vec3, q: Vec3) {
    assert!(p.distance(q) < 0.0001, "{p:?} != {q:?}")
}
#[test]
fn pivot_and_parent_order_are_stable_across_seeks_and_round_trip() {
    let a = parse(&source()).unwrap();
    let end = a.sample_time(2.).unwrap().scene;
    near(end.objects()[0].origin(), Vec3::Y * 2.);
    near(end.objects()[1].origin(), Vec3::new(1., 4., 0.));
    near(end.objects()[2].origin(), Vec3::new(2., 4., 0.));
    near(end.orientation(1) * Vec3::Z, Vec3::X);
    let first = a.sample_frame(0).unwrap().scene;
    near(first.objects()[2].origin(), Vec3::Z * 6.);
    let expected = a.sample_time(1.).unwrap().scene;
    near(
        expected.objects()[0].origin(),
        Vec3::new(0., 2_f32.sqrt(), 2_f32.sqrt()),
    );
    let again = parse(&json!(a)).unwrap().sample_frame(24).unwrap().scene;
    assert_eq!(json!(again.motion(2)), json!(expected.motion(2)));
    assert_eq!(again.light_bounds(), end.light_bounds());
    let (min, max) = again.light_bounds().unwrap();
    assert!(min.x <= -2. && max.y >= 4.);
}

#[test]
fn unwrapped_wheel_and_smooth_flight_preserve_the_car_axis() {
    let mut d = source();
    d["objects"][0] =
        json!({"kind":"car","id":"car","ground":[0,0,0],"forward":[0,0,1],"size":[2,1.5,4.4]});
    d["timeline"]["transforms"] = json!([
        {"target":"car","keys":[{"time_s":0,"interpolation":"smooth"},{"time_s":2,"at":[8,2,4],"rotation_deg":[-30,90,20]}]},
        {"target":"bulb","keys":[{"time_s":0},{"time_s":2,"rotation_deg":[720,0,0]}]}
    ]);
    let a = parse(&d).unwrap();
    let s = a.sample_frame(6).unwrap().scene;
    near(s.orientation(2) * Vec3::Y, Vec3::Z);
    near(
        a.sample_time(0.5).unwrap().scene.objects()[0].origin(),
        Vec3::new(1.25, 0.3125, 0.625),
    );
    let end = a.sample_time(2.).unwrap().scene;
    let m = end.motion(0).unwrap();
    near(
        m.forward.unwrap().into(),
        Vec3::new(30_f32.to_radians().cos(), 0.5, 0.),
    );
    near(end.orientation(0) * Vec3::Z, m.forward.unwrap().into());
    assert!((m.travel_m - 84_f32.sqrt()).abs() < 0.001);
    assert!(m.wheel_angle_rad.is_some_and(|r| r > 20.));
    assert_eq!(m.speed_m_s, 0.);
}

#[test]
fn rotated_asset_bounds_anchors_and_scaled_children_agree() {
    let mut d = source();
    let asset = json!({"schema":"eirru.asset/1","id":"fork","label":"Fork","version":1,
        "anchors":{"tip":{"position":[0,0,2]}},
        "parts":[{"id":"axle","center":[0,0,2],"size":[1,4,1],"rotation_deg":[0,0,90],"profile":"cylinder"},
                 {"id":"end","center":[0,0,1],"size":[0.5,0.5,0.5]}]});
    let definition = Asset::parse(&serde_json::to_vec(&asset).unwrap()).unwrap();
    near(definition.bounds().size_m.into(), Vec3::new(4., 1., 1.75));
    d["instances"] = json!([{"id":"fork","asset":asset,"at":[0,0,0],"scale":2}]);
    d["timeline"]["transforms"] = json!([
        {"target":"fork","keys":[{"time_s":0,"at":[3,4,5],"rotation_deg":[-90,0,0],"scale":1.5,"visible":false},
         {"time_s":1,"at":[3,4,5],"rotation_deg":[-90,0,0],"scale":1.5}]},
        {"target":"bulb","parent":"fork","keys":[{"time_s":0}]}]);
    let a = parse(&d).unwrap();
    let hidden = a.sample_time(0.999).unwrap().scene;
    for i in [2, 3, 4] {
        assert!(!hidden.visible(i));
    }
    let s = a.sample_frame(24).unwrap().scene;
    let tip = Vec3::new(3., 10., 5.);
    near(s.objects()[2].origin(), tip);
    near(s.objects()[3].origin(), tip);
    near(s.instances()[0].anchors()["tip"].position.into(), tip);
    near(s.orientation(3) * Vec3::Y, -Vec3::X);
    assert!(s.visible(2) && s.visible(4));
    assert_eq!(s.motion(4).unwrap().id, "fork");
    let Object::Box { size, .. } = s.objects()[3] else {
        panic!()
    };
    near(size.into(), Vec3::new(3., 12., 3.));
}

#[test]
fn camera_cut_never_travels_through_an_intervening_wall() {
    let mut d = source();
    d["objects"] = json!([{"id":"wall","kind":"box","center":[0,1,0],"size":[0.1,5,5]}]);
    d["timeline"]["transforms"] = json!([]);
    d["timeline"]["camera"] = json!({"mode":"keyframes","keys":[
        {"time_s":0,"eye":[-5,1,0],"target":[0,1,0],"fov_y_deg":60},
        {"time_s":1,"eye":[5,1,0],"target":[0,1,0],"cut":true,"fov_y_deg":40},
        {"time_s":2,"eye":[9,3,0],"target":[0,1,0],"fov_y_deg":30}
    ]});
    let a = parse(&d).unwrap();
    assert_eq!(a.camera_cuts().collect::<Vec<_>>(), vec![1.]);
    assert_eq!(a.sample_time(0.9999).unwrap().scene.camera().eye[0], -5.);
    let b = a.sample_time(1.5).unwrap().scene;
    assert_eq!(b.camera().eye, [7., 2., 0.]);
    assert_eq!(b.camera().fov_y_deg, 35.);
    assert!(a.review().unwrap().warnings.is_empty());
    d["timeline"]["camera"]["keys"][1]["cut"] = json!(false);
    assert_eq!(parse(&d).unwrap_err().code, "INVALID_CAMERA");
}

#[test]
fn spinning_wheel_does_not_report_a_distant_camera_as_a_hit() {
    let mut d = source();
    d["objects"] = json!([{"id":"wheel","kind":"box","center":[0,0,0],"size":[1,1,1]}]);
    d["camera"]["eye"] = json!([0, 0, -7]);
    d["timeline"]["transforms"] = json!([{"target":"wheel","keys":[
        {"time_s":0},{"time_s":2,"rotation_deg":[8640,0,0]}]}]);
    assert!(parse(&d).unwrap().review().unwrap().warnings.is_empty());
    d["camera"]["eye"] = json!([0, 0, -0.21]);
    assert_eq!(
        parse(&d).unwrap().review().unwrap().warnings[0].affected_frames,
        48
    );
}

#[test]
fn instantaneous_parent_step_is_not_a_continuous_sweep() {
    let mut d = source();
    d["camera"]["eye"] = json!([0, 0, 1]);
    d["timeline"]["transforms"][2]["keys"] = json!([
        {"time_s":0,"at":[-9,0,0],"interpolation":"step"},{"time_s":1,"at":[9,0,0]}]);
    let a = parse(&d).unwrap();
    assert!(a.review().unwrap().warnings.is_empty());
    assert_eq!(
        a.sample_time(1.).unwrap().scene.motion(0).unwrap().travel_m,
        0.
    );
    d["timeline"]["transforms"][2]["keys"][0]["interpolation"] = json!("linear");
    assert!(
        parse(&d)
            .unwrap()
            .review()
            .unwrap()
            .warnings
            .iter()
            .any(|w| w.code == "CAMERA_INTERSECTION")
    );
}

#[test]
fn bad_hierarchies_and_malformed_keys_return_field_paths() {
    for (field, value, code) in [
        (
            "/timeline/transforms/1/target",
            json!("missing"),
            "UNKNOWN_TARGET",
        ),
        (
            "/timeline/transforms/2/parent",
            json!("bulb"),
            "INVALID_TRANSFORM",
        ),
        (
            "/timeline/transforms/2/parent",
            json!("missing"),
            "INVALID_TRANSFORM",
        ),
        (
            "/timeline/transforms/0/target",
            json!("arm"),
            "TIME_CONFLICT",
        ),
        ("/timeline/transforms/1/keys", json!([]), "EMPTY_TRACK"),
        (
            "/timeline/transforms/1/keys/1/time_s",
            json!(0),
            "INVALID_TIME",
        ),
        (
            "/timeline/transforms/1/keys/1/time_s",
            json!(2.1),
            "INVALID_TIME",
        ),
        (
            "/timeline/transforms/1/keys/0/scale",
            json!(0),
            "INVALID_TRANSFORM",
        ),
        ("/objects/2/tint", json!([1, -1, 0]), "INVALID_TINT"),
        (
            "/timeline/clips",
            json!([{"id":"move","target":"deck","action":"move","start_s":0,"end_s":2,"to":[1,0,2]}]),
            "TIME_CONFLICT",
        ),
        (
            "/timeline/camera",
            json!({"mode":"keyframes","keys":[]}),
            "EMPTY_TRACK",
        ),
        (
            "/timeline/camera",
            json!({"mode":"keyframes","keys":[{"time_s":0,"eye":[1,1,1],"target":[1,1,1]}]}),
            "INVALID_CAMERA",
        ),
        (
            "/schema",
            json!("director.animation/0.2"),
            "UNEXPECTED_FIELD",
        ),
    ] {
        let mut d = source();
        let (where_, key) = field.rsplit_once('/').unwrap();
        d.pointer_mut(where_).unwrap()[key] = value;
        let error = parse(&d).unwrap_err();
        assert_eq!(error.code, code, "{field} returned {error}");
        assert!(!error.path.is_empty());
    }
}

#[test]
fn optional_subframe_keys_and_discrete_frame_boundaries_are_distinct() {
    let mut d = source();
    // This value can arise from a decimal round trip just after frame five.
    let aligned = 0.20833333333333337_f64;
    let after = aligned + 0.0001;
    d["timeline"]["transforms"] = json!([
        {"target":"bulb","keys":[{"time_s":0,"visible":false},
          {"time_s":aligned},{"time_s":after,"visible":false}]}
    ]);
    d["timeline"]["camera"] = json!({"mode":"keyframes","keys":[
        {"time_s":0,"eye":[-5,1,0],"target":[0,1,0]},
        {"time_s":aligned,"eye":[5,1,0],"target":[0,1,0],"cut":true}
    ]});
    let a = parse(&d).unwrap();
    let shot = a.sample_frame(5).unwrap().scene;
    assert!(shot.visible(2));
    assert_eq!(shot.camera().eye[0], 5.);
    assert_eq!(a.camera_cuts().next(), Some(5. / 24.));
    assert!(!a.sample_time(0.2083).unwrap().scene.visible(2));
    assert!(!a.sample_time(0.2085).unwrap().scene.visible(2));
}

#[test]
fn invalid_composed_scale_between_frames_is_rejected_when_sampled() {
    let mut d = source();
    let keys = json!([{"time_s":0},{"time_s":0.01,"scale":1e25},{"time_s":0.02}]);
    d["timeline"]["transforms"] = json!([
        {"target":"arm","keys":keys},
        {"target":"bulb","parent":"arm","keys":keys}
    ]);
    let a = parse(&d).unwrap();
    let err = a.sample_time(0.01).unwrap_err();
    assert_eq!(err.code, "INVALID_TRANSFORM");
    assert_eq!(err.path, "timeline.transforms[1].keys");
    assert!(a.sample_frame(1).unwrap().scene.visible(2));
}

#[test]
fn follow_uses_the_transformed_first_pose_as_its_reference_point() {
    let mut d = source();
    d["timeline"]["transforms"] = json!([
        {"target":"arm","parent":"deck","keys":[{"time_s":0}]},
        {"target":"deck","keys":[{"time_s":0,"at":[8,0,0]},
         {"time_s":2,"at":[9,0,0],"rotation_deg":[0,90,0]}]}
    ]);
    d["timeline"]["camera"] = json!({"mode":"follow","subject":"arm"});
    let a = parse(&d).unwrap();
    let start = a.sample_frame(0).unwrap().scene;
    near(start.camera().eye.into(), Vec3::new(8., 6., 12.));
    let end = a.sample_time(2.).unwrap().scene;
    near(end.camera().eye.into(), Vec3::new(10., 6., 11.));
    near(end.camera().target.into(), Vec3::new(2., 1., 1.));
}

fn timed_cut(fps: u32, time_s: f64, start: u32, step: bool) -> Value {
    let mut d = source();
    d["timeline"] = json!({
        "fps":fps,"duration_s":4,
        "camera":{"mode":"keyframes","keys":[
            {"time_s":0, "eye":[-5,1,0], "target":[0,1,0],
                "interpolation":if step {"step"} else {"linear"}},
            {"time_s":time_s, "eye":[5,1,0], "target":[0,1,0], "cut":!step}
        ]},
        "transforms":[{"target":"bulb","keys":[
            {"time_s":0,"visible":false},{"time_s":time_s,"visible":true}
        ]}],
        "shots":[{"start_frame":0,"intent":"left"},
                 {"start_frame":start,"intent":"right","events":[{"frame":start,"text":"on"}]}]
    });
    d
}

#[test]
fn decimal_cuts_share_the_camera_clock_with_shot_cues_and_visibility() {
    for (fps, start, authored) in [
        (24, 82, 3.4166667), // NIMBUS
        (24, 82, 3.416667),
        (24, 5, 0.208333),
        (30, 1, 0.0333333),
        (60, 7, 0.116667),
        (120, 2, 0.0166667),
    ] {
        for step in [false, true] {
            let a = parse(&timed_cut(fps, authored, start, step)).unwrap();
            let exact = f64::from(start) / f64::from(fps);
            for b in [&a, &parse(&json!(a)).unwrap()] {
                assert_eq!(b.camera_cuts().collect::<Vec<_>>(), [exact]);
                let sampled = b.sample_time(authored).unwrap();
                assert_eq!(sampled.time_s, exact);
                assert_eq!(sampled.scene.camera().eye[0], 5.);
                assert_eq!(b.shots()[0].end_frame, start);
                assert_eq!(b.shots()[1].start_frame, start);
                assert_eq!(b.shots()[1].cue.unwrap().events[0].frame, start);
                for (frame, x) in [(start - 1, -5.), (start, 5.)] {
                    let scene = b.sample_frame(frame).unwrap().scene;
                    assert_eq!(scene.camera().eye[0], x);
                    assert_eq!(scene.visible(2), frame == start);
                }
            }
        }
    }
}

#[test]
fn intentional_subframe_cuts_and_invalid_timestamps_still_obey_strict_order() {
    let t = 82. / 24. + 0.00001;
    let a = parse(&timed_cut(24, t, 83, false)).unwrap();
    assert_eq!(a.camera_cuts().next(), Some(t));
    assert_eq!(a.frame_camera(82).unwrap().eye[0], -5.);
    assert_eq!(a.frame_camera(83).unwrap().eye[0], 5.);
    let err = parse(&timed_cut(24, t, 82, false)).unwrap_err();
    assert_eq!(err.code, "INVALID_SHOT");
    assert_eq!(err.path, "timeline.shots[1].start_frame");
    assert!(err.message.contains("83"));
    for bad in [-0.0000001, 4.0001] {
        let mut d = timed_cut(24, 1., 24, false);
        d["timeline"]["camera"]["keys"][if bad < 0. { 0 } else { 1 }]["time_s"] = json!(bad);
        assert_eq!(parse(&d).unwrap_err().code, "INVALID_TIME");
    }
    let mut duplicate = timed_cut(24, 3.4166667, 82, false);
    duplicate["timeline"]["camera"]["keys"][0]["time_s"] = json!(82. / 24.);
    assert_eq!(parse(&duplicate).unwrap_err().code, "INVALID_TIME");
}

#[test]
fn a_rounded_duration_keeps_its_clip_endpoint_but_does_not_admit_non_frame_durations() {
    let mut d = timed_cut(24, 0.208333, 5, false);
    d["timeline"]["duration_s"] = json!(3.416667);
    d["timeline"]["clips"] = json!([{
        "id":"move","target":"arm","action":"move","start_s":0,"end_s":3.416667,"to":[1,0,0]
    }]);
    let a = parse(&d).unwrap();
    assert_eq!(a.frame_count(), 82);
    assert_eq!(a.duration_s(), 82. / 24.);
    assert_eq!(a.clips()[0].end_s, a.duration_s());
    assert_eq!(a.sample_time(3.416667).unwrap().time_s, a.duration_s());
    assert!(a.sample_frame(82).is_err());
    d["timeline"]["duration_s"] = json!(3.4167);
    assert_eq!(parse(&d).unwrap_err().code, "INVALID_DURATION");
}
