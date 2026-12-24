use super::{STUDY, get, run, save};
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};

fn study(width: u32) -> Value {
    let mut data: Value = serde_json::from_slice(STUDY).unwrap();
    data["output"]["width"] = json!(width);
    data["output"]["height"] = json!(180);
    data["timeline"] = json!({"fps":4,"duration_s":1,"preview_s":0.25,
        "clips":[{"id":"step","target":"walker","action":"walk","start_s":0,"end_s":1,"to":[-0.75,0,0]}]});
    data
}

#[test]
#[ignore = "requires a real renderer, ffmpeg and ffprobe"]
fn sequences_and_preserved_previews() {
    let temp = tempfile::tempdir().unwrap();
    let dir = env::var_os("EIRRU_VIDEO_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned())
        .join("recovery");
    fs::create_dir(&dir).unwrap();
    let empty = dir.join("empty-path");
    fs::create_dir(&empty).unwrap();
    save(dir.join("odd.json"), &study(321));
    let png = run(
        &dir,
        &["animate", "odd.json", "--frames-only", "--out", "帧 序列"],
        Some(&empty),
        0,
    );
    assert_eq!(png["frame_count"], 4);
    assert!(png["encoding"].is_null());
    assert!(!dir.join("帧 序列/reference.mp4").exists());
    assert_eq!(fs::read_dir(dir.join("帧 序列/frames")).unwrap().count(), 4);
    let prev = dir.join("帧 序列/preview.png");
    assert_eq!(
        fs::read(&prev).unwrap(),
        fs::read(dir.join("帧 序列/frames/frame_000001.png")).unwrap()
    );
    save(dir.join("tiny.json"), &study(320));
    let check_failure = |dest: &str, tools: &std::path::Path, code: &str| {
        let receipt = run(
            &dir,
            &["animate", "tiny.json", "--out", dest],
            Some(tools),
            4,
        );
        assert_eq!(receipt["code"], code);
        save(dir.join(format!("{dest}.json")), &receipt);
        let work = dir.join(dest);
        assert_eq!(get(&work.join("scene.json")), study(320));
        assert!(work.join("resolved.json").is_file());
        let preview = fs::read(work.join("preview.png")).unwrap();
        assert_eq!(&preview[..8], b"\x89PNG\r\n\x1a\n");
        for name in ["reference.mp4", "manifest.json"] {
            assert!(!work.join(name).exists());
        }
        assert!(
            fs::read_dir(work)
                .unwrap()
                .flatten()
                .all(|p| !p.file_name().to_string_lossy().starts_with('.'))
        );
    };
    check_failure("missing", &empty, "ENCODER_UNAVAILABLE");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let broken = dir.join("broken-tools");
        fs::create_dir(&broken).unwrap();
        symlink("/usr/bin/false", broken.join("ffmpeg")).unwrap();
        check_failure("encoder-exit", &broken, "ENCODE_FAILED");
        let no_probe = dir.join("no-probe");
        fs::create_dir(&no_probe).unwrap();
        let ffmpeg = env::split_paths(&env::var_os("PATH").unwrap())
            .map(|p| p.join("ffmpeg"))
            .find(|p| p.is_file())
            .unwrap();
        symlink(ffmpeg.canonicalize().unwrap(), no_probe.join("ffmpeg")).unwrap();
        check_failure("missing-probe", &no_probe, "PROBE_UNAVAILABLE");
        symlink("/usr/bin/false", no_probe.join("ffprobe")).unwrap();
        check_failure("probe-exit", &no_probe, "PROBE_FAILED");
    }
    let video = run(
        &dir,
        &[
            "animate",
            "tiny.json",
            "--keep-frames",
            "--out",
            "with frames",
        ],
        None,
        0,
    );
    assert_eq!(video["encoding"]["probe"]["nb_read_frames"], "4");
    assert_eq!(
        fs::read_dir(dir.join("with frames/frames"))
            .unwrap()
            .count(),
        4
    );
    assert_eq!(
        fs::read(dir.join("with frames/last.png")).unwrap(),
        fs::read(dir.join("with frames/frames/frame_000003.png")).unwrap()
    );
}

