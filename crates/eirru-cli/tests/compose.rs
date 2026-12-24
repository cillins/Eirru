//! Native film editing. Run the ignored cases on a renderer with FFmpeg via
//! scripts/accept-animation.sh. The other tests need only a compiled CLI.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");
const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/agent/");
const STILL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/agent/scene.json"
);
const DOORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/agent/sliding-doors.model.json"
);

fn run(root: &Path, args: &[&str], status: i32, offline: bool) -> Value {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(root).arg("--json").args(args);
    if offline {
        cmd.env("PATH", "");
    }
    if args.contains(&"--dry-run") || args.contains(&"--check") {
        cmd.env("WGPU_BACKEND", "webgpu");
    }
    let out = cmd.output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(status),
        "{args:?} {text} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(text.lines().count(), 1);
    let reply: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reply["op"], args[0]);
    assert_eq!(reply["ok"], status == 0);
    reply[if status == 0 { "result" } else { "error" }].clone()
}

fn save(root: &Path, plan: &Value) {
    fs::write(root.join("film.json"), serde_json::to_vec(plan).unwrap()).unwrap();
}

fn read(path: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn still_plan() -> Value {
    json!({"schema":"eirru.compose/1","fps":8,"output":{"width":160,"height":90},
    "scenes":{"A":read(STILL),"B":DOORS},
    "shots":[
        {"scene":"A","duration_s":1,"intent":"空庭"},
        {"scene":"B","shot":2,"duration_s":1,"transition":{"type":"dissolve","duration_s":0.375}},
        {"scene":"A","duration_s":1,"transition":{"type":"fade_black","duration_s":0.375}},
        {"scene":"B","shot":1,"speed":2,"transition":{"type":"cut"}}
    ]})
}

#[test]
fn advertised_plan_has_six_precise_shots_and_relative_sources() {
    let dir = tempfile::tempdir().unwrap();
    let caps = run(dir.path(), &["capabilities"], 0, true);
    let api = &caps["composition"];
    assert_eq!(api["native"], true);
    assert_eq!(api["preview"]["flag"], "--frame");
    assert_eq!(api["preview"]["requires_encoder"], false);
    assert_eq!(api["preview"]["frame_numbering"], 0);
    assert_eq!(api["schema"], "eirru.compose/1");
    assert_eq!(api["default_transition"], "cut");
    assert_eq!(api["manual_transitions"], json!(["dissolve", "fade_black"]));
    assert!(api["example_shot"].get("transition").is_none());
    assert!(
        api["options"]
            .as_array()
            .unwrap()
            .contains(&json!("--cuts-only"))
    );
    let root = Path::new(EXAMPLES).join("../../");
    let plan = root.join(api["example"].as_str().unwrap());
    assert!(
        root.join(api["preview"]["example_png"].as_str().unwrap())
            .is_file()
    );
    for shot in read(&plan)["shots"].as_array().unwrap() {
        assert!(shot.get("transition").is_none());
    }
    let report = run(
        dir.path(),
        &["compose", plan.to_str().unwrap(), "--check"],
        0,
        true,
    );
    assert_eq!(report["frame_count"], 312);
    assert_eq!(report["overlap_frames"], 0);
    assert_eq!(report["duration_s"], 13.0);
    assert_eq!(report["scene_count"], 3);
    assert_eq!(report["shot_count"], 6);
    let boundaries = [0, 72, 120, 168, 204, 252, 312];
    for (i, pair) in boundaries.windows(2).enumerate() {
        let shot = &report["shots"][i];
        assert_eq!(shot["start_frame"], pair[0]);
        assert_eq!(shot["end_frame"], pair[1]);
        assert_eq!(shot["transition"]["type"], "cut");
        assert_eq!(shot["transition"]["frames"], 0);
        let expected = if i == 0 {
            json!([])
        } else {
            json!([pair[0] - 1, pair[0]])
        };
        assert_eq!(shot["transition"]["preview_frames"], expected);
    }
    assert_eq!(
        api["preview"]["example_frame"],
        report["shots"][1]["start_frame"]
    );
    let manual = root.join(api["transition_example"].as_str().unwrap());
    let forced = run(
        dir.path(),
        &[
            "compose",
            manual.to_str().unwrap(),
            "--cuts-only",
            "--dry-run",
        ],
        0,
        true,
    );
    assert_eq!(forced, report);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn explicit_dissolve_and_fade_keep_the_original_director_preview() {
    let dir = tempfile::tempdir().unwrap();
    let plan = Path::new(EXAMPLES).join("arrival-transitions.compose.json");
    let report = run(
        dir.path(),
        &["compose", plan.to_str().unwrap(), "--dry-run"],
        0,
        true,
    );
    assert_eq!(report["frame_count"], 288);
    assert_eq!(report["overlap_frames"], 24);
    assert_eq!(report["duration_s"], 12.0);
    assert_eq!(report["scene_count"], 3);
    assert_eq!(report["shot_count"], 6);
    let transitions = |i: usize| &report["shots"][i]["transition"];
    assert_eq!(transitions(0)["preview_frames"], json!([]));
    assert_eq!(transitions(1)["type"], "dissolve");
    assert_eq!(transitions(1)["preview_frames"], json!([62, 65, 69]));
    assert_eq!(transitions(1)["start_frame"], 60);
    assert_eq!(transitions(1)["end_frame"], 72);
    assert_eq!(transitions(2)["preview_frames"], json!([107, 108]));
    assert_eq!(transitions(4)["type"], "fade_black");
    assert_eq!(transitions(4)["preview_frames"], json!([182, 185, 189]));
    assert_eq!(report["shots"][4]["source_shot"], 3);
    assert_eq!(report["shots"][4]["source_in_s"], 7.5);
    assert_eq!(
        report["shots"][5]["intent"],
        read(Path::new(EXAMPLES).join("river-station.model.json"))["steps"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["timeline"]["shots"][3]["intent"]
    );
    assert_eq!(report["appearance"], "director");
    assert_eq!(report["dry_run"], true);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn reordered_cuts_trims_rates_and_stills_use_one_output_clock() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = still_plan();
    plan["shots"][1]["in_s"] = json!(0.25);
    save(dir, &plan);
    let report = run(
        dir,
        &[
            "compose",
            "film.json",
            "--dry-run",
            "--appearance",
            "minimal",
        ],
        0,
        true,
    );
    assert_eq!(report["appearance"], "minimal");
    assert_eq!(report["frame_count"], 26);
    assert_eq!(report["duration_s"], 3.25);
    let shots = report["shots"].as_array().unwrap();
    for (shot, (start, end)) in shots.iter().zip([(0, 8), (5, 13), (10, 18), (18, 26)]) {
        assert_eq!(shot["start_frame"], start);
        assert_eq!(shot["end_frame"], end);
        assert_eq!(shot["frame_count"], 8);
    }
    assert_eq!(shots[1]["source_in_s"], 2.25);
    assert_eq!(shots[3]["speed"], 2.0);
    assert_eq!(shots[3]["source_in_s"], 0.0);
    assert_eq!(shots[0]["intent"], "空庭");
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
}

#[test]
fn stdin_plan_compiles_intents_and_mixed_frame_rates_without_external_tools() {
    let tmp = tempfile::tempdir().unwrap();
    let plan = json!({
        "schema":"eirru.compose/1","fps":25,
        "scenes":{"门":read(Path::new(EXAMPLES).join("../language/doorway.intent.json")),"doors":DOORS},
        "shots":[{"scene":"doors","shot":1,"speed":1.5},{"scene":"门"}]
    });
    let mut p = Command::new(BIN)
        .current_dir(tmp.path())
        .env("PATH", "")
        .env("WGPU_BACKEND", "webgpu")
        .args(["--json", "compose", "-", "--dry-run"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin
        .take()
        .unwrap()
        .write_all(plan.to_string().as_bytes())
        .unwrap();
    let out = p.wait_with_output().unwrap();
    let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(out.status.success(), "{reply}");
    assert_eq!(reply["result"]["frame_count"], 84);
    assert_eq!(reply["result"]["shots"][0]["frame_count"], 34);
    assert_eq!(reply["result"]["output"]["width"], 1280);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}

#[test]
fn malformed_edits_are_rejected_before_any_files_are_published() {
    let dir = tempfile::tempdir().unwrap();
    for (pointer, value, code) in [
        ("/schema", json!("eirru.compose/2"), "INVALID_SCHEMA"),
        ("/fps", json!(0), "INVALID_FPS"),
        ("/shots", json!([]), "INVALID_COMPOSITION"),
        ("/shots/0/id", json!("shot_02"), "DUPLICATE_ID"),
        ("/shots/0/scene", json!("gone"), "UNKNOWN_SCENE"),
        (
            "/shots/0",
            json!({"scene":"A","shot":1}),
            "ANIMATION_REQUIRED",
        ),
        ("/shots/0/duration_s", json!(0.3), "INVALID_DURATION"),
        ("/shots/0/duration_s", json!(0.0), "INVALID_DURATION"),
        ("/shots/0/duration_s", json!(900), "EXPORT_LIMIT"),
        ("/shots/1/shot", json!(0), "SHOT_OUT_OF_RANGE"),
        ("/shots/1/shot", json!(3), "SHOT_OUT_OF_RANGE"),
        (
            "/shots/1/transition/duration_s",
            json!(1.0),
            "INVALID_TRANSITION",
        ),
        (
            "/shots/1/transition/type",
            json!("random"),
            "INVALID_COMPOSITION",
        ),
        (
            "/shots/1/transition",
            json!({"type":"cut","duration_s":1}),
            "INVALID_COMPOSITION",
        ),
        (
            "/shots/1/transition/duration_s",
            json!(0.23),
            "INVALID_DURATION",
        ),
        (
            "/shots/1",
            json!({"scene":"B","shot":2,"in_s":-0.1}),
            "TIME_OUT_OF_RANGE",
        ),
        ("/shots/1/duration_s", json!(2.125), "TIME_OUT_OF_RANGE"),
        (
            "/shots/1",
            json!({"scene":"B","in_s":1,"speed":0}),
            "INVALID_SPEED",
        ),
        (
            "/shots/1",
            json!({"scene":"B","duraton_s":1}),
            "INVALID_COMPOSITION",
        ),
        (
            "/shots/2/transition/duration_s",
            json!(0.625),
            "INVALID_TRANSITION",
        ),
        (
            "/shots/0",
            json!({"scene":"A","transition":{"type":"fade_black","duration_s":0.5}}),
            "INVALID_TRANSITION",
        ),
        ("/output/width", json!(123), "VIDEO_DIMENSIONS"),
        ("/output/height", json!(99999), "INVALID_RESOLUTION"),
    ] {
        let mut plan = still_plan();
        // A missing leaf is added explicitly, other pointers must exist.
        if pointer == "/shots/0/id" {
            plan["shots"][0]["id"] = value;
        } else {
            *plan.pointer_mut(pointer).unwrap() = value;
        }
        save(dir.path(), &plan);
        let error = run(
            dir.path(),
            &["compose", "film.json", "--out", "film"],
            2,
            true,
        );
        assert_eq!(error["code"], code, "{pointer}: {error}");
        assert!(error["path"].is_string());
        assert!(!dir.path().join("film").exists());
    }
}

#[test]
fn failures_identify_source_and_never_replace_output_or_history() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let mut plan = still_plan();
    plan["scenes"]["A"] = json!("missing file.json");
    save(dir, &plan);
    let error = run(dir, &["compose", "film.json", "--dry-run"], 4, true);
    assert_eq!(error["code"], "READ_ERROR");
    assert!(error["path"].as_str().unwrap().contains("scenes.A"));
    plan["scenes"]["A"] = json!({"schema":"eirru.model/1","steps":[{"id":"a","op":"not_a_shape"}]});
    save(dir, &plan);
    let error = run(dir, &["compose", "film.json", "--dry-run"], 2, true);
    assert!(error["path"].as_str().unwrap().starts_with("scenes.A."));
    save(dir, &still_plan());
    fs::create_dir(dir.join("out")).unwrap();
    fs::write(dir.join("out/reference.mp4"), "existing").unwrap();
    fs::write(dir.join("out/.eirru"), "").unwrap();
    for out in ["out", "out/rev-000001/film", "film.json"] {
        let err = run(dir, &["compose", "film.json", "--out", out], 2, true);
        assert_eq!(err["code"], "OUTPUT_CONFLICT");
    }
    assert_eq!(
        fs::read(dir.join("out/reference.mp4")).unwrap(),
        b"existing"
    );
    assert!(!dir.join("out/rev-000001").exists());
    for args in [
        vec!["compose", "film.json"],
        vec!["compose", "film.json", "--out", "new", "--dry-run"],
        vec![
            "compose",
            "film.json",
            "--out",
            "new",
            "--keep-frames",
            "--frames-only",
        ],
    ] {
        assert_eq!(run(dir, &args, 2, true)["code"], "INVALID_ARGUMENTS");
    }
}

#[test]
fn frame_errors_never_open_a_device_or_overwrite_inputs_and_project_history() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    save(dir, &still_plan());
    let input = fs::read(dir.join("film.json")).unwrap();
    let err = run(
        dir,
        &[
            "compose",
            "film.json",
            "--frame",
            "26",
            "--out",
            "new/image.png",
        ],
        2,
        true,
    );
    assert_eq!(err["code"], "FRAME_OUT_OF_RANGE");
    assert_eq!(err["path"], "frame");
    assert!(!dir.join("new").exists());
    for flag in [
        "--dry-run",
        "--check",
        "--split-shots",
        "--frames-only",
        "--keep-frames",
    ] {
        let err = run(
            dir,
            &[
                "compose",
                "film.json",
                "--frame",
                "5",
                "--out",
                "new.png",
                flag,
            ],
            2,
            true,
        );
        assert_eq!(err["code"], "INVALID_ARGUMENTS");
    }
    assert_eq!(
        run(dir, &["compose", "film.json", "--frame", "0"], 2, true)["code"],
        "INVALID_ARGUMENTS"
    );
    fs::write(dir.join("prior.png"), "previous").unwrap();
    fs::create_dir(dir.join("project")).unwrap();
    fs::write(dir.join("project/.eirru"), "").unwrap();
    for path in [
        "film.json",
        "prior.png",
        "project",
        "project/rev-000001/frame.png",
    ] {
        assert_eq!(
            run(
                dir,
                &["compose", "film.json", "--frame", "5", "--out", path],
                2,
                true
            )["code"],
            "OUTPUT_CONFLICT"
        );
    }
    assert_eq!(input, fs::read(dir.join("film.json")).unwrap());
    assert_eq!(fs::read(dir.join("prior.png")).unwrap(), b"previous");
    assert!(!dir.join("project/rev-000001").exists());
    assert!(!dir.join("new.png").exists());
}

#[test]
fn preview_hints_are_distinct_and_in_range_for_short_overlaps() {
    let tmp = tempfile::tempdir().unwrap();
    let mut plan = still_plan();
    plan["shots"][1]["transition"]["duration_s"] = json!(0.125);
    plan["shots"][2]["transition"]["duration_s"] = json!(0.25);
    save(tmp.path(), &plan);
    let data = run(tmp.path(), &["compose", "film.json", "--dry-run"], 0, true);
    assert_eq!(data["shots"][1]["transition"]["preview_frames"], json!([7]));
    assert_eq!(
        data["shots"][2]["transition"]["preview_frames"],
        json!([13, 14])
    );
}

fn pixels(path: impl AsRef<Path>) -> Vec<u8> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).unwrap()))
        .read_info()
        .unwrap();
    let mut data = vec![0; decoder.output_buffer_size().unwrap()];
    let info = decoder.next_frame(&mut data).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type),
        (160, 90, png::ColorType::Rgba)
    );
    data
}

