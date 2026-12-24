//! Exercise raw structured intents and changes before rendering.
#[path = "../support/fixtures.rs"]
mod fixtures;
use fixtures::{example, intent};
#[path = "../support/failure.rs"]
mod errors;
use errors::failure;
mod pictures;
mod video;

use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn folder() -> PathBuf {
    env::var_os("EIRRU_LANGUAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| tempfile::tempdir().unwrap().keep())
}
fn cli(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_eirru"))
        .current_dir(root)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["ok"], true);
    println!(
        "{} → rev {}, changed {}",
        args.join(" "),
        reply["result"]["revision"],
        reply["result"]["diff"]["changed_ids"]
    );
    reply["result"].clone()
}
fn get(p: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn save(p: PathBuf, report: Value) {
    println!("{} → {report}", p.file_name().unwrap().to_string_lossy());
    fs::write(
        p,
        format!("{}\n", serde_json::to_string_pretty(&report).unwrap()),
    )
    .unwrap();
}
fn entity<'a>(layout: &'a Value, name: &str) -> &'a Value {
    layout["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == name)
        .unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4, "{a} != {b}");
}

#[test]
#[ignore = "requires a working GPU and FFmpeg"]
fn door_intent_and_patch_change_pixels_and_preserve_the_door() {
    let root = folder();
    let first = cli(
        &root,
        &[
            "build",
            "--appearance",
            "clay",
            "--intent",
            &example("doorway.intent.json"),
            "--out",
            "doorway",
            "--request-id",
            "open",
        ],
    );
    let edit = [
        "patch",
        "doorway",
        &example("chair-right.json"),
        "--base-revision",
        "1",
        "--request-id",
        "switch",
        "--lock",
        "camera,door,actor.position",
    ];
    let next = cli(&root, &edit);
    assert_eq!(next, cli(&root, &edit));
    assert_eq!(next["diff"]["changed_ids"], json!(["actor", "chair"]));
    assert_eq!(next["diff"]["changes"][0]["fields"], json!(["forward"]));
    let project = root.join("doorway");
    let a = get(project.join("rev-000001/layout.json"));
    let b = get(project.join("rev-000002/layout.json"));
    assert_eq!(a["camera"], b["camera"]);
    assert_eq!(a["world_anchors"], b["world_anchors"]);
    assert_eq!(
        entity(&a, "actor")["position"],
        entity(&b, "actor")["position"]
    );
    let chair = |v: &Value| entity(v, "chair")["position"][0].as_f64().unwrap();
    assert!(chair(&a) < 0. && chair(&b) > 0.);
    near(chair(&a), -chair(&b));
    for data in [&a, &b] {
        let actor = entity(data, "actor");
        let obj = entity(data, "chair");
        let mut dot = 0.;
        let mut len = 0.;
        for i in [0, 2] {
            let delta =
                obj["position"][i].as_f64().unwrap() - actor["position"][i].as_f64().unwrap();
            dot += delta * actor["forward"][i].as_f64().unwrap();
            len += delta * delta;
        }
        near(dot, len.sqrt());
    }
    let images = pictures::pair(&root, "doorway");
    let changed = pictures::regions(&images);
    assert_eq!(
        cli(&root, &["query", "doorway", "--history"])["history"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    cli(
        &root,
        &[
            "render",
            "doorway/rev-000002/scene.json",
            "--appearance",
            "clay",
            "--out",
            "doorway-replay.png",
        ],
    );
    assert_eq!(
        fs::read(root.join("doorway-replay.png")).unwrap(),
        fs::read(project.join("rev-000002/preview.png")).unwrap()
    );
    save(
        root.join("doorway-report.json"),
        json!({"gpu":first["render"]["gpu"],"chair_x_m":[chair(&a),chair(&b)],"feet_m":entity(&a,"actor")["position"],
        "camera_and_door_unchanged":true,"pixel_changes":changed,"diff":next["diff"],"byte_identical_replay":true}),
    );
}

#[test]
#[ignore = "requires a working GPU and FFmpeg"]
fn study_patch_moves_only_the_table_and_its_dependents() {
    let root = folder();
    cli(
        &root,
        &[
            "build",
            "--appearance",
            "clay",
            "--intent",
            &example("study.intent.json"),
            "--out",
            "study",
            "--request-id",
            "furnish",
        ],
    );
    let reply = cli(
        &root,
        &[
            "patch",
            "study",
            &example("move-table.json"),
            "--base-revision",
            "1",
            "--request-id",
            "shift",
            "--lock",
            "camera,door,plant,actor.position",
        ],
    );
    assert_eq!(
        reply["diff"]["changed_ids"],
        json!(["actor", "box", "lamp", "table"])
    );
    let a = get(root.join("study/rev-000001/layout.json"));
    let b = get(root.join("study/rev-000002/layout.json"));
    for item in ["table", "box", "lamp"] {
        let pos = |v: &Value, i: usize| entity(v, item)["position"][i].as_f64().unwrap();
        near(pos(&b, 0) - pos(&a, 0), 0.30);
        near(pos(&b, 1), pos(&a, 1));
        near(pos(&b, 2), pos(&a, 2));
    }
    for layout in [&a, &b] {
        let top = &entity(layout, "table")["anchors"]["top"][1];
        for obj in ["lamp", "box"] {
            assert_eq!(entity(layout, obj)["position"][1], *top);
        }
    }
    assert_eq!(entity(&a, "plant"), entity(&b, "plant"));
    let images = pictures::pair(&root, "study");
    assert!(pictures::different(&images, 775..1130, 270..550) > 1800);
    save(
        root.join("study-report.json"),
        json!({"diff":reply["diff"],"displacement_m":0.30,"support_checked":true,"unchanged":["door","camera","plant","actor.position"]}),
    );
}

#[test]
#[ignore = "requires a working GPU and FFmpeg"]
fn local_agent_can_build_review_and_move_only_one_object() {
    let root = folder();
    let file = example("studio.intent.json");
    let trial = cli(&root, &["build", "--intent", &file, "--dry-run"]);
    assert_eq!(trial["validation"]["warnings"], json!([]));
    assert_eq!(trial["intent"]["id"], intent("studio")["id"]);
    let first = cli(
        &root,
        &[
            "build",
            "--intent",
            &file,
            "--out",
            "studio",
            "--request-id",
            "furnish",
            "--appearance",
            "clay",
        ],
    );
    assert_eq!(
        first["entity_ids"],
        json!(["table", "lamp", "chair", "cabinet"])
    );
    let mut changes = Value::Null;
    for rev in 1..=2 {
        if rev == 2 {
            let result = cli(
                &root,
                &[
                    "patch",
                    "studio",
                    &example("move-cabinet.json"),
                    "--base-revision",
                    "1",
                    "--lock",
                    "lamp,table,camera,chair",
                    "--request-id",
                    "move-cabinet",
                ],
            );
            changes = result["diff"].clone();
            assert_eq!(changes["changed_ids"], json!(["cabinet"]));
            assert_eq!(result["warnings"], json!([]));
        }
        let output = format!("studio-{rev}.png");
        cli(
            &root,
            &[
                "render",
                "studio",
                "--revision",
                &rev.to_string(),
                "--out",
                &output,
            ],
        );
        let raw = fs::read(root.join(output)).unwrap();
        assert!(raw.starts_with(b"\x89PNG"));
        assert_eq!(
            raw,
            fs::read(root.join(format!("studio/rev-{rev:06}/preview.png"))).unwrap()
        );
        let validated = cli(
            &root,
            &["query", "studio", "--revision", &rev.to_string(), "--full"],
        );
        assert_eq!(validated["validation"]["warnings"], json!([]));
    }
    let images = pictures::pair(&root, "studio");
    assert!(pictures::different(&images, 780..1230, 265..590) > 8000);
    assert_eq!(pictures::different(&images, 90..750, 200..570), 0);
    save(
        root.join("studio-report.json"),
        json!({"diff":changes,"displacement_m":0.40,"verified_cli_images":2,"unchanged_left_pixels":true}),
    );
}
