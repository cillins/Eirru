//! Exercise both deployed commands on real GPU outputs. All test assets start
//! from the public examples, without editing any historical acceptance record.
#[path = "../support/fixtures.rs"]
mod fixtures;
use fixtures::{example, intent};
#[path = "../support/failure.rs"]
mod errors;
use errors::failure;
mod duel;
mod footing;
mod pixels;
mod walk;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const LEVELS: [&str; 6] = ["pose", "minimal", "structure", "clay", "director", "action"];

fn folder() -> PathBuf {
    env::var_os("EIRRU_REFERENCE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| tempfile::tempdir().unwrap().keep())
}
fn cli(root: &Path, args: &[&str]) -> Value {
    let p = Command::new(env!("CARGO_BIN_EXE_eirru"))
        .arg("--json")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        p.status.success(),
        "{args:?} {} {}",
        String::from_utf8_lossy(&p.stdout),
        String::from_utf8_lossy(&p.stderr)
    );
    let v: Value = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(v["ok"], true);
    println!("{} · {}", args.join(" "), v["result"]["appearance"]);
    v["result"].clone()
}
fn get(file: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}
fn save(file: impl AsRef<Path>, value: Value) {
    fs::write(
        file,
        format!("{}\n", serde_json::to_string_pretty(&value).unwrap()),
    )
    .unwrap();
}
fn equal(a: impl AsRef<Path>, b: impl AsRef<Path>) {
    assert!(
        fs::read(a.as_ref()).unwrap() == fs::read(b.as_ref()).unwrap(),
        "{} != {}",
        a.as_ref().display(),
        b.as_ref().display()
    );
}

fn review_prompts(html: &str) -> Value {
    let encoded = html
        .split_once("const promptSources=")
        .unwrap()
        .1
        .split_once("atob('")
        .unwrap()
        .1
        .split_once("')")
        .unwrap()
        .0;
    let prompts: Value = serde_json::from_slice(&STANDARD.decode(encoded).unwrap()).unwrap();
    assert_eq!(prompts.as_object().unwrap().len(), LEVELS.len());
    for level in LEVELS {
        for key in ["text", "short_text"] {
            assert!(!prompts[level][key].as_str().unwrap().trim().is_empty());
        }
    }
    prompts
}