#[test]
#[ignore = "requires a real renderer, ffmpeg and ffprobe"]
fn master_and_four_raw_shots_have_exact_transition_pixels_and_verified_media() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = still_plan();
    plan["scenes"]["B"] = read(DOORS);
    let steps = plan["scenes"]["B"]["steps"].as_array_mut().unwrap();
    let scene = steps.last_mut().unwrap();
    scene["output"] = json!({"width":160,"height":90,"pass":"clay"});
    fs::write(dir.join("doors.json"), plan["scenes"]["B"].to_string()).unwrap();
    plan["scenes"]["B"] = json!("doors.json");
    save(dir, &plan);
    fs::create_dir(dir.join("result")).unwrap();
    let report = run(
        dir,
        &[
            "compose",
            "film.json",
            "--out",
            "result",
            "--split-shots",
            "--keep-frames",
        ],
        0,
        false,
    );
    let dest = dir.join("result");
    let manifest = read(dest.join("manifest.json"));
    assert_eq!(report["source_crc32"], manifest["source_crc32"]);
    assert_eq!(manifest["encoding"]["probe"]["nb_read_frames"], "26");
    assert_eq!(manifest["encoding"]["probe"]["duration"], "3.250000");
    assert_eq!(manifest["encoding"]["probe"]["avg_frame_rate"], "8/1");
    assert_eq!(fs::read_dir(dest.join("frames")).unwrap().count(), 26);
    for (i, shot) in manifest["shots"].as_array().unwrap().iter().enumerate() {
        let subdir = dest.join(format!("shots/{:02}", i + 1));
        assert_eq!(shot["encoding"]["probe"]["nb_read_frames"], "8");
        assert_eq!(fs::read_dir(subdir.join("frames")).unwrap().count(), 8);
        for key in ["first", "last", "prompt", "video"] {
            assert!(dest.join(shot["paths"][key].as_str().unwrap()).is_file());
        }
    }
    let frame = |slot: usize, i: usize| {
        let root = if slot == 0 {
            dest.clone()
        } else {
            dest.join(format!("shots/{slot:02}"))
        };
        pixels(root.join(format!("frames/frame_{i:06}.png")))
    };
    let a = frame(1, 0);
    assert_eq!(a, frame(0, 0));
    assert_ne!(a, frame(2, 0));
    assert_ne!(frame(2, 0), frame(2, 7));
    assert_eq!(frame(0, 4), frame(1, 4));
    for k in 0..3 {
        let b = frame(2, k);
        let actual = frame(0, 5 + k);
        for (offset, &v) in actual.iter().enumerate() {
            assert_eq!(
                usize::from(v),
                (usize::from(a[offset]) * (3 - k) + usize::from(b[offset]) * (k + 1) + 2) / 4
            );
        }
    }
    assert_eq!(frame(0, 8), frame(2, 3));
    assert!(
        frame(0, 11)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 0, 0, 255])
    );
    assert_eq!(frame(0, 13), frame(3, 3));
    assert_eq!(frame(0, 17), frame(3, 7));
    assert_eq!(frame(0, 18), frame(4, 0));
    assert_eq!(frame(0, 25), frame(4, 7));
    // Selection starts at source frame 48. In shot four, sampling at
    // double speed and 8 fps advances 6 frames on the 24 fps input.
    run(
        dir,
        &["model", "batch", "doors.json", "--out", "expanded.json"],
        0,
        true,
    );
    for (slot, k, index) in [(2, 0, "48"), (2, 5, "63"), (4, 7, "42")] {
        let name = format!("sample-{index}.png");
        run(
            dir,
            &[
                "render",
                "expanded.json",
                "--frame",
                index,
                "--appearance",
                "director",
                "--out",
                &name,
            ],
            0,
            true,
        );
        assert_eq!(pixels(dir.join(name)), frame(slot, k));
    }
    fs::remove_file(dir.join("doors.json")).unwrap();
    fs::remove_file(dir.join("film.json")).unwrap();
    let replay = run(
        dir,
        &[
            "compose",
            "result/composition.json",
            "--frames-only",
            "--out",
            "replay",
        ],
        0,
        true,
    );
    assert_eq!(replay["source_crc32"], report["source_crc32"]);
    assert!(replay["paths"]["video"].is_null());
    for i in 0..26 {
        assert_eq!(
            pixels(dir.join(format!("replay/frames/frame_{i:06}.png"))),
            frame(0, i)
        );
    }
}

