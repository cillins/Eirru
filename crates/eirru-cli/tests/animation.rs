//! Animation inputs, selectors and failure paths that must work without a GPU.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const CROSSING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/crossing.json");
const STILL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/doorway.json");

fn cli(args: &[&str], exit: i32) -> Value {
    let receipt = Command::new(env!("CARGO_BIN_EXE_director"))
        .args(args)
        .arg("--json")
        .env("WGPU_BACKEND", "webgpu")
        .output()
        .unwrap();
    let text = String::from_utf8(receipt.stdout).unwrap();
    assert_eq!(receipt.status.code(), Some(exit), "{text}");
    assert_eq!(text.lines().count(), 1);
    let data: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(data["op"], args[0]);
    assert_eq!(data["ok"], exit == 0);
    data[if exit == 0 { "result" } else { "error" }].clone()
}

#[test]
fn cpu_sample_receipts_distinguish_frames_from_continuous_time() {
    let shot = cli(&["validate", CROSSING, "--all-frames"], 0);
    assert_eq!(shot["review"]["frame_count"], 192);
    assert_eq!(shot["review"]["warnings"], json!([]));
    assert_eq!(shot["review"]["framing"]["walker"]["in_frame_count"], 192);
    assert_eq!(shot["timeline"]["frame_count"], 192);
    assert_eq!(shot["sample"]["frame"], 0);
    assert_eq!(
        cli(&["validate", CROSSING, "--frame", "191"], 0)["sample"]["time_s"],
        json!(191.0 / 24.0)
    );
    let end = cli(&["validate", CROSSING, "--time", "8"], 0);
    assert_eq!(end["sample"]["frame"], Value::Null);
    let z = end["sample"]["motions"][0]["position"][2].as_f64().unwrap();
    assert!((z + 6.3).abs() < 1e-5);
    let car = &end["sample"]["motions"][1]["screen_center_px"];
    assert!(car.is_null() || car[0].as_f64().unwrap() > 1280.0);
    let middle = cli(&["validate", CROSSING, "--time", "2.8"], 0);
    assert_eq!(middle["sample"]["motions"][1]["position"][0], 0.0);
}

#[test]
fn invalid_selection_or_output_does_not_open_a_device_or_overwrite_a_shot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    let mark = dir.path().join("manifest.json");
    fs::write(&mark, b"previous").unwrap();
    for (args, code) in [
        (
            vec!["validate", CROSSING, "--frame", "192"],
            "FRAME_OUT_OF_RANGE",
        ),
        (
            vec!["validate", CROSSING, "--time", "-1"],
            "TIME_OUT_OF_RANGE",
        ),
        (
            vec!["validate", CROSSING, "--time", "NaN"],
            "TIME_OUT_OF_RANGE",
        ),
        (
            vec!["validate", CROSSING, "--frame", "2", "--time", "0.3"],
            "INVALID_ARGUMENTS",
        ),
        (
            vec!["render", STILL, "--out", path, "--frame", "0"],
            "ANIMATION_REQUIRED",
        ),
        (vec!["animate", STILL, "--out", path], "ANIMATION_REQUIRED"),
        (vec!["animate", CROSSING, "--out", path], "OUTPUT_CONFLICT"),
        (
            vec![
                "animate",
                CROSSING,
                "--out",
                path,
                "--frames-only",
                "--keep-frames",
            ],
            "INVALID_ARGUMENTS",
        ),
    ] {
        assert_eq!(cli(&args, 2)["code"], code);
    }
    assert_eq!(fs::read(&mark).unwrap(), b"previous");
    assert_eq!(fs::read_dir(path).unwrap().count(), 1);
}

#[test]
fn odd_dimensions_are_a_video_constraint_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut data: Value = serde_json::from_slice(&fs::read(CROSSING).unwrap()).unwrap();
    data["output"]["width"] = json!(641);
    let file = dir.path().join("odd.json");
    fs::write(&file, data.to_string()).unwrap();
    let path = file.to_str().unwrap();
    assert_eq!(cli(&["validate", path], 0)["output"]["width"], 641);
    let output = dir.path().join("shot");
    let args = ["animate", path, "--out", output.to_str().unwrap()];
    assert_eq!(cli(&args, 2)["code"], "VIDEO_DIMENSIONS");
    assert!(!Path::new(args[3]).exists());
    let mut frames = args.to_vec();
    frames.push("--frames-only");
    assert_eq!(cli(&frames, 3)["code"], "NO_ADAPTER");
    assert!(!output.join("manifest.json").exists());
}

#[test]
fn retime_writes_a_new_valid_input_without_touching_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original.json");
    let updated = dir.path().join("faster.json");
    fs::copy(CROSSING, &original).unwrap();
    let src = original.to_str().unwrap();
    let out = updated.to_str().unwrap();
    let args = |factor, anchor, output| {
        [
            "retime", src, "--clip", "drive", "--factor", factor, "--anchor", anchor, "--out",
            output,
        ]
    };
    assert_eq!(cli(&args("0.6", "1.3", out), 2)["code"], "RETIME_CONFLICT");
    assert!(!updated.exists());
    assert_eq!(cli(&args("1.2", "2.8", src), 2)["code"], "OUTPUT_CONFLICT");
    let result = cli(&args("1.2", "2.8", out), 0);
    assert_eq!(result["revision"], 2);
    let s = cli(&["validate", out, "--time", "2.8"], 0);
    let car = &s["sample"]["motions"][1];
    assert!(car["position"][0].as_f64().unwrap().abs() < 1e-5);
    assert!((car["speed_m_s"].as_f64().unwrap() - 9.6).abs() < 1e-5);
    let prior = fs::read(&updated).unwrap();
    assert_eq!(cli(&args("1.4", "2.8", out), 4)["code"], "WRITE_ERROR");
    assert_eq!(fs::read(&updated).unwrap(), prior);
    assert_eq!(fs::read(&original).unwrap(), fs::read(CROSSING).unwrap());
}

