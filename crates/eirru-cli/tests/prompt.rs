//! End-to-end tests deliberately run with no working renderer.
#[path = "support/fixtures.rs"]
mod fixtures;
use fixtures::{example, intent};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn command(root: &Path, args: &[&str], error: Option<&str>) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_eirru"))
        .current_dir(root)
        .env("WGPU_BACKEND", "webgpu")
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    let data: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["op"], args[0]);
    assert_eq!(output.status.success(), error.is_none(), "{args:?}\n{data}");
    if let Some(code) = error {
        assert_eq!(data["error"]["code"], code, "{args:?}\n{data}")
    }
    data["result"].clone()
}
fn ok(root: &Path, args: &[&str]) -> Value {
    command(root, args, None)
}
fn create(root: &Path, plan: Value) -> Value {
    fs::write(root.join("plan.json"), plan.to_string()).unwrap();
    ok(
        root,
        &[
            "build",
            "--intent",
            "plan.json",
            "--out",
            "test",
            "--no-preview",
        ],
    )
}
fn read(p: &Path, name: &str) -> String {
    fs::read_to_string(p.join(name)).unwrap()
}
fn raw(root: &Path, name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    ok(root, &["prompt", path.to_str().unwrap()])
}

#[test]
fn default_pair_keeps_story_order_and_offers_a_brief_without_pose_instructions() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let receipt = create(d, intent("duel"));
    assert_eq!(receipt["appearance"], "director");
    assert_eq!(receipt["paths"]["prompt"], "rev-000001/prompt.txt");
    let p = d.join("test/rev-000001");
    let r = ok(d, &["prompt", "test"]);
    assert_eq!(r["medium"], "video");
    assert_eq!(r["language"], "zh-CN");
    assert_eq!(r["duration_s"], 8.);
    assert_eq!(r["roles"][0]["color"], "橙红色");
    assert_eq!(r["roles"][1]["color"], "紫色");
    assert_eq!(r["roles"][0]["initial_position"], "左侧");
    assert_eq!(r["roles"][1]["initial_position"], "右侧");
    assert_eq!(r["segments"][1]["start_s"], 2.);
    assert_eq!(r["segments"][1]["end_s"], 3.7);
    assert_eq!(r["segments"][2]["end_s"], 8.);
    assert_eq!(r["text"], receipt["prompt"]);
    let guide: Value = serde_json::from_str(&read(&p, "prompt.json")).unwrap();
    for key in [
        "schema",
        "appearance",
        "language",
        "roles",
        "segments",
        "text",
        "short_text",
    ] {
        assert_eq!(guide[key], r[key]);
    }
    for (key, name) in [("text", "prompt.txt"), ("short_text", "prompt-short.txt")] {
        let value = r[key].as_str().unwrap();
        assert_eq!(read(&p, name), format!("{value}\n"));
        for word in [
            "甲背后跟拍",
            "乙先出拳",
            "甲格挡后反击",
            "从左向右",
            "车尾通过后",
            "斑马线",
        ] {
            assert!(value.contains(word), "{value}");
        }
        for word in [
            "右手",
            "拳头半径",
            "左手",
            "stagger",
            "actor_2",
            "关节",
            "侧步过街",
        ] {
            assert!(!value.contains(word), "{value}");
        }
    }
    let short = r["short_text"].as_str().unwrap();
    assert!(short.chars().count() < 200 && !short.contains("米/秒") && !short.contains("2.8 秒"));
    assert!(r["text"].as_str().unwrap().contains("2–3.7 秒"));
    assert!(!p.join("preview.png").exists());
    assert_eq!(ok(d, &["prompt", "test/rev-000001/scene.json"]), r);
}

