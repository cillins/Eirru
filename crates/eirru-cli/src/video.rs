//! Stream tightly packed RGBA to one local FFmpeg process. Only a file which
//! ffprobe has actually decoded and checked can be published as reference.mp4.
use crate::Failure;
use eirru_core::Animation;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use tempfile::{NamedTempFile, tempfile};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Format {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl From<&Animation> for Format {
    fn from(animation: &Animation) -> Self {
        let size = animation.base().output();
        Self {
            width: size.width,
            height: size.height,
            fps: animation.fps(),
        }
    }
}

pub struct Encoder {
    format: Format,
    process: Child,
    errors: File,
    output: PathBuf,
    pending: Option<NamedTempFile>,
    args: Vec<String>,
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // A mid-shot renderer/disk error must not leave a blocked encoder.
        self.process.stdin.take();
        if !matches!(self.process.try_wait(), Ok(Some(_))) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}

impl Encoder {
    pub fn start(dir: &Path, format: Format) -> Result<Self, Failure> {
        let output = dir.join("reference.mp4");
        let io_error = |e| Failure::file("WRITE_ERROR", &output, e);
        let pending = NamedTempFile::new_in(dir).map_err(io_error)?;
        let errors = tempfile().map_err(io_error)?;
        let dimensions = format!("{}x{}", format.width, format.height);
        let fps = format.fps.to_string();
        let args: Vec<String> = [
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-y",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &dimensions,
            "-framerate",
            &fps,
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            // The default 1 kHz MP4 movie clock rounds 47 frames at 24 fps
            // to 1.958 seconds. Keep edit-list durations on the frame grid.
            "-movie_timescale",
            &fps,
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let process = Command::new("ffmpeg")
            .args(&args)
            .arg(pending.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(errors.try_clone().map_err(io_error)?)
            .spawn()
            .map_err(|e| {
                Failure::file(
                    "ENCODER_UNAVAILABLE",
                    Path::new("ffmpeg"),
                    format!("{e}. Install FFmpeg with libx264 or use --frames-only"),
                )
            })?;
        Ok(Self {
            format,
            process,
            errors,
            output,
            pending: Some(pending),
            args,
        })
    }

    fn error(&mut self, reason: impl std::fmt::Display) -> Failure {
        let mut diagnostics = String::new();
        let _ = self.errors.rewind();
        let _ = Read::by_ref(&mut self.errors)
            .take(4096)
            .read_to_string(&mut diagnostics);
        Failure::file(
            "ENCODE_FAILED",
            &self.output,
            format!("{reason} {}", diagnostics.trim()),
        )
    }

    pub fn write(&mut self, rgba: &[u8]) -> Result<(), Failure> {
        if let Err(e) = self
            .process
            .stdin
            .as_mut()
            .expect("encoder input")
            .write_all(rgba)
        {
            return Err(self.error(e));
        }
        Ok(())
    }

    pub fn finish(mut self, frames: u32) -> Result<Value, Failure> {
        self.process.stdin.take();
        let exit = self.process.wait().map_err(|e| self.error(e))?;
        if !exit.success() {
            return Err(self.error(exit));
        }
        let pending = self.pending.take().unwrap();
        let stream = verify(pending.path(), self.format, frames)?;
        let file = pending
            .persist_noclobber(&self.output)
            .map_err(|e| Failure::file("WRITE_ERROR", &self.output, e.error))?;
        let bytes = file
            .metadata()
            .map_err(|e| Failure::file("WRITE_ERROR", &self.output, e))?
            .len();
        Ok(json!({"encoder":"ffmpeg","args":self.args,"bytes":bytes,"probe":stream}))
    }
}

fn verify(path: &Path, format: Format, frames: u32) -> Result<Value, Failure> {
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,pix_fmt,avg_frame_rate,nb_read_frames,duration",
            "-of",
            "json",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Failure::file("PROBE_UNAVAILABLE", Path::new("ffprobe"), e))?;
    let fail = |reason: String| Failure::file("PROBE_FAILED", Path::new("ffprobe"), reason);
    if !probe.status.success() || !probe.stderr.is_empty() {
        return Err(fail(format!(
            "{} {}",
            probe.status,
            String::from_utf8_lossy(&probe.stderr).trim()
        )));
    }
    let data: Value = serde_json::from_slice(&probe.stdout).map_err(|e| fail(e.to_string()))?;
    let stream = &data["streams"][0];
    let duration = stream["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok());
    if stream["codec_name"] != "h264"
        || stream["pix_fmt"] != "yuv420p"
        || stream["width"] != format.width
        || stream["height"] != format.height
        || stream["avg_frame_rate"] != format!("{}/1", format.fps)
        || stream["nb_read_frames"]
            .as_str()
            .and_then(|n| n.parse::<u32>().ok())
            != Some(frames)
        || !duration
            .is_some_and(|d| (d - f64::from(frames) / f64::from(format.fps)).abs() <= 0.00001)
    {
        return Err(fail(format!(
            "decoded stream does not match the timeline: {stream}"
        )));
    }
    Ok(stream.clone())
}