#[test]
#[ignore = "requires a real renderer"]
fn failed_encoder_leaves_no_partial_film_and_odd_sized_frames_need_no_tools() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = still_plan();
    plan["shots"] = json!([{"scene":"A","duration_s":0.125}]);
    save(dir, &plan);
    let err = run(dir, &["compose", "film.json", "--out", "missing"], 4, true);
    assert_eq!(err["code"], "ENCODER_UNAVAILABLE");
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    assert!(!dir.join("missing").exists());
    plan["output"]["width"] = json!(159);
    save(dir, &plan);
    let result = run(
        dir,
        &["compose", "film.json", "--frames-only", "--out", "png"],
        0,
        true,
    );
    assert_eq!(result["frame_count"], 1);
    assert_eq!(
        fs::read(dir.join("png/first.png")).unwrap(),
        fs::read(dir.join("png/last.png")).unwrap()
    );
    assert!(!dir.join("png/reference.mp4").exists());
    let preview = run(
        dir,
        &[
            "compose",
            "film.json",
            "--frame",
            "0",
            "--out",
            "sample.png",
        ],
        0,
        true,
    );
    assert_eq!(preview["output"]["width"], 159);
    assert_eq!(
        fs::read(dir.join("sample.png")).unwrap(),
        fs::read(dir.join("png/first.png")).unwrap()
    );
}

