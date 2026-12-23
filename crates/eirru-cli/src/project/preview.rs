use crate::{
    Failure, export,
    prompt::{Prompt, Source},
};
use eirru_core::{Appearance, Camera, Document, LAYOUT_SCHEMA, Scene};
use eirru_direct::{Intent, Solved, Template};
use eirru_render::{Frame, Renderer};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};

fn save(path: &Path, frame: &Frame) -> Result<(), Failure> {
    let err = |e| Failure::file("WRITE_ERROR", path, e);
    let mut writer = BufWriter::new(File::create_new(path).map_err(err)?);
    frame
        .write_png(&mut writer)
        .map_err(|e| Failure::file("PNG_ERROR", path, e))?;
    writer.flush().map_err(err)
}

pub(super) fn overhead(
    plan: &Intent,
    scene: &Scene,
    appearance: Appearance,
) -> Result<Scene, Failure> {
    let street = plan.world.template == Template::Street;
    let center = if street {
        -0.5 * plan.world.road_width_m
    } else {
        0.85
    };
    let mut height = if street {
        (plan.world.road_width_m + 6.) * 1.65
    } else {
        8.2
    };
    for obj in scene.objects() {
        if !obj.id().starts_with("world.")
            && !obj.id().starts_with("door.")
            && !obj.id().starts_with("road.")
            && !obj.id().starts_with("bar.")
        {
            let p = obj.origin();
            height = height
                .max((p.x.abs() + 0.95) * 1.78 + p.y)
                .max(((p.z - center).abs() + 0.9) * 2.4 + p.y);
        }
    }
    let camera = Camera {
        eye: [0., height, center],
        target: [0., 0., center],
        up: [0., 0., -1.],
        near: 0.05,
        far: 300.,
        fov_y_deg: 48.,
    };
    if appearance != Appearance::Clay {
        return Ok(scene.reframe(camera, 960, 640)?);
    }
    // V0.3 plan images deliberately retain the old neutral mannequin pose.
    let mut data = json!(scene);
    data["schema"] = json!(LAYOUT_SCHEMA);
    data["output"] = json!({"width":960,"height":640,"pass":"clay"});
    data["camera"] = json!(camera);
    Ok(Scene::parse(&serde_json::to_vec(&data).unwrap())?)
}

pub(super) fn render(
    dir: &Path,
    plan: &Intent,
    solved: &Solved,
    video: bool,
    source: &Source,
    prompt: &Prompt,
) -> Result<Value, Failure> {
    let appearance = prompt.appearance;
    let doc = &source.doc;
    let renderer = Renderer::new()?;
    let (scene, preview_frame) = match doc {
        Document::Still(scene) => {
            if video {
                return Err(Failure::input(
                    "ANIMATION_REQUIRED",
                    "video",
                    "静态场景不能导出视频，请指定运动与时长",
                ));
            }
            (scene.as_ref().clone(), None)
        }
        Document::Animated(a) => {
            if video {
                let folder = dir.join("video");
                export::shot(
                    a,
                    &source.bytes,
                    &folder,
                    &export::Options::video(appearance),
                    Instant::now(),
                    Some(&renderer),
                    prompt,
                )?;
                fs::copy(folder.join("preview.png"), dir.join("preview.png"))
                    .map_err(|e| Failure::file("WRITE_ERROR", dir, e))?;
            }
            (
                a.sample_frame(a.preview_frame())?.scene,
                Some(a.preview_frame()),
            )
        }
    };
    if !video {
        save(
            &dir.join("preview.png"),
            &renderer.render_with(&scene, appearance)?,
        )?;
    }
    save(
        &dir.join("plan.png"),
        &renderer.render_with(&overhead(plan, &scene, appearance)?, appearance)?,
    )?;
    Ok(
        json!({"preview_frame":preview_frame,"appearance":appearance,"gpu":renderer.info(),"primitives":solved.layout["primitive_count"]}),
    )
}