#[test]
fn keyframed_camera_and_visibility_reach_cli_schedule_projection_and_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rig.json");
    let shot = path.to_str().unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(CROSSING).unwrap()).unwrap();
    doc["schema"] = json!("director.animation/0.3");
    doc["timeline"] = json!({"fps":24, "duration_s":2,
        "transforms":[{"target":"sedan","keys":[
            {"time_s":0,"visible":false},{"time_s":1,"at":[0,0,-3],"rotation_deg":[0,0,30]}
        ]}],
        "camera":{"mode":"keyframes","keys":[
            {"time_s":0,"eye":[-9,3,5],"target":[0,1,-3]},
            {"time_s":1,"eye":[9,3,5],"target":[0,1,-3],"cut":true}
        ]}
    });
    fs::write(shot, serde_json::to_vec(&doc).unwrap()).unwrap();
    let before = cli(&["validate", shot, "--frame", "23"], 0);
    assert_eq!(before["timeline"]["transform_targets"], json!(["sedan"]));
    assert_eq!(before["timeline"]["camera_key_count"], 2);
    assert_eq!(before["timeline"]["cuts_s"], json!([1.0]));
    assert_eq!(
        before["sample"]["motions"][0]["transform"]["visible"],
        false
    );
    assert!(before["sample"]["motions"][0]["screen_center_px"].is_null());
    let after = cli(&["validate", shot, "--time", "1"], 0);
    let car = &after["sample"]["motions"][0];
    assert_eq!(car["action"], "transform");
    assert_eq!(car["transform"]["visible"], true);
    assert!(car["screen_center_px"].is_array());
    assert_eq!(after["sample"]["camera"]["eye"][0], 9.0);
    let prompt = cli(&["prompt", shot], 0);
    for key in ["text", "short_text"] {
        let message = prompt[key].as_str().unwrap();
        assert!(message.contains("2 个镜头") && !message.contains("一镜到底"));
    }
}

#[test]
fn cues_share_the_encoded_clock_and_reject_stale_cuts() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cuts.json");
    let path = file.to_str().unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(CROSSING).unwrap()).unwrap();
    doc["schema"] = json!("director.animation/0.3");
    doc["timeline"] = json!({"fps":24,"duration_s":2,"camera":{"mode":"keyframes","keys":[
        {"time_s":0,"eye":[-9,3,5],"target":[0,1,-3],"interpolation":"step"},
        {"time_s":0.97,"eye":[8,3,4],"target":[0,1,-3]},
        {"time_s":0.99,"eye":[9,3,5],"target":[0,1,-3],"cut":true},
        {"time_s":1.99,"eye":[9,3,6],"target":[0,1,-3],"cut":true}
    ]},"shots":[
        {"start_frame":0,"intent":"街口远景","subjects":["sedan"],"events":[{"frame":23,"text":"车尾入画"}]},
        {"start_frame":24,"intent":"追车近景","highlight":true,"events":[{"frame":24,"text":"司机转头"},{"frame":27,"text":"汽车制停"}]}
    ]});
    let save = |d: &Value| fs::write(path, serde_json::to_vec(d).unwrap()).unwrap();
    save(&doc);
    let guide = cli(&["prompt", path], 0);
    assert_eq!(guide["segments"].as_array().unwrap().len(), 2);
    assert_eq!(guide["segments"][0]["end_s"], 1.);
    assert!(!guide["short_text"].as_str().unwrap().contains("街口远景"));
    assert!(!guide["text"].as_str().unwrap().contains("sedan"));
    let local = cli(&["prompt", path, "--shot", "2", "--note", "夜景"], 0);
    assert_eq!(local["events"][0]["frame"], 0);
    assert_eq!(local["events"][1]["time_s"], 0.125);
    for key in ["text", "short_text"] {
        let t = local[key].as_str().unwrap();
        assert!(t.ends_with("夜景") && t.contains("司机转头") && !t.contains("车尾入画"));
    }
    let still = cli(&["prompt", path, "--frame", "24"], 0);
    let text = still["text"].as_str().unwrap();
    assert!(text.contains("司机转头") && !text.contains("汽车制停"));
    assert_eq!(
        cli(&["prompt", path, "--time", "1"], 0)["text"],
        still["text"]
    );
    for i in ["0", "3"] {
        assert_eq!(
            cli(&["prompt", path, "--shot", i], 2)["code"],
            "SHOT_OUT_OF_RANGE"
        );
    }
    for (pointer, bad) in [
        ("/0/start_frame", json!(1)),
        ("/1/start_frame", json!(0)),
        ("/1/intent", json!(" ")),
        ("/0/subjects", json!(["unknown"])),
        ("/0/subjects", json!(["sedan", "sedan"])),
        ("/0/events/0/frame", json!(24)),
        ("/1/events/1/frame", json!(48)),
        ("/1/events/0/frame", json!(29)),
        ("/1/events/0/text", json!("\n")),
    ] {
        let mut invalid = doc.clone();
        *invalid["timeline"]["shots"].pointer_mut(pointer).unwrap() = bad;
        save(&invalid);
        assert_eq!(
            cli(&["validate", path], 2)["code"],
            "INVALID_SHOT",
            "{pointer}"
        );
    }
    doc["timeline"].as_object_mut().unwrap().remove("shots");
    save(&doc);
    let auto = cli(&["prompt", path], 0);
    assert_eq!(auto["shots"].as_array().unwrap().len(), 2);
    assert!(!auto["text"].as_str().unwrap().contains("司机"));
}