#[test]
fn repeated_scene_names_and_trailing_data_cannot_silently_change_the_plan() {
    let dir = tempfile::tempdir().unwrap();
    for (input,code) in [
        (r#"{"schema":"eirru.compose/1","scenes":{"a":"one.json","a":"two.json"},"shots":[{"scene":"a"}]}"#.to_owned(),"INVALID_COMPOSITION"),
        (format!("{} {{}}",still_plan()),"INVALID_JSON"),
    ]{
        fs::write(dir.path().join("film.json"),input).unwrap();
        let err=run(dir.path(),&["compose","film.json","--dry-run"],2,true);
        assert_eq!(err["code"],code);
    }
}

#[test]
#[ignore = "requires a real renderer, no encoder"]
fn seek_to_every_frame_matches_lossless_export_including_trims_cuts_and_both_fades() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = still_plan();
    plan["shots"][1]["in_s"] = json!(0.25);
    plan["shots"][1]["speed"] = json!(1.5);
    save(dir, &plan);
    run(
        dir,
        &[
            "compose",
            "film.json",
            "--frames-only",
            "--out",
            "full",
            "--appearance",
            "minimal",
        ],
        0,
        true,
    );
    // Reverse order and alternate between source and standalone plan. No
    // frame may depend on the output of an earlier preview or video encoder.
    for n in (0..26).rev() {
        let out = format!("single frames/{n}.png");
        let input = if n % 2 == 0 {
            "film.json"
        } else {
            "full/composition.json"
        };
        let report = run(
            dir,
            &[
                "compose",
                input,
                "--frame",
                &n.to_string(),
                "--appearance",
                "minimal",
                "--out",
                &out,
            ],
            0,
            true,
        );
        assert_eq!(report["frame"], n);
        assert_eq!(report["time_s"], n as f64 / 8.);
        assert_eq!(report["appearance"], "minimal");
        assert_eq!(report["path"], out);
        assert_eq!(
            pixels(dir.join(&out)),
            pixels(dir.join(format!("full/frames/frame_{n:06}.png"))),
            "frame {n}"
        );
        let transition = &report["transition"];
        let shots = report["shots"].as_array().unwrap();
        match n {
            5..=7 => {
                assert_eq!(transition["type"], "dissolve");
                assert_eq!(transition["offset"], n - 5);
                assert_eq!(shots[0]["local_frame"], n);
                assert_eq!(shots[1]["local_frame"], n - 5);
                assert_eq!(shots[1]["source_time_s"], 2.25 + (n - 5) as f64 * 1.5 / 8.);
                assert_eq!(transition["weights"]["incoming"], (n - 4) as f64 / 4.);
            }
            10..=12 => {
                assert_eq!(transition["type"], "fade_black");
                assert_eq!(
                    transition["weights"]["black"],
                    if n == 11 { 1. } else { 0.5 }
                );
                assert_eq!(shots[0]["index"], 2);
                assert_eq!(shots[1]["index"], 3);
            }
            18 => {
                assert_eq!(transition["type"], "cut");
                assert_eq!(shots.len(), 1);
                assert_eq!(shots[0]["index"], 4);
                assert_eq!(shots[0]["local_frame"], 0);
            }
            _ => {
                assert!(transition.is_null());
                assert_eq!(shots.len(), 1);
            }
        }
    }
    assert_eq!(fs::read_dir(dir.join("single frames")).unwrap().count(), 26);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
}