#[test]
#[ignore = "requires headless GPU"]
fn same_camera_six_modes_and_a_restorable_project_setting() {
    let root = folder();
    let p = root.join("room");
    let first = cli(
        &root,
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--appearance",
            "minimal",
            "--out",
            "room",
        ],
    );
    assert_eq!(first["appearance"], "minimal");
    let change = cli(
        &root,
        &[
            "edit",
            "room",
            "--appearance",
            "pose",
            "--lock",
            "door,camera,actor,chair",
        ],
    );
    assert_eq!(change["diff"]["changed_ids"], json!([]));
    let restored = cli(&root, &["restore", "room", "1"]);
    assert_eq!(restored["appearance"], "minimal");
    for file in ["preview.png", "plan.png"] {
        let original = fs::read(p.join("rev-000001").join(file)).unwrap();
        assert_ne!(
            crc32fast::hash(&original),
            crc32fast::hash(&fs::read(p.join("rev-000002").join(file)).unwrap())
        );
        assert!(original == fs::read(p.join("rev-000003").join(file)).unwrap());
    }
    let outputs = cli(
        &root,
        &[
            "reference",
            "room",
            "--revision",
            "1",
            "--out",
            "doorway",
            "--all",
        ],
    );
    assert_eq!(outputs["outputs"].as_array().unwrap().len(), LEVELS.len());
    let dir = root.join("doorway");
    let report = pixels::compare(&dir);
    save(root.join("doorway-report.json"), report);
    equal(
        dir.join("minimal/preview.png"),
        p.join("rev-000001/preview.png"),
    );
    equal(
        dir.join("pose/preview.png"),
        p.join("rev-000002/preview.png"),
    );
    cli(
        &root,
        &[
            "render",
            "room/rev-000001/scene.json",
            "--appearance",
            "clay",
            "--out",
            "unchanged.png",
        ],
    );
    equal(dir.join("clay/preview.png"), root.join("unchanged.png"));
    let default = cli(&root, &["reference", "room", "--out", "current"]);
    assert_eq!(default["appearance"], "minimal");
    assert_eq!(default["revision"], 3);
    equal(
        root.join("current/preview.png"),
        dir.join("minimal/preview.png"),
    );
    assert_eq!(cli(&root, &["query", "room"])["revision"], 3);
    assert!(!p.join("rev-000004").exists());
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn six_encodings_match_all_192_original_camera_pose_and_vehicle_samples() {
    let root = folder();

    cli(
        &root,
        &[
            "build",
            "--intent",
            &example("street.intent.json"),
            "--out",
            "source",
            "--no-preview",
        ],
    );
    let dir = root.join("street");
    let result = cli(
        &root,
        &["reference", "source", "--out", "street", "--all", "--video"],
    );
    assert_eq!(result["preview_frame"], 67);
    assert_eq!(result["revision"], 1);
    let mut report = pixels::compare(&dir);
    let reference = dir.join("clay");
    let trajectory = fs::read_to_string(reference.join("trajectory.jsonl")).unwrap();
    assert_eq!(trajectory.lines().count(), 192);
    for (i, line) in trajectory.lines().enumerate() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["frame"], i);
        assert_eq!(row["projections"][0]["in_frame"], true);
        if (48..=88).contains(&i) {
            assert_eq!(row["motions"][0]["speed_m_s"], 0.);
        }
        if i >= 89 {
            assert_eq!(row["motions"][0]["clip"], "cross");
            assert!(row["motions"][1]["position"][0].as_f64().unwrap() > 3.01);
        }
    }
    for level in LEVELS {
        let clip = dir.join(level);
        for file in [
            "trajectory.jsonl",
            "poses.jsonl",
            "resolved.json",
            "validation.json",
            "scene.json",
        ] {
            equal(clip.join(file), reference.join(file));
        }
        equal(
            clip.join("scene.json"),
            root.join("source/rev-000001/scene.json"),
        );
        let video = pixels::decoded(&clip);
        report[level]["video"] = video;
    }
    let legacy =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/v0.3/street/rev-000001/video");
    if legacy.is_dir() {
        equal(
            reference.join("trajectory.jsonl"),
            legacy.join("trajectory.jsonl"),
        );
        equal(reference.join("scene.json"), legacy.join("scene.json"));
    }
    let baseline =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/v0.5/street/minimal");
    for name in [
        "scene.json",
        "resolved.json",
        "trajectory.jsonl",
        "poses.jsonl",
        "validation.json",
    ] {
        equal(dir.join("director").join(name), baseline.join(name));
    }
    let director = cli(
        &root,
        &[
            "reference",
            "source",
            "--revision",
            "1",
            "--appearance",
            "导演白模",
            "--out",
            "blocking-frame",
        ],
    );
    assert_eq!(director["appearance"], "director");
    assert!(director["guidance"].as_str().unwrap().contains("球头"));
    equal(
        root.join("blocking-frame/preview.png"),
        dir.join("director/preview.png"),
    );
    assert_eq!(cli(&root, &["query", "source"])["revision"], 1);
    let single = cli(&root, &["reference", "source", "--out", "crossing-frame"]);
    assert_eq!(single["preview_frame"], 67);
    equal(
        root.join("crossing-frame/preview.png"),
        dir.join("director/preview.png"),
    );
    let sample = cli(
        &root,
        &[
            "render",
            "source/rev-000001/scene.json",
            "--detail",
            "极简",
            "--frame",
            "67",
            "--out",
            "sample.png",
        ],
    );
    assert_eq!(sample["appearance"], "minimal");
    equal(root.join("sample.png"), dir.join("minimal/preview.png"));
    save(root.join("street-report.json"), report);
}

