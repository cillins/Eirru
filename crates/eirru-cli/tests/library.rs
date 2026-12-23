//! Local-only library and archive checks. No process from the library is launched.
#[path = "support/protocol.rs"]
mod protocol;
use protocol::Client;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn command(d: &Path, args: &[&str], error: Option<&str>) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_eirru"))
        .current_dir(d)
        .env("WGPU_BACKEND", "webgpu")
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    let r: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{:?}: {}", args, String::from_utf8_lossy(&out.stderr)));
    assert_eq!(r["op"], args[0]);
    assert_eq!(out.status.success(), error.is_none(), "{args:?}: {r}");
    if let Some(code) = error {
        assert_eq!(r["error"]["code"], code, "{args:?}: {r}")
    }
    r["result"].clone()
}
fn ok(d: &Path, args: &[&str]) -> Value {
    command(d, args, None)
}
fn save(d: &Path, name: &str, data: &Value) {
    fs::write(d.join(name), serde_json::to_vec(data).unwrap()).unwrap();
}
fn asset() -> Value {
    json!({"schema":"eirru.asset/1","id":"sampan","version":1,"label":"乌篷船","tags":["江南","船只"],
        "anchors":{"bow":{"position":[0,0,2]}},"parameters":{"length":4},
        "parts":[{"id":"plank","center":[0,0.5,0],"size":[1.5,1,4]}]})
}
fn scene() -> Value {
    json!({"schema":"director.scene/0.3","id":"base","revision":1,"seed":1,"objects":[],
        "camera":{"eye":[0,4,9],"target":[0,0,0],"up":[0,1,0],"fov_y_deg":46,"near":0.1,"far":100},
        "output":{"width":640,"height":360,"pass":"clay"}})
}
fn shot() -> Value {
    let mut s = scene();
    s["schema"] = json!("director.animation/0.3");
    let mut boat = asset();
    boat["parts"]=json!((0..156).map(|k|json!({"id":format!("p{k}"),"center":[0,0.1,k as f32/50.],"size":[0.3,0.2,0.02]})).collect::<Vec<_>>());
    s["instances"] = json!([{"asset":boat,"id":"boat","at":[0,0,-2]}]);
    s["timeline"] = json!({"fps":24,"duration_s":3,"clips":[{"id":"pass","target":"boat","action":"move","to":[0,0,2],"start_s":0,"end_s":3}]});
    s
}
fn story() -> Value {
    json!({"schema":"eirru.story/1","id":"qiao","version":1,"title":"桥上逢君","text":"两人看船。",
        "characters":{"actor":"书生"},"tags":["雨后"],"shots":[
            {"id":"wrap","name":"归途","direction":"从长亭远眺"},
            {"id":"boat","name":"过桥","direction":"船从桥下穿过","scene":"take.json"}]})
}