#[test]
#[ignore = "requires a real renderer, no encoder"]
fn cuts_only_preserves_all_shot_frames_and_replays_without_the_flag() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let original = still_plan();
    save(dir, &original);
    let report = run(
        dir,
        &[
            "compose",
            "film.json",
            "--cuts-only",
            "--frames-only",
            "--split-shots",
            "--out",
            "clean",
        ],
        0,
        true,
    );
    assert_eq!(report["overlap_frames"], 0);
    assert_eq!(report["frame_count"], 32);
    assert_eq!(read(dir.join("film.json")), original);
    let clean = dir.join("clean");
    let prompt = fs::read_to_string(clean.join("prompt.txt")).unwrap();
    assert_eq!(prompt.matches("硬切").count(), 3);
    assert!(!prompt.contains("叠化") && !prompt.contains("淡黑"));
    let replay = run(
        dir,
        &["compose", "clean/composition.json", "--dry-run"],
        0,
        true,
    );
    assert_eq!(replay["source_crc32"], report["source_crc32"]);
    assert_eq!(replay["frame_count"], 32);
    assert_eq!(replay["overlap_frames"], 0);
    for n in 0..32 {
        let index = 1 + n / 8;
        let local = n % 8;
        let master = pixels(clean.join(format!("frames/frame_{n:06}.png")));
        let raw = pixels(clean.join(format!("shots/{index:02}/frames/frame_{local:06}.png")));
        assert_eq!(master, raw, "frame {n}");
        if local == 0 && n > 0 {
            let name = format!("cut-{n}.png");
            let single = run(
                dir,
                &[
                    "compose",
                    "film.json",
                    "--cuts-only",
                    "--frame",
                    &n.to_string(),
                    "--out",
                    &name,
                ],
                0,
                true,
            );
            assert_eq!(single["frame_count"], 32);
            assert_eq!(single["transition"]["type"], "cut");
            assert_eq!(single["shots"].as_array().unwrap().len(), 1);
            assert_eq!(single["shots"][0]["index"], index);
            assert_eq!(single["shots"][0]["local_frame"], 0);
            assert_eq!(pixels(dir.join(name)), master);
        }
    }
}