#[test]
#[ignore = "requires headless GPU"]
fn physical_occlusion_and_source_material_independence() {
    let root = folder();
    let mut source: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/doorway.json")).unwrap();
    let file = root.join("screen.json");
    save(&file, source.clone());
    for level in ["minimal", "pose", "structure", "director", "action"] {
        cli(
            &root,
            &[
                "render",
                "screen.json",
                "--out",
                &format!("open-{level}.png"),
                "--appearance",
                level,
            ],
        );
    }
    for (i, obj) in source["objects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        obj["id"] = json!(format!("untagged_{i}"));
    }
    source["schema"] = json!("director.scene/0.3");
    source["objects"][0]["tone"] = json!(0.05);
    source["objects"][1]["tone"] = json!(0.93);
    save(&file, source.clone());
    cli(
        &root,
        &[
            "render",
            "screen.json",
            "--out",
            "renamed.png",
            "--appearance",
            "minimal",
        ],
    );
    equal(root.join("open-minimal.png"), root.join("renamed.png"));
    // A thin screen covers the whole figure. Limbs must not be overlaid in 2D.
    source["objects"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"box","id":"s","center":[0.,1.,2.2],"size":[1.25,2.,0.008]}));
    save(&file, source);
    let mut report = json!({});
    for level in ["minimal", "pose", "structure", "director", "action"] {
        cli(
            &root,
            &[
                "render",
                "screen.json",
                "--out",
                &format!("closed-{level}.png"),
                "--appearance",
                level,
            ],
        );
        let dark = |name: &str| {
            if matches!(level, "director" | "action") {
                return pixels::actor_pixels(&root.join(format!("{name}-{level}.png")));
            }
            pixels::gray(&root.join(format!("{name}-{level}.png")), 1280, 720)
                .into_iter()
                .filter(|&p| p < 95)
                .count()
        };
        let visible = dark("open");
        let occluded = dark("closed");
        assert!(
            visible > 8500 && occluded == 0,
            "{level} open {visible}, closed {occluded}"
        );
        report[level] = json!({"visible":visible,"occluded":occluded});
    }
    save(root.join("occlusion-report.json"), report);
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn turn_orbit_frame_sequence_and_subframe_stills() {
    let root = folder();
    fs::write(
        root.join("orbit.json"),
        include_bytes!("../../../../examples/motion-study.json"),
    )
    .unwrap();
    let m = cli(
        &root,
        &[
            "animate",
            "orbit.json",
            "--appearance",
            "minimal",
            "--out",
            "orbit",
            "--keep-frames",
        ],
    );
    assert_eq!(m["frame_count"], 120);
    assert_eq!(m["appearance"], "minimal");
    assert_eq!(
        fs::read_dir(root.join("orbit/frames")).unwrap().count(),
        120
    );
    let mut unique = std::collections::BTreeSet::new();
    for i in [0, 27, 60, 72, 79, 85, 119] {
        let file = format!("orbit/frames/frame_{i:06}.png");
        let sample = cli(
            &root,
            &[
                "render",
                "orbit.json",
                "--appearance",
                "minimal",
                "--frame",
                &i.to_string(),
                "--out",
                "orbit-preview.png",
            ],
        );
        assert_eq!(sample["sample"]["frame"], i);
        equal(root.join(&file), root.join("orbit-preview.png"));
        unique.insert(crc32fast::hash(&fs::read(root.join(file)).unwrap()));
    }
    assert_eq!(unique.len(), 7);
    cli(
        &root,
        &[
            "reference",
            "orbit.json",
            "--all",
            "--time",
            "3.136",
            "--out",
            "turn",
        ],
    );
    let original = get(root.join("turn/clay/manifest.json"));
    for level in LEVELS {
        let v = get(root.join(format!("turn/{level}/manifest.json")));
        assert_eq!(v["sample"], original["sample"]);
        assert_eq!(v["sample"]["time_s"], 3.136);
        assert_eq!(v["sample"]["motions"][0]["action"], "turn");
    }
    save(
        root.join("turn-report.json"),
        pixels::compare(&root.join("turn")),
    );
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn cli_preview_overrides_and_cached_movies_are_isolated_by_level() {
    let root = folder();
    let origin = cli(
        &root,
        &[
            "build",
            "--intent",
            &example("through.intent.json"),
            "--request-id",
            "begin",
            "--appearance",
            "minimal",
            "--video",
            "--out",
            "through",
        ],
    );
    assert_eq!(origin["scene_id"], intent("through")["id"]);
    assert_eq!(origin["appearance"], "minimal");
    let mut seen = std::collections::BTreeSet::new();
    let mut levels = json!({});
    for level in ["minimal", "pose", "clay", "director", "action"] {
        let req = [
            "reference",
            "through",
            "--revision",
            "1",
            "--appearance",
            level,
            "--video",
            "--reuse",
        ];
        let first = cli(&root, &req);
        assert_eq!(first["appearance"], level);
        assert_eq!(first, cli(&root, &req));
        let dir = PathBuf::from(first["directory"].as_str().unwrap());
        assert!(seen.insert(dir.clone()));
        let out = format!("through-{level}.png");
        let preview = cli(
            &root,
            &[
                "render",
                "through",
                "--revision",
                "1",
                "--appearance",
                level,
                "--out",
                &out,
            ],
        );
        assert_eq!(preview["appearance"], level);
        equal(root.join(out), dir.join("preview.png"));
        equal(
            dir.join("trajectory.jsonl"),
            root.join("through/rev-000001/video/trajectory.jsonl"),
        );
        levels[level] = json!({"frames":first["frame_count"],"cached":true,"preview_matched":true});
    }
    let current = cli(&root, &["reference", "through", "--video", "--reuse"]);
    assert_eq!(current["appearance"], "minimal");
    assert_eq!(cli(&root, &["query", "through"])["revision"], 1);
    let plan = cli(
        &root,
        &[
            "render",
            "through",
            "--plan-view",
            "--out",
            "through-plan.png",
        ],
    );
    assert_eq!(plan["appearance"], "minimal");
    equal(
        root.join("through-plan.png"),
        root.join("through/rev-000001/plan.png"),
    );
    // Compare the published top view against the independently sampled 3D pose.
    let doc =
        eirru_core::Document::parse(&fs::read(root.join("through/rev-000001/scene.json")).unwrap())
            .unwrap();
    let eirru_core::Document::Animated(animation) = doc else {
        panic!()
    };
    let scene = animation
        .sample_frame(animation.preview_frame())
        .unwrap()
        .scene;
    assert!(scene.motions().any(|m| m.id == "actor" && m.pose.is_some()));
    let camera = serde_json::from_value(plan["camera"].clone()).unwrap();
    let overhead = scene.reframe(camera, 960, 640).unwrap();
    let mut bytes = vec![];
    eirru_render::Renderer::new()
        .unwrap()
        .render_with(&overhead, eirru_core::Appearance::Minimal)
        .unwrap()
        .write_png(&mut bytes)
        .unwrap();
    assert!(bytes == fs::read(root.join("through/rev-000001/plan.png")).unwrap());
    let path = root.join("through/export-000001-pose/manifest.json");
    let mut invalid = get(&path);
    invalid["appearance"] = json!("minimal");
    save(&path, invalid.clone());
    let rejected = failure(
        &root,
        &[
            "reference",
            "through",
            "--video",
            "--reuse",
            "--appearance",
            "pose",
        ],
    );
    assert_eq!(rejected["code"], "INVALID_EXPORT");
    invalid["appearance"] = json!("pose");
    save(&path, invalid);
    save(root.join("cache-report.json"), levels);
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn default_video_is_director_and_one_off_exports_leave_the_source_untouched() {
    let root = folder();
    let original = include_bytes!("../../../../examples/motion-study.json");
    let mut doc: Value = serde_json::from_slice(original).unwrap();
    doc["output"]["width"] = json!(320);
    doc["output"]["height"] = json!(180);
    doc["timeline"]["fps"] = json!(8);
    let src = root.join("short.json");
    save(&src, doc);
    let data = fs::read(&src).unwrap();
    let record = cli(
        &root,
        &[
            "reference",
            "short.json",
            "--video",
            "--out",
            "default-movie",
        ],
    );
    assert_eq!(record["appearance"], "director");
    assert_eq!(record["frame_count"], 40);
    assert_eq!(record["fps"], 8);
    assert_eq!(record["duration_s"], 5.);
    assert_eq!(record["time_s"], 1.125);
    assert_eq!(record["outputs"][0]["video"], "reference.mp4");
    assert!(root.join("default-movie/reference.mp4").is_file());
    cli(
        &root,
        &[
            "render",
            "short.json",
            "--frame",
            "9",
            "--appearance",
            "director",
            "--out",
            "independent.png",
        ],
    );
    equal(
        root.join("independent.png"),
        root.join("default-movie/preview.png"),
    );
    equal(&src, root.join("default-movie/scene.json"));
    assert!(fs::read(&src).unwrap() == data);
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn a_portable_page_embeds_exact_assets_without_scene_data_in_the_script() {
    let root = folder();
    let mut scene: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/motion-study.json")).unwrap();
    scene["output"] = json!({"pass":"clay","width":320,"height":180});
    scene["timeline"]["fps"] = json!(4);
    scene["id"] = json!("shot</script><test>");
    save(root.join("portable.json"), scene);
    let note = "保留中文和 </script><test>、{{ARCHIVE}} 等原文";
    for video in [false, true] {
        let folder = if video {
            "portable-clip"
        } else {
            "portable-still"
        };
        let mut args = vec![
            "reference",
            "portable.json",
            "--note",
            note,
            "--out",
            folder,
            "--all",
            "--portable",
        ];
        if video {
            args.push("--video");
        }
        let result = cli(&root, &args);
        assert_eq!(result["portable"], true);
        let dir = root.join(folder);
        let html = fs::read_to_string(dir.join("compare.html")).unwrap();
        assert!(!html.contains("</script><test>"));
        let prompts = review_prompts(&html);
        assert_eq!(prompts["director"]["text"], result["prompt"]);
        for p in prompts.as_object().unwrap().values() {
            for key in ["text", "short_text"] {
                assert!(p[key].as_str().unwrap().ends_with(note));
            }
        }
        let archive = html
            .split_once("const archive=")
            .unwrap()
            .1
            .split_once(";\n")
            .unwrap()
            .0;
        let entries: Value = serde_json::from_str(archive).unwrap();
        let entries = entries.as_object().unwrap();
        assert_eq!(entries.len(), if video { 14 } else { 8 });
        for level in LEVELS {
            assert!(entries.contains_key(&format!("{level}/preview.png")));
            assert_eq!(
                entries.contains_key(&format!("{level}/reference.mp4")),
                video
            );
        }
        for (name, data) in entries {
            let bytes = STANDARD.decode(data.as_str().unwrap()).unwrap();
            assert!(
                bytes == fs::read(dir.join(name)).unwrap(),
                "{name} not embedded correctly"
            );
        }
    }
}