#[test]
fn versioned_edits_change_only_the_matching_prompt_and_use_resolved_car_timing() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    create(d, intent("street"));
    let rev1 = ok(d, &["prompt", "test"]);
    let old = read(d, "test/rev-000001/prompt.txt");
    let v2 = ok(
        d,
        &[
            "patch",
            "test",
            &example("faster.json"),
            "--no-preview",
            "--lock",
            "camera,actor",
        ],
    );
    let faster = ok(d, &["prompt", "test"]);
    assert_eq!(faster["revision"], 2);
    assert_eq!(v2["prompt"], faster["text"]);
    assert_eq!(faster["text"], old.trim().replace("8 米/秒", "9.6 米/秒"));
    assert!(old.contains("2.8 秒") && old.contains("让车先行"));
    assert_eq!(rev1["short_text"], faster["short_text"]);
    assert_eq!(ok(d, &["prompt", "test", "--revision", "1"]), rev1);
    let mut pair = intent("duel");
    pair["id"] = json!("street");
    pair["sequence"]["car_speed_m_s"] = json!(9.6);
    fs::write(d.join("pair.json"), pair.to_string()).unwrap();
    let edit = ok(
        d,
        &[
            "edit",
            "test",
            "--intent",
            "pair.json",
            "--no-preview",
            "--lock",
            "camera,car",
        ],
    );
    assert_eq!(edit["appearance"], "director");
    assert!(edit["prompt"].as_str().unwrap().contains("乙先出拳"));
    let restored = ok(d, &["restore", "test", "1", "--no-preview"]);
    assert_eq!(restored["prompt"], rev1["text"]);
    assert_eq!(read(d, "test/rev-000001/prompt.txt"), old);
    assert_eq!(read(d, "test/rev-000004/prompt.txt"), old);
    command(
        d,
        &["prompt", "test", "--revision", "10"],
        Some("UNKNOWN_REVISION"),
    );
}

#[test]
fn direction_duration_and_actor_labels_come_from_the_scene_not_example_names() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut pair = intent("duel");
    pair["sequence"]["duration_s"] = json!(10.);
    pair["sequence"]["right_to_left"] = json!(true);
    pair["entities"][2]["place"]["offset_m"][0] = json!(12.);
    pair["entities"][2]["facing"] = json!("left");
    create(d, pair);
    let guide = ok(d, &["prompt", "test"]);
    assert_eq!(guide["segments"][1]["start_s"], 2.5);
    assert_eq!(guide["segments"][2]["start_s"], 4.625);
    assert_eq!(guide["duration_s"], 10.);
    let s = guide["text"].as_str().unwrap();
    assert!(s.contains("从右向左") && s.contains("3.5 秒") && !s.contains("2.8 秒"));
    let data = read(d, "test/rev-000001/scene.json")
        .replace("\"cross\"", "\"to-other-side\"")
        .replace("\"actor\"", "\"zeta\"")
        .replace("\"actor_2\"", "\"alpha\"");
    let mut scene: Value = serde_json::from_str(&data).unwrap();
    scene["objects"].as_array_mut().unwrap().reverse();
    fs::write(d.join("reordered.json"), scene.to_string()).unwrap();
    let updated = ok(d, &["prompt", "reordered.json"]);
    assert_eq!(updated["roles"][0]["id"], "zeta");
    assert_eq!(updated["roles"][1]["id"], "alpha");
    let still = ok(d, &["prompt", "reordered.json", "--time", "5"]);
    assert_eq!(still["roles"][0]["id"], "zeta");
    assert_eq!(still["roles"][0]["color"], updated["roles"][0]["color"]);
    assert!(!still["text"].as_str().unwrap().contains("开场时"));
    assert_eq!(updated["segments"], guide["segments"]);
    assert_ne!(updated["roles"][1]["color"], updated["roles"][0]["color"]);
    assert!(!updated["text"].as_str().unwrap().contains("zeta"));
    assert!(
        updated["text"]
            .as_str()
            .unwrap()
            .contains(updated["roles"][0]["color"].as_str().unwrap())
    );
}

#[test]
fn no_vehicle_and_no_people_do_not_inherit_an_example_story() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut street = intent("street");
    street["entities"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["kind"] != "car");
    street["sequence"]["duration_s"] = json!(6.);
    let r = create(d, street);
    let text = r["prompt"].as_str().unwrap();
    assert!(text.contains("斑马线") && !text.contains('车') && !text.contains("交手"));
    let mut props = intent("through");
    props["entities"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["kind"] != "actor");
    props.as_object_mut().unwrap().remove("sequence");
    fs::write(d.join("props.json"), props.to_string()).unwrap();
    let door = ok(
        d,
        &[
            "build",
            "--intent",
            "props.json",
            "--out",
            "props",
            "--no-preview",
        ],
    );
    let text = door["prompt"].as_str().unwrap();
    assert!(
        text.contains("椅子")
            && text.contains("盆栽")
            && !text.contains("主角")
            && !text.contains("球头")
    );
}