#[test]
fn procedural_assets_are_opt_in_searchable_and_version_pinned() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut a = asset();
    save(d, "a.json", &a);
    fs::write(
        d.join("model.py"),
        "raise RuntimeError('source must not run')",
    )
    .unwrap();
    let r = ok(d, &["asset", "inspect", "a.json"]);
    assert_eq!(r["details"]["parts"], 1);
    assert_eq!(r["details"]["bounds"]["size_m"], json!([1.5, 1., 4.]));
    assert_eq!(ok(d, &["asset", "list"])["entries"], json!([]));
    assert!(!d.join("eirru-library").exists());
    ok(d, &["asset", "save", "a.json", "--source", "model.py"]);
    command(d, &["asset", "save", "a.json"], Some("OUTPUT_CONFLICT"));
    a["version"] = json!(2);
    a["label"] = json!("小舟");
    save(d, "a.json", &a);
    ok(d, &["asset", "save", "a.json"]);
    assert_eq!(ok(d, &["asset", "show", "sampan"])["version"], 2);
    let r = ok(
        d,
        &["asset", "show", "sampan", "--version", "1", "--out", "copy"],
    );
    assert_eq!(r["title"], "乌篷船");
    assert_eq!(
        fs::read(d.join("copy/source/model.py")).unwrap(),
        fs::read(d.join("model.py")).unwrap()
    );
    assert_eq!(
        ok(d, &["asset", "list", "--query", "江南"])["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mut c = Client::start(d, false);
    let matches = c.call("asset_search", json!({"query":"乌篷"}));
    assert_eq!(matches["procedural"][0]["id"], "sampan");
    assert!(matches["assets"].as_array().unwrap().is_empty());
    c.finish();
}

#[test]
fn placing_by_anchor_then_extracting_does_not_bake_translation_into_the_asset() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    save(d, "a.json", &asset());
    save(d, "base.json", &scene());
    let saved = ok(d, &["asset", "save", "a.json", "--library", "custom"]);
    let place = [
        "asset",
        "place",
        "sampan",
        "--version",
        "1",
        "--library",
        "custom",
        "--scene",
        "base.json",
        "--instance",
        "special",
        "--label",
        "客船",
        "--anchor",
        "bow",
        "--yaw-deg",
        "90",
        "--scale",
        "0.5",
        "--at",
        "1,0,2",
        "--out",
        "placed.json",
    ];
    let result = ok(d, &place);
    let pos = result["instances"][0]["anchors"]["bow"]["position"]
        .as_array()
        .unwrap();
    for (v, w) in pos.iter().zip([1., 0., 2.]) {
        assert!((v.as_f64().unwrap() - w).abs() < 1e-5);
    }
    command(d, &place, Some("OUTPUT_CONFLICT"));
    fs::rename(d.join("custom"), d.join("moved")).unwrap();
    let p = ok(d, &["prompt", "placed.json"]);
    assert!(p["short_text"].as_str().unwrap().contains("客船"));
    let r = ok(
        d,
        &[
            "asset",
            "extract",
            "placed.json",
            "--instance",
            "special",
            "--out",
            "original.json",
        ],
    );
    assert_eq!(r["details"], saved["manifest"]["details"]);
    let a: Value = serde_json::from_slice(&fs::read(d.join("original.json")).unwrap()).unwrap();
    assert_eq!(a["label"], "乌篷船");
    assert_eq!(a["anchors"]["bow"]["position"], json!([0., 0., 2.]));
}

#[test]
fn one_hundred_and_fifty_six_pieces_produce_one_motion_and_one_cue() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    save(d, "shot.json", &shot());
    let p = ok(d, &["prompt", "shot.json", "--short"]);
    for text in ["text", "short_text"] {
        assert_eq!(
            p[text]
                .as_str()
                .unwrap()
                .matches("乌篷船朝镜头方向移动")
                .count(),
            1
        );
    }
    assert_eq!(p["segments"].as_array().unwrap().len(), 1);
    let r = ok(
        d,
        &["validate", "shot.json", "--all-frames", "--time", "1.5"],
    );
    assert_eq!(r["object_count"], 156);
    assert_eq!(r["review"]["frame_count"], 72);
    assert_eq!(r["sample"]["motions"].as_array().unwrap().len(), 1);
    assert_eq!(r["sample"]["motions"][0]["id"], "boat");
    assert_eq!(r["instances"][0]["at"], json!([0., 0., 0.]));
}

#[test]
fn plain_text_drafts_can_be_retrieved_by_a_line_of_dialogue() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let original = "第一场 雨巷\n\n甲：你也在等船吗？\n";
    fs::write(d.join("story.md"), original).unwrap();
    ok(
        d,
        &[
            "story",
            "draft",
            "story.md",
            "--id",
            "wait",
            "--title",
            "夜渡",
            "--out",
            "draft.json",
        ],
    );
    assert!(!d.join("eirru-library").exists());
    ok(d, &["story", "save", "draft.json"]);
    assert_eq!(
        ok(d, &["story", "list", "--query", "等船"])["entries"][0]["id"],
        "wait"
    );
    assert_eq!(ok(d, &["story", "show", "wait"])["story"]["text"], original);
    command(
        d,
        &[
            "story",
            "draft",
            "story.md",
            "--id",
            "wait",
            "--title",
            "重写",
            "--out",
            "draft.json",
        ],
        Some("OUTPUT_CONFLICT"),
    );
}

