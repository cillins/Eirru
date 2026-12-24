//! Feed the same rendered RGBA frame to the master and the active shot.
//! A fresh encoder at each cut avoids GOP rounding and lossy re-encoding.
use super::{Encoder, Failure, Frame, Prompt, png, prepare};
use eirru_core::{Animation, Shot};
use serde_json::{Value, json};
use std::path::Path;

pub(super) struct Split<'a> {
    ranges: Vec<Shot<'a>>,
    encoder: Option<Encoder>,
    pub entries: Vec<Value>,
    video: bool,
    root: &'a Path,
    animation: &'a Animation,
    prompt: &'a Prompt,
}

impl<'a> Split<'a> {
    pub fn new(root: &'a Path, animation: &'a Animation, prompt: &'a Prompt, video: bool) -> Self {
        Self {
            ranges: animation.shots(),
            encoder: None,
            entries: Vec::new(),
            video,
            root,
            animation,
            prompt,
        }
    }

    pub fn push(&mut self, frame: u32, image: &Frame) -> Result<(), Failure> {
        let shot = self.ranges[self.entries.len()];
        let prefix = format!("shots/{:02}/", shot.index);
        let dir = self.root.join(&prefix);
        if frame == shot.start_frame {
            prepare(&dir)?;
            png(&dir.join("first.png"), image)?;
            self.prompt.write_shot(&dir, shot.index)?;
            if self.video {
                self.encoder = Some(Encoder::start(&dir, self.animation)?);
            }
        }
        if let Some(e) = &mut self.encoder {
            e.write(&image.rgba)?;
        }
        if frame + 1 == shot.end_frame {
            png(&dir.join("last.png"), image)?;
            let count = shot.end_frame - shot.start_frame;
            let encoded = self
                .encoder
                .take()
                .map(|e| e.finish(self.animation, count))
                .transpose()?;
            let mut paths = json!({
                "first":format!("{prefix}first.png"), "last":format!("{prefix}last.png"),
                "video":self.video.then(||format!("{prefix}reference.mp4")),
            });
            Prompt::add_paths(&mut paths, &prefix);
            let fps = f64::from(self.animation.fps());
            self.entries.push(json!({
                "index":shot.index, "start_frame":shot.start_frame, "end_frame":shot.end_frame,
                "frame_count":count,"start_s":f64::from(shot.start_frame)/fps,
                "end_s":f64::from(shot.end_frame)/fps,"duration_s":f64::from(count)/fps,
                "cue":shot.cue, "paths":paths,
                "decoded_stream":encoded.as_ref().map(|v| &v["probe"])
            }));
        }
        Ok(())
    }
}