#[test]
fn still_sampling_and_appearance_overrides_do_not_leak_the_full_timeline() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    create(d, intent("duel"));
    let a = ok(
        d,
        &["prompt", "test", "--frame", "67", "--appearance", "minimal"],
    );
    let b = ok(
        d,
        &["prompt", "test", "--time", "2.8", "--appearance", "极简"],
    );
    assert_eq!(a["appearance"], "minimal");
    assert_eq!(a["sample_time_s"], 67. / 24.);
    assert_eq!(b["sample_time_s"], 2.8);
    assert_eq!(a["medium"], "image");
    assert_eq!(a["segments"], json!([]));
    assert!(a["duration_s"].is_null());
    assert!(a["roles"][0]["color"].is_null());
    for word in ["交手", "一镜到底", "橙红色", "紫色", "球头"] {
        assert!(!a["text"].as_str().unwrap().contains(word));
    }
    assert_eq!(ok(d, &["query", "test"])["appearance"], "director");
    command(
        d,
        &["prompt", "test", "--frame", "192"],
        Some("FRAME_OUT_OF_RANGE"),
    );
    command(
        d,
        &["prompt", "test", "--frame", "1", "--time", "0.1"],
        Some("INVALID_ARGUMENTS"),
    );
    command(
        d,
        &["prompt", "test/rev-000001/scene.json", "--revision", "1"],
        Some("INVALID_ARGUMENTS"),
    );
}

#[test]
fn geometry_and_clips_drive_camera_turns_grades_and_pauses() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for (file, terms) in [
        (
            "footing-hill.json",
            vec!["先上坡", "坡顶", "下坡", "侧面跟拍"],
        ),
        (
            "footing-turn.json",
            vec!["机位固定", "横穿坡面", "沿坡下行", "向右转身"],
        ),
        ("footing-pivot.json", vec!["转身面向来路"]),
        ("motion-study.json", vec!["环拍", "65°", "停下"]),
        (
            "crossing.json",
            vec!["酒吧", "2.8 秒", "3.7–8 秒", "让车先行"],
        ),
        (
            "walk-profile.json",
            vec!["0.35–5.35 秒", "从左向右行走", "侧面跟拍"],
        ),
    ] {
        let r = raw(d, file);
        for term in terms {
            assert!(
                r["text"].as_str().unwrap().contains(term),
                "{file} {term}: {}",
                r["text"]
            )
        }
    }
    let guide = create(d, intent("through"));
    assert!(guide["prompt"].as_str().unwrap().contains("穿过门洞"));
}

#[test]
fn a_note_is_text_only_and_output_is_non_destructive() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let built = ok(
        d,
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--appearance",
            "action",
            "--out",
            "test",
            "--no-preview",
        ],
    );
    assert_eq!(built["appearance"], "action");
    let note = "黄昏，亚麻外套。\\n</script>{{ARCHIVE}}";
    let v = ok(
        d,
        &[
            "prompt",
            "test",
            "--note",
            note,
            "--short",
            "--out",
            "draft/guide.txt",
        ],
    );
    assert_eq!(v["selected"], "short_text");
    assert_eq!(v["appearance"], "action");
    assert_eq!(v["medium"], "image");
    assert_eq!(read(d, "draft/guide.txt").trim_end(), v["short_text"]);
    assert!(v["text"].as_str().unwrap().ends_with(note));
    assert!(v["text"].as_str().unwrap().contains("门左侧有椅子"));
    assert!(!read(d, "test/rev-000001/prompt.txt").contains(note));
    assert!(!d.join("test/rev-000002").exists());
    command(
        d,
        &["prompt", "test", "--out", "draft/guide.txt"],
        Some("OUTPUT_CONFLICT"),
    );
    command(
        d,
        &["prompt", "test", "--out", "test/rev-000001/draft.txt"],
        Some("OUTPUT_CONFLICT"),
    );
    command(
        d,
        &["prompt", "test", "--note", &"绿".repeat(4097)],
        Some("INVALID_PROMPT"),
    );
    command(
        d,
        &["prompt", "test", "--frame", "0"],
        Some("ANIMATION_REQUIRED"),
    );
    assert_eq!(
        ok(
            d,
            &[
                "patch",
                "test",
                &example("chair-right.json"),
                "--no-preview"
            ]
        )["appearance"],
        "action"
    );
    assert!(read(d, "test/rev-000002/prompt.txt").contains("门右侧有椅子"));
}