#[test]
fn draft_and_shots_survive_independently_without_publishing_any_assets() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut s = story();
    let shots = s.as_object_mut().unwrap().remove("shots").unwrap();
    save(d, "draft.json", &s);
    ok(d, &["story", "save", "draft.json"]);
    s["shots"] = shots;
    s["version"] = json!(2);
    save(d, "draft.json", &s);
    save(d, "take.json", &shot());
    let r = ok(d, &["story", "save", "draft.json"]);
    assert_eq!(r["manifest"]["details"]["attached_video_s"], 3.);
    assert_eq!(
        r["manifest"]["details"]["shots"][1]["instances"][0]["parts"],
        156
    );
    fs::remove_file(d.join("take.json")).unwrap();
    fs::remove_file(d.join("draft.json")).unwrap();
    let r = ok(d, &["story", "show", "qiao", "--out", "new"]);
    assert_eq!(r["story"]["version"], 2);
    assert_eq!(r["story"]["characters"]["actor"], "书生");
    assert_eq!(r["story"]["shots"][1]["scene"], "scenes/boat.json");
    assert_eq!(
        ok(d, &["story", "show", "qiao", "--version", "1"])["story"]["shots"],
        json!([])
    );
    assert!(
        fs::read_to_string(d.join("new/prompts/boat.txt"))
            .unwrap()
            .contains("船从桥下穿过")
    );
    assert!(!d.join("eirru-library/assets").exists());
    command(
        d,
        &[
            "story", "replay", "qiao", "--shot", "wrap", "--out", "empty",
        ],
        Some("UNSTAGED_SHOT"),
    );
    assert!(!d.join("empty").exists());
    ok(
        d,
        &["story", "save", "new/story.json", "--library", "separate"],
    );
    assert_eq!(
        ok(d, &["validate", "new/scenes/boat.json"])["object_count"],
        156
    );
    let frozen = d.join("eirru-library/stories/qiao/v2/scenes/boat.json");
    fs::write(frozen, b"changed").unwrap();
    command(
        d,
        &["story", "show", "qiao", "--out", "bad"],
        Some("CHECKSUM_MISMATCH"),
    );
    assert!(!d.join("bad").exists());
}

#[test]
fn invalid_inputs_cannot_publish_partial_revisions_or_escape_the_story_directory() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let mut s = story();
    s["shots"][1]["scene"] = json!("../file.json");
    save(d, "bad.json", &s);
    command(d, &["story", "save", "bad.json"], Some("INVALID_PATH"));
    s["shots"][1]["scene"] = json!("stage.json");
    s["shots"][0]["id"] = json!("BOAT");
    save(d, "bad.json", &s);
    command(d, &["story", "save", "bad.json"], Some("INVALID_STORY"));
    let mut a = asset();
    a["id"] = json!("../bad");
    save(d, "a.json", &a);
    command(d, &["asset", "save", "a.json"], Some("INVALID_ASSET"));
    command(d, &["story", "show", "../file"], Some("INVALID_ID"));
    #[cfg(unix)]
    {
        save(d, "bad.json", &story());
        fs::create_dir(d.join("elsewhere")).unwrap();
        save(d, "elsewhere/shot.json", &shot());
        std::os::unix::fs::symlink("elsewhere/shot.json", d.join("take.json")).unwrap();
        command(d, &["story", "save", "bad.json"], Some("INVALID_PATH"));
    }
    assert!(!d.join("eirru-library").exists());
}
