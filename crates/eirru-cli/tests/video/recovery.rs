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