// A six-decimal cut and trim land on frame 5. The wing fits the wide source
// but gets cropped by the square master. Master frame 5 blends both takes.
fn wing_plan() -> Value {
    let flight = json!({
        "schema":"director.animation/0.3","id":"flight","revision":1,"seed":1,
        "camera":{"eye":[0,0,5],"target":[0,0,0],"up":[0,1,0],"fov_y_deg":90,"near":0.1,"far":100},
        "output":{"width":200,"height":100,"pass":"clay"},
        "objects":[{"kind":"box","id":"wing","center":[0,0,0],"size":[2,0.1,1]}],
        "timeline":{"duration_s":0.5,"fps":24,
          "camera":{"mode":"keyframes","keys":[
              {"time_s":0,"eye":[0,0,5],"target":[0,0,0]},
              {"time_s":0.208333,"eye":[0,0,5],"target":[0,0,0],"cut":true}
          ]},
          "shots":[{"start_frame":0,"intent":"takeoff","subjects":["wing"]},
                   {"start_frame":5,"intent":"bank","subjects":["wing"]}],
          "transforms":[{"target":"wing","keys":[
              {"time_s":0,"interpolation":"step"},{"time_s":0.208333,"at":[4.4,0,0]}
          ]}]}
    });
    json!({"schema":"eirru.compose/1","fps":24,"output":{"width":100,"height":100},
    "scenes":{"bay":flight},"shots":[
       {"scene":"bay","duration_s":0.125},
       {"scene":"bay","in_s":0.208333,"duration_s":0.125,"speed":2},
       {"scene":"bay","shot":2,"in_s":0.041667,"duration_s":0.125,
        "transition":{"type":"dissolve","duration_s":0.041667}}
    ]})
}