#[test]
#[ignore = "requires a real renderer, ffmpeg and ffprobe"]
fn split_preserves_boundary_pixels_notes_and_short_fractional_durations() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut doc = study(320);
    doc["schema"] = json!("director.animation/0.3");
    let tl = &mut doc["timeline"];
    tl["fps"] = json!(24);
    tl["duration_s"] = json!(2);
    tl["camera"] = json!({"mode":"keyframes","keys":[
        {"time_s":0,"eye":[0,2,5],"target":[0,1,0]},
        {"time_s":47./24.,"eye":[4,3,0],"target":[0,1,0],"cut":true}
    ]});
    tl["shots"] = json!([
        {"start_frame":0,"intent":"人物走向路口","subjects":["walker"]},
        {"start_frame":47,"intent":"侧面停留","events":[{"frame":47,"text":"切到远景"}]}
    ]);
    save(dir.join("edit.json"), &doc);
    let empty = dir.join("empty");
    fs::create_dir(&empty).unwrap();
    for (dest, flag, path) in [
        ("video", "--keep-frames", None),
        ("PNG 序列", "--frames-only", Some(empty.as_path())),
    ] {
        let result = run(
            dir,
            &[
                "animate",
                "edit.json",
                "--split-shots",
                flag,
                "--note",
                "清晨",
                "--out",
                dest,
            ],
            path,
            0,
        );
        let root = dir.join(dest);
        let manifest = get(&root.join("manifest.json"));
        assert_eq!(result["shots"], manifest["shots"]);
        let shots = result["shots"].as_array().unwrap();
        assert_eq!(shots.len(), 2);
        for ((n, first, last), shot) in [(1, 0, 46), (2, 47, 47)].into_iter().zip(shots) {
            assert_eq!(shot["start_frame"], first);
            assert_eq!(shot["end_frame"], last + 1);
            let file = |key: &str| root.join(shot["paths"][key].as_str().unwrap());
            for (name, f) in [("first", first), ("last", last)] {
                assert_eq!(
                    fs::read(file(name)).unwrap(),
                    fs::read(root.join(format!("frames/frame_{f:06}.png"))).unwrap()
                );
            }
            let guide = get(&file("prompt_data"));
            let cli = run(
                dir,
                &[
                    "prompt",
                    "edit.json",
                    "--shot",
                    &n.to_string(),
                    "--note",
                    "清晨",
                ],
                None,
                0,
            );
            for key in ["text", "short_text"] {
                assert_eq!(guide[key], cli[key]);
                assert!(guide[key].as_str().unwrap().ends_with("清晨"));
            }
            assert_eq!(guide["index"], n);
            if path.is_some() {
                assert!(shot["paths"]["video"].is_null() && shot["decoded_stream"].is_null());
            } else {
                assert!(file("video").is_file());
                assert_eq!(
                    shot["decoded_stream"]["nb_read_frames"],
                    (last + 1 - first).to_string()
                );
            }
        }
    }
    let v = run(
        dir,
        &[
            "reference",
            "edit.json",
            "--video",
            "--split-shots",
            "--out",
            "with-reference",
        ],
        None,
        0,
    );
    assert_eq!(v["video"], true);
    assert!(dir.join("with-reference/shots/02/reference.mp4").is_file());
    let selected = run(
        dir,
        &["reference", "edit.json", "--frame", "47", "--out", "still"],
        None,
        0,
    );
    assert_eq!(selected["video"], false);
    let ref_text = fs::read_to_string(dir.join("still/prompt.txt")).unwrap();
    assert!(ref_text.contains("切到远景") && !ref_text.contains("走向路口"));
}
