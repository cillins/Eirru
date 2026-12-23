use super::*;

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn legacy_video_remains_immutable_and_mcp_uses_the_new_walk() {
    let root = folder();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/v0.4/through");
    let project = root.join("walk-cache");
    let video = project.join("rev-000001/video");
    fs::create_dir_all(&video).unwrap();
    let files = [
        ".eirru",
        "rev-000001/receipt.json",
        "rev-000001/scene.json",
        "rev-000001/video/manifest.json",
        "rev-000001/video/reference.mp4",
        "rev-000001/video/trajectory.jsonl",
    ];
    for name in files {
        fs::copy(source.join(name), project.join(name)).unwrap();
    }
    let mut client = Client::start(&root, true);
    let req = json!({"project":"walk-cache","revision":1});
    let result = client.call("video_export", req.clone());
    assert_eq!(result["walk_model"], eirru_core::WALK_MODEL);
    assert_eq!(result["appearance"], "minimal");
    let dir = PathBuf::from(result["directory"].as_str().unwrap());
    assert_ne!(dir, video);
    assert_eq!(result, client.call("video_export", req.clone()));
    equal(video.join("trajectory.jsonl"), dir.join("trajectory.jsonl"));
    assert_ne!(
        crc32fast::hash(&fs::read(video.join("reference.mp4")).unwrap()),
        crc32fast::hash(&fs::read(dir.join("reference.mp4")).unwrap())
    );
    for name in files {
        equal(source.join(name), project.join(name));
    }
    assert!(!video.join("poses.jsonl").exists());
    assert!(!project.join("rev-000002").exists());
    fs::remove_file(dir.join("poses.jsonl")).unwrap();
    let invalid = client.invoke("video_export", req);
    assert_eq!(
        invalid["structuredContent"]["error"]["code"],
        "INVALID_EXPORT"
    );
    client.finish();
}

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn walking_movie_source_joints_match_single_frame_sampling_and_all_six_modes() {
    let root = folder();
    let profile = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/walk-profile.json"
    );
    let result = cli(
        &root,
        &["reference", profile, "--all", "--video", "--out", "profile"],
    );
    let dir = root.join("profile");
    assert_eq!(result["walk_model"], eirru_core::WALK_MODEL);
    let joints = dir.join("minimal/poses.jsonl");
    let rows = fs::read_to_string(&joints).unwrap();
    assert_eq!(rows.lines().count(), 144);
    for level in LEVELS {
        let clip = dir.join(level);
        equal(clip.join("poses.jsonl"), &joints);
        let manifest = get(clip.join("manifest.json"));
        assert_eq!(manifest["paths"]["poses"], "poses.jsonl");
        assert_eq!(manifest["walk_model"], eirru_core::WALK_MODEL);
    }
    let mut contacts = std::collections::BTreeSet::new();
    for (i, line) in rows.lines().enumerate() {
        let r: Value = serde_json::from_str(line).unwrap();
        assert_eq!(r["frame"], i);
        assert_eq!(r["actors"][0]["id"], "walker");
        for side in r["actors"][0]["sides"].as_array().unwrap() {
            contacts.insert(side["contact"].as_str().unwrap().to_owned());
        }
        if [0, 16, 29, 30, 54, 125, 143].contains(&i) {
            let receipt = cli(&root, &["validate", profile, "--frame", &i.to_string()]);
            assert_eq!(receipt["poses"], r);
            assert_eq!(receipt["projections"], r["projections"]);
        }
    }
    assert_eq!(
        contacts.into_iter().collect::<Vec<_>>(),
        ["air", "heel", "sole", "toe"]
    );
    let still = cli(
        &root,
        &[
            "render",
            profile,
            "--appearance",
            "minimal",
            "--frame",
            "54",
            "--out",
            "profile.png",
        ],
    );
    assert_eq!(still["poses"]["frame"], 54);
    equal(root.join("profile.png"), dir.join("minimal/preview.png"));
}
