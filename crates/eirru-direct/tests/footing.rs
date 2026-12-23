use eirru_core::Document;
use eirru_direct::{Intent, SlopeMode, Solved, create, edit, solve};
use serde_json::json;

fn plan(prompt: &str) -> (Intent, Solved) {
    let mut p = create(prompt, "hill", 42).unwrap().intent;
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
fn chinese_uphill_return_persists_a_real_ramp_turn_and_descent() {
    let (p, r) = plan(include_str!("../../../examples/language/footing.txt"));
    let slope = p.sequence.unwrap().slope.unwrap();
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
    let (p, r) = plan("一名行人从右往左走下坡3米，坡度12%，固定机位，4秒");
    assert_eq!(r.scene["terrain"]["direction_xz"], json!([-1.0, 0.0]));
    assert!((r.validation["clips"][0]["to"][1].as_f64().unwrap() + 0.36).abs() < 1e-6);
    let mut next = edit(&p, "坡度改为20％").unwrap().intent;
    let revised = solve(&mut next).unwrap();
    assert_eq!(r.scene["camera"], revised.scene["camera"]);
    assert_eq!(r.scene["timeline"], revised.scene["timeline"]);
    assert!((revised.validation["clips"][0]["to"][1].as_f64().unwrap() + 0.6).abs() < 1e-6);
    assert_eq!(
        revised.validation["grounding"]["actor"]["supported_frames"],
        96
    );
    assert_eq!(p.sequence.unwrap().slope.unwrap().grade, -0.12);
}

#[test]
fn a_crest_is_a_continuous_walk_not_a_shortcut_between_endpoints() {
    let (p, r) = plan("人物从左往右先上坡再下坡，走过6米，坡度20%，跟拍6秒");
    assert_eq!(p.sequence.unwrap().slope.unwrap().mode, SlopeMode::Crest);
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 1);
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(&r.scene).unwrap()).unwrap()
    else {
        panic!()
    };
    let middle = a.sample_time(3.).unwrap();
    assert!((middle.scene.motion(0).unwrap().position[1] - 0.54).abs() < 1e-5);
    assert!(a.clips()[0].length_m > 6.1);
    let invalid = create("人物走上坡，坡度65%", "bad", 42).unwrap_err();
    assert_eq!(invalid.code, "INVALID_TERRAIN");
    let mut car = create("一辆汽车从左往右上坡4米", "bad", 42).unwrap().intent;
    assert_eq!(solve(&mut car).unwrap_err().code, "UNSUPPORTED_STORY");
}

#[test]
fn quarter_turns_cross_the_slope_in_actor_space_and_preserve_distance() {
    let example = include_str!("../../../examples/language/footing-turn.txt");
    for (prompt, z) in [
        (example.to_owned(), 1.4),
        (example.replace("右转", "左转"), -1.4),
        (example.replace("从左往右", "从右往左"), -1.4),
    ] {
        let (p, r) = plan(&prompt);
        assert_eq!(p.sequence.unwrap().distance_m, 3.2);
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
    let (p, r) = plan("行人走上坡3米，坡度18%后右转180度再下坡，固定机位");
    let slope = p.sequence.unwrap().slope.unwrap();
    assert_eq!(slope.grade, 0.18);
    assert_eq!(slope.mode, SlopeMode::Return);
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 3);
    let (p, _) = plan("一名行人连续上下坡4米，坡度10度，跟拍");
    let slope = p.sequence.unwrap().slope.unwrap();
    assert_eq!(slope.mode, SlopeMode::Crest);
    assert!((slope.grade - 10_f32.to_radians().tan()).abs() < 1e-6);
    let (p, r) = plan("人物走下坡3米，左转90度横穿坡面2米，固定机位，6秒");
    assert_eq!(p.sequence.unwrap().slope.unwrap().across_m, Some(-2.));
    assert_eq!(r.validation["clips"].as_array().unwrap().len(), 3);
    for s in [
        "行人上坡后右转45度",
        "行人走上坡，右转后左转下坡",
        "行人上坡横穿坡面再下坡",
    ] {
        assert_eq!(create(s, "bad", 42).unwrap_err().code, "UNSUPPORTED_STORY");
    }
}
