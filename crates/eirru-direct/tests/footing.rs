use eirru_core::Document;
use eirru_direct::{Intent, Kind, SlopeMode, Solved, solve};
use serde_json::{Value, json};

fn ramp() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/language/footing.intent.json"
    ))
    .unwrap()
}

fn route(distance: f32, seconds: f64, slope: Value) -> Value {
    let mut v = ramp();
    v["entities"][0]["place"]["offset_m"] = json!([-distance / 2., 0]);
    v["sequence"]["duration_s"] = json!(seconds);
    v["sequence"]["distance_m"] = json!(distance);
    v["sequence"]["slope"] = slope;
    v
}

fn plan(input: Value) -> (Intent, Solved) {
    let mut p = Intent::parse(&serde_json::to_vec(&input).unwrap()).unwrap();
    let result = solve(&mut p).unwrap();
    assert_eq!(result.validation["all_landmarks_in_frame"], true);
    assert_eq!(result.validation["warnings"], json!([]));
    let checked = &result.validation["grounding"]["actor"];
    assert_eq!(
        checked["supported_frames"],
        result.validation["frame_count"]
    );
    assert!(checked["max_locked_drift_mm"].as_f64().unwrap() < 0.05);
    assert!(checked["max_support_error_mm"].as_f64().unwrap() < 0.002);
    assert_eq!(result.scene["objects"].as_array().unwrap().len(), 1);
    assert!(result.scene["terrain"].get("markers_m").is_none());
    (p, result)
}

#[test]
fn structured_uphill_return_persists_a_real_ramp_turn_and_descent() {
    let (p, r) = plan(ramp());
    let slope = p.sequence.as_ref().unwrap().slope.unwrap();
    assert_eq!(slope.mode, SlopeMode::Return);
    assert_eq!(slope.grade, 0.18);
    let clips = &r.validation["clips"];
    assert_eq!(clips[1]["action"], "turn");
    assert_eq!(clips[0]["from"], clips[2]["to"]);
    assert_eq!(clips[0]["to"], clips[1]["from"]);
    assert_eq!(clips[1]["from"], clips[2]["from"]);
    assert!((clips[1]["from"][1].as_f64().unwrap() - 0.576).abs() < 1e-6);
    assert_eq!(r.validation["frame_count"], 192);
}

#[test]
fn downhill_grade_edits_keep_the_shot_and_travel_direction() {
    let mut v = route(3., 4., json!({"grade":-0.12}));
    v["sequence"]["right_to_left"] = json!(true);
    v["entities"][0]["place"]["offset_m"] = json!([1.5, 0]);
    v["entities"][0]["facing"] = json!("left");
    let (p, r) = plan(v);
    assert_eq!(r.scene["terrain"]["direction_xz"], json!([-1.0, 0.0]));
    assert!((r.validation["clips"][0]["to"][1].as_f64().unwrap() + 0.36).abs() < 1e-6);
    let mut next = p.clone();
    next.sequence
        .as_mut()
        .unwrap()
        .slope
        .as_mut()
        .unwrap()
        .grade = -0.2;
    let revised = solve(&mut next).unwrap();
    assert_eq!(r.scene["camera"], revised.scene["camera"]);
    assert_eq!(r.scene["timeline"], revised.scene["timeline"]);
    assert!((revised.validation["clips"][0]["to"][1].as_f64().unwrap() + 0.6).abs() < 1e-6);
    assert_eq!(
        revised.validation["grounding"]["actor"]["supported_frames"],
        96
    );
    assert_eq!(p.sequence.as_ref().unwrap().slope.unwrap().grade, -0.12);
}

#[test]
fn a_crest_is_a_continuous_walk_not_a_shortcut_between_endpoints() {
    let mut v = route(6., 6., json!({"grade":0.2,"mode":"crest"}));
    v["shot"]["movement"] = json!("follow");
    let (p, r) = plan(v);
    assert_eq!(
        p.sequence.as_ref().unwrap().slope.unwrap().mode,
        SlopeMode::Crest
    );
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 1);
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(&r.scene).unwrap()).unwrap()
    else {
        panic!()
    };
    let middle = a.sample_time(3.).unwrap();
    assert!((middle.scene.motion(0).unwrap().position[1] - 0.54).abs() < 1e-5);
    assert!(a.clips()[0].length_m > 6.1);
    let mut invalid = p.clone();
    invalid
        .sequence
        .as_mut()
        .unwrap()
        .slope
        .as_mut()
        .unwrap()
        .grade = 0.65;
    assert_eq!(solve(&mut invalid).unwrap_err().code, "INVALID_TERRAIN");
    let mut car = p;
    car.entities[0].kind = Kind::Car;
    assert_eq!(solve(&mut car).unwrap_err().code, "UNSUPPORTED_STORY");
}

#[test]
fn quarter_turns_cross_the_slope_in_actor_space_and_preserve_distance() {
    let example: Value = serde_json::from_str(include_str!(
        "../../../examples/language/footing-turn.intent.json"
    ))
    .unwrap();
    for (across, reverse, z) in [(1.4, false, 1.4), (-1.4, false, -1.4), (1.4, true, -1.4)] {
        let mut v = example.clone();
        v["sequence"]["slope"]["across_m"] = json!(across);
        v["sequence"]["right_to_left"] = json!(reverse);
        if reverse {
            v["entities"][0]["place"]["offset_m"] = json!([1.6, 0]);
            v["entities"][0]["facing"] = json!("left");
        }
        let (p, r) = plan(v);
        assert_eq!(p.sequence.as_ref().unwrap().distance_m, 3.2);
        let c = r.validation["clips"].as_array().unwrap();
        assert_eq!(c.len(), 5);
        assert_eq!(c[1]["action"], "turn");
        assert_eq!(c[3]["action"], "turn");
        assert_eq!(c[2]["from"][1], c[2]["to"][1]);
        assert_eq!(c[0]["from"][1], c[4]["to"][1]);
        let delta = c[2]["to"][2].as_f64().unwrap() - c[2]["from"][2].as_f64().unwrap();
        assert!((delta - z).abs() < 1e-5);
        assert_eq!(r.validation["frame_count"], 240);
    }
}

#[test]
fn slope_and_turn_angles_are_distinct_and_unavailable_turns_are_rejected() {
    let (p, r) = plan(route(3., 8., json!({"grade":0.18,"mode":"return"})));
    let slope = p.sequence.as_ref().unwrap().slope.unwrap();
    assert_eq!(slope.grade, 0.18);
    assert_eq!(slope.mode, SlopeMode::Return);
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 3);
    let (p, _) = plan(route(
        4.,
        8.,
        json!({"grade":10_f32.to_radians().tan(),"mode":"crest"}),
    ));
    let slope = p.sequence.as_ref().unwrap().slope.unwrap();
    assert_eq!(slope.mode, SlopeMode::Crest);
    assert!((slope.grade - 10_f32.to_radians().tan()).abs() < 1e-6);
    let (p, r) = plan(route(3., 6., json!({"grade":-0.18,"across_m":-2.})));
    assert_eq!(
        p.sequence.as_ref().unwrap().slope.unwrap().across_m,
        Some(-2.)
    );
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 3);
    for (mode, across) in [
        (SlopeMode::Crest, 1.4),
        (SlopeMode::Straight, 0.),
        (SlopeMode::Return, 81.),
    ] {
        let mut invalid = p.clone();
        let slope = invalid.sequence.as_mut().unwrap().slope.as_mut().unwrap();
        slope.mode = mode;
        slope.across_m = Some(across);
        assert_eq!(solve(&mut invalid).unwrap_err().code, "INVALID_TERRAIN");
    }
}