#[test]
fn framing_checks_use_the_master_clock_and_output_aspect_without_a_gpu() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut plan = wing_plan();
    save(dir, &plan);
    let result = run(dir, &["compose", "film.json", "--dry-run"], 0, true);
    assert_eq!(result["frame_count"], 8);
    let offset = result["shots"][1]["source_in_s"].as_f64().unwrap();
    assert!((offset - 5. / 24.).abs() < f64::EPSILON);
    let warnings = result["framing_warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2);
    for (w, shot, first) in [(&warnings[0], 2, 3), (&warnings[1], 3, 5)] {
        assert_eq!(w["code"], "PARTIAL_OUT_OF_FRAME");
        assert_eq!(w["part"], "wing");
        assert_eq!(w["edges"], json!(["right"]));
        assert_eq!(w["shot"], shot);
        assert_eq!(w["first_frame"], first);
        assert_eq!(w["last_frame"], first + 2);
        assert_eq!(w["affected_frames"], 3);
        assert!((w["overflow_px"].as_f64().unwrap() - 10.).abs() < 0.001);
    }
    plan["output"]["width"] = json!(200);
    save(dir, &plan);
    assert_eq!(
        run(dir, &["compose", "film.json", "--dry-run"], 0, true)["framing_warnings"],
        json!([])
    );
    plan["shots"][0]["duration_s"] = json!(0.208334);
    save(dir, &plan);
    let err = run(dir, &["compose", "film.json", "--dry-run"], 2, true);
    assert_eq!(err["path"], "shots[0].duration_s");
}

