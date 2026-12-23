//! Read only the files produced by the CLI. Compare actual decoded video
//! pixels with the three PNGs, independently of the engine's projections.
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path, process::Command};

fn tool(dir: &Path, exe: &str, args: &[&str]) -> Vec<u8> {
    let r = Command::new(exe)
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(
        r.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
    r.stdout
}

fn gray(dir: &Path, name: &str) -> Vec<u8> {
    tool(
        dir,
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            name,
            "-vf",
            "scale=320:180,format=gray",
            "-pix_fmt",
            "gray",
            "-f",
            "rawvideo",
            "pipe:1",
        ],
    )
}

pub fn verify(dir: &Path) -> Value {
    let data = tool(
        dir,
        "ffprobe",
        &[
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,pix_fmt,avg_frame_rate,duration,nb_read_frames:frame=best_effort_timestamp_time",
            "-of",
            "json",
            "reference.mp4",
        ],
    );
    let probe: Value = serde_json::from_slice(&data).unwrap();
    let stream = &probe["streams"][0];
    assert_eq!(stream["nb_read_frames"], "192");
    assert_eq!(stream["avg_frame_rate"], "24/1");
    assert_eq!(stream["duration"], "8.000000");
    assert_eq!(stream["width"], 1280);
    assert_eq!(stream["height"], 720);
    assert_eq!(stream["pix_fmt"], "yuv420p");
    assert_eq!(stream["codec_name"], "h264");
    let timestamps = probe["frames"].as_array().unwrap();
    assert_eq!(timestamps.len(), 192);
    for (i, t) in timestamps.iter().enumerate() {
        let time = t["best_effort_timestamp_time"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap();
        assert!((time - i as f64 / 24.0).abs() < 1e-6);
    }
    let bytes = gray(dir, "reference.mp4");
    const PIXELS: usize = 320 * 180;
    assert_eq!(bytes.len(), 192 * PIXELS);
    let frames = bytes.as_chunks::<PIXELS>().0;
    let distinct = frames.iter().collect::<HashSet<_>>().len();
    assert_eq!(
        distinct, 192,
        "crossing must not contain a frozen or duplicated frame"
    );
    let mut difference = json!({});
    for (name, index) in [("first.png", 0), ("preview.png", 67), ("last.png", 191)] {
        let reference = gray(dir, name);
        assert_eq!(reference.len(), PIXELS);
        let total: u64 = reference
            .iter()
            .zip(&frames[index])
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        let mean = total as f64 / PIXELS as f64;
        assert!(
            mean < 2.0,
            "{name} does not match decoded frame {index}, MAE={mean}"
        );
        difference[name] = json!(mean);
    }
    // During the wait the camera is stationary. Subtract the empty street
    // just before departure. Exclude the turning figure in the central band.
    let mut centers = Vec::new();
    let mut last = 0.0;
    for i in [56, 62, 67, 73, 78] {
        let mut count = 0;
        let mut sum = 0;
        for y in 56..125 {
            for x in 0..320 {
                if (116..175).contains(&x) {
                    continue;
                }
                let p = y * 320 + x;
                if frames[i][p].abs_diff(frames[88][p]) > 24 {
                    sum += x;
                    count += 1;
                }
            }
        }
        assert!(count > 1200, "not enough pixels at {i}");
        let x = sum as f64 / count as f64;
        assert!(
            x > last + 5.0,
            "car reversed or stalled at {i}: {x} after {last}"
        );
        centers.push(json!({"frame":i,"x_px":x,"pixels":count}));
        last = x;
    }
    assert!(centers[0]["x_px"].as_f64().unwrap() < 95.0 && last > 235.0);
    let selected = [0, 25, 48, 58, 67, 78, 94, 139, 191];
    let expr = selected
        .iter()
        .map(|i| format!("eq(n,{i})"))
        .collect::<Vec<_>>()
        .join("+");
    let filter = format!("select='{expr}',scale=512:288,tile=3x3:padding=4:color=0x242424");
    tool(
        dir,
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            "reference.mp4",
            "-vf",
            &filter,
            "-frames:v",
            "1",
            "../keyframes.png",
        ],
    );
    json!({"stream":stream,"timestamps_checked":timestamps.len(),"distinct_decoded_frames":distinct,
        "analysis_size":[320,180],"mean_absolute_luma_error":difference,
        "changed_pixel_centroids":centers,"contact_sheet_frames":selected})
}

/// The same frame before and after the anchored speed change. The whole
/// camera/actor track must be identical even when the moving pixels differ.
pub fn compare_speed(dir: &Path) -> Value {
    let reference = std::fs::read_to_string(dir.join("crossing/trajectory.jsonl")).unwrap();
    let faster = std::fs::read_to_string(dir.join("faster/trajectory.jsonl")).unwrap();
    assert_eq!(reference.lines().count(), 192);
    assert_eq!(faster.lines().count(), 192);
    for (a, b) in reference.lines().zip(faster.lines()) {
        let a: Value = serde_json::from_str(a).unwrap();
        let b: Value = serde_json::from_str(b).unwrap();
        assert_eq!(a["frame"], b["frame"]);
        assert_eq!(a["camera"], b["camera"]);
        assert_eq!(a["motions"][0], b["motions"][0]);
        assert_eq!(a["projections"], b["projections"]);
    }
    let old = gray(dir, "crossing/reference.mp4");
    let new = gray(dir, "faster/reference.mp4");
    let frame_size = 320 * 180;
    assert_eq!(new.len(), old.len());
    let mut changes = Vec::new();
    for i in [10, 58, 76, 146] {
        let range = i * frame_size..(i + 1) * frame_size;
        let count = old[range.clone()]
            .iter()
            .zip(&new[range])
            .filter(|(x, y)| x.abs_diff(**y) > 24)
            .count();
        if i == 58 || i == 76 {
            assert!(
                count > 600,
                "speed change did not affect the vehicle image at {i}"
            );
        } else {
            assert!(
                count < 80,
                "unexpected visual change outside the vehicle interval at {i}"
            );
        }
        changes.push(json!({"frame":i,"changed_pixels":count}));
    }
    tool(
        dir,
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            "crossing/reference.mp4",
            "-i",
            "faster/reference.mp4",
            "-filter_complex",
            "[0:v][1:v]hstack,select='eq(n,58)+eq(n,67)+eq(n,76)',scale=1280:360,tile=1x3:padding=4:color=0x242424",
            "-frames:v",
            "1",
            "speed-comparison.png",
        ],
    );
    json!({"factor":1.2,"anchor_s":2.8,"camera_and_walker_identical_frames":192,"changed_pixels_at_320x180":changes})
}