#[test]
fn notes_follow_edits_and_restore_but_one_off_prompt_overrides_leave_history_untouched() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let note = "甲穿亚麻外套，乙穿毛衣。";
    let v1 = ok(
        d,
        &[
            "build",
            "--intent",
            &example("duel.intent.json"),
            "--note",
            note,
            "--out",
            "test",
            "--no-preview",
        ],
    );
    let retry = [
        "edit",
        "test",
        "--note",
        "路灯刚亮起。",
        "--lock",
        "camera,actor,actor_2,car",
        "--request-id",
        "extra",
        "--no-preview",
    ];
    let v2 = ok(d, &retry);
    assert_eq!(ok(d, &retry), v2);
    assert_eq!(v2["diff"]["changed_ids"], json!([]));
    assert_eq!(v2["diff"]["prompt_note_changed"], true);
    let v3 = ok(
        d,
        &["patch", "test", &example("faster.json"), "--no-preview"],
    );
    assert_eq!(v3["prompt_note"], v2["prompt_note"]);
    assert_eq!(v3["diff"]["prompt_note_changed"], false);
    let restored = ok(d, &["restore", "test", "1", "--no-preview"]);
    assert_eq!(restored["prompt"], v1["prompt"]);
    assert_eq!(restored["prompt_note"], note);
    let alternative = ok(d, &["prompt", "test", "--note", "下雨。", "--short"]);
    for field in ["text", "short_text"] {
        let s = alternative[field].as_str().unwrap();
        assert!(s.ends_with("下雨。") && !s.contains(note));
    }
    assert_eq!(ok(d, &["query", "test"])["prompt_note"], note);
    let clean = ok(d, &["edit", "test", "--note", "", "--no-preview"]);
    assert!(clean["prompt_note"].is_null());
    assert_eq!(
        clean["prompt"],
        v1["prompt"]
            .as_str()
            .unwrap()
            .strip_suffix(&format!("\n{note}"))
            .unwrap()
    );
    command(
        d,
        &["edit", "test", "--note", &"甲".repeat(4100), "--no-preview"],
        Some("INVALID_PROMPT"),
    );
    assert!(!d.join("test/rev-000006").exists());
}

#[test]
fn adjusted_wait_ends_when_the_car_has_actually_cleared_the_crossing() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut scene: Value =
        serde_json::from_str(include_str!("../../../examples/crossing.json")).unwrap();
    scene["timeline"]["clips"][1]["end_s"] = json!(5.7);
    scene["timeline"]["clips"][1]["ramp_s"] = json!(0.3);
    fs::write(d.join("late.json"), scene.to_string()).unwrap();
    let guide = ok(d, &["prompt", "late.json"]);
    let actual = ok(d, &["validate", "late.json", "--time", "3.7"]);
    let begin = &actual["timeline"]["clips"][8]["start_s"];
    assert!(begin.as_f64().unwrap() > 3.7);
    assert_eq!(guide["segments"][2]["start_s"], *begin);
    assert_eq!(guide["segments"][1]["end_s"], *begin);
    assert!(guide["text"].as_str().unwrap().contains("3.5 秒"));
    assert!(!guide["text"].as_str().unwrap().contains("3.7–8 秒"));
}

#[test]
fn a_lateral_slope_sequence_never_turns_into_a_pedestrian_crossing() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let v = create(d, intent("footing-turn"));
    let text = v["prompt"].as_str().unwrap();
    assert!(text.contains("向右转身") && text.contains("横穿坡面") && !text.contains("斑马线"));
    assert_eq!(v["timeline"]["story"], "traverse");
}

#[test]
fn local_agent_can_plan_and_revise_creative_direction_without_rendering() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let note = "衣服随动作自然摆动。";
    let file = example("street.intent.json");
    let solve = ok(
        dir,
        &["build", "--dry-run", "--intent", &file, "--note", note],
    );
    let new = ok(
        dir,
        &[
            "build",
            "--intent",
            &file,
            "--out",
            "clip",
            "--note",
            note,
            "--no-preview",
            "--request-id",
            "begin",
        ],
    );
    assert_eq!(solve["prompt"], new["prompt"]);
    assert!(new["prompt_short"].as_str().unwrap().ends_with(note));
    let change = ok(
        dir,
        &[
            "edit",
            "clip",
            "--base-revision",
            "1",
            "--request-id",
            "update",
            "--note",
            "天色渐暗。",
            "--no-preview",
        ],
    );
    assert_eq!(change["diff"]["changed_ids"], json!([]));
    assert!(!change["prompt"].as_str().unwrap().contains(note));
    let restored = ok(
        dir,
        &[
            "restore",
            "clip",
            "1",
            "--base-revision",
            "2",
            "--request-id",
            "back",
            "--no-preview",
        ],
    );
    assert_eq!(restored["prompt_short"], new["prompt_short"]);
    assert_eq!(
        ok(dir, &["query", "clip", "--revision", "2"])["prompt"],
        change["prompt"]
    );
}