#[test]
fn validate_samples_and_whole_shot_share_decimal_cut_and_framing_results() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut scene = wing_plan()["scenes"]["bay"].take();
    scene["output"]["width"] = json!(100);
    fs::write(dir.join("shot.json"), serde_json::to_vec(&scene).unwrap()).unwrap();
    let validate = |flag, value| run(dir, &["validate", "shot.json", flag, value], 0, true);
    let data = run(
        dir,
        &[
            "validate",
            "shot.json",
            "--all-frames",
            "--appearance",
            "director",
        ],
        0,
        true,
    );
    assert_eq!(data["timeline"]["shots"][1]["start_frame"], 5);
    let w = &data["review"]["framing_warnings"][0];
    assert_eq!(w["first_frame"], 5);
    assert_eq!(w["affected_frames"], 7);
    assert_eq!(validate("--frame", "4")["framing_warnings"], json!([]));
    let frame = validate("--frame", "5");
    assert_eq!(frame["framing_warnings"][0]["affected_frames"], 1);
    assert_eq!(frame["framing_warnings"][0]["shot"], 2);
    assert_eq!(
        frame["framing_warnings"][0]["overflow_px"],
        w["overflow_px"]
    );
    assert_eq!(
        validate("--time", "0.208333")["framing_warnings"],
        frame["framing_warnings"]
    );
    let out = Command::new(BIN)
        .current_dir(dir)
        .args(["validate", "shot.json", "--all-frames"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for s in [
        "PARTIAL_OUT_OF_FRAME",
        "wing",
        "right",
        "worst frame 5",
        "10.0 px",
    ] {
        assert!(text.contains(s), "{text}");
    }
}

#[test]
#[ignore = "requires a real renderer, no encoder"]
fn framing_matches_between_dry_run_seek_and_render_including_overlap() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let plan = wing_plan();
    save(dir, &plan);
    let check = run(dir, &["compose", "film.json", "--dry-run"], 0, true);
    let film = run(
        dir,
        &["compose", "film.json", "--out", "film", "--frames-only"],
        0,
        true,
    );
    assert_eq!(film["framing_warnings"], check["framing_warnings"]);
    assert_eq!(
        read(dir.join("film/manifest.json"))["framing_warnings"],
        check["framing_warnings"]
    );
    let preview = run(
        dir,
        &[
            "compose",
            "film.json",
            "--frame",
            "5",
            "--out",
            "sample.png",
        ],
        0,
        true,
    );
    let found = preview["framing_warnings"].as_array().unwrap();
    assert_eq!(found.len(), 2);
    for (i, w) in found.iter().enumerate() {
        assert_eq!(w["shot"], i + 2);
        assert_eq!(w["first_frame"], 5);
        assert_eq!(w["affected_frames"], 1);
        assert_eq!(
            w["overflow_px"],
            check["framing_warnings"][i]["overflow_px"]
        );
    }
    assert_eq!(
        fs::read(dir.join("sample.png")).unwrap(),
        fs::read(dir.join("film/frames/frame_000005.png")).unwrap()
    );
    let mut scene = plan["scenes"]["bay"].clone();
    scene["output"]["width"] = json!(100);
    fs::write(dir.join("flight.json"), serde_json::to_vec(&scene).unwrap()).unwrap();
    let anim = run(
        dir,
        &[
            "animate",
            "flight.json",
            "--out",
            "animated",
            "--frames-only",
        ],
        0,
        true,
    );
    let report = read(dir.join("animated/validation.json"));
    assert_eq!(anim["framing_warnings"], report["framing_warnings"]);
    assert_eq!(
        anim["framing_warnings"],
        read(dir.join("animated/manifest.json"))["framing_warnings"]
    );
    assert_eq!(report["framing_warnings"][0]["affected_frames"], 7);
    let render = run(
        dir,
        &["render", "flight.json", "--frame", "5", "--out", "wing.png"],
        0,
        true,
    );
    assert_eq!(render["framing_warnings"][0]["first_frame"], 5);
    assert_eq!(render["framing_warnings"][0]["affected_frames"], 1);
}

#[test]
fn a_computed_sample_just_before_the_cut_stays_in_the_selected_shot() {
    let tmp = tempfile::tempdir().unwrap();
    let mut plan = wing_plan();
    plan["shots"] = json!([{"scene":"bay","shot":1,"speed":0.999999}]);
    save(tmp.path(), &plan);
    let r = run(tmp.path(), &["compose", "film.json", "--dry-run"], 0, true);
    assert_eq!(r["frame_count"], 6);
    // Master frame 5 approaches the cut by 0.21 microseconds, but is still
    // a calculated instant in shot 1, not a decimal representation of frame 5.
    assert_eq!(r["framing_warnings"], json!([]));
    plan["shots"][0]["in_s"] = json!(0.208333);
    save(tmp.path(), &plan);
    let err = run(tmp.path(), &["compose", "film.json", "--dry-run"], 2, true);
    assert_eq!(err["code"], "TIME_OUT_OF_RANGE");
    assert_eq!(err["path"], "shots[0].in_s");
}
