use crate::{COLOR, DEPTH, RenderError};
use pollster::block_on;
use serde::Serialize;
use wgpu::{DeviceType, ErrorFilter};

#[derive(Debug, Serialize)]
pub struct AdapterReport {
    pub backend: String,
    pub adapter: String,
    pub device_type: String,
    pub software: bool,
    pub driver: String,
    pub max_texture_dimension_2d: u32,
    pub texture_format: String,
    pub probe: Probe,
}

#[derive(Debug, Serialize)]
pub struct Probe {
    pub width: u32,
    pub height: u32,
    pub row_pitch_bytes: u32,
    pub verified: bool,
}

pub struct Renderer {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) msaa: bool,
    pub(crate) pipelines: crate::clay::Pipelines,
    info: AdapterReport,
}

impl Renderer {
    /// Enumerate with no surface, prioritizing real GPUs over software adapters.
    /// A device that cannot return the expected bytes is never marked usable.
    pub fn new() -> Result<Self, RenderError> {
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
        let backends = wgpu::Backends::from_env().unwrap_or(options.backends)
            & wgpu::Instance::enabled_backend_features();
        if backends.is_empty() {
            return Err(RenderError::NoAdapter(
                "requested backends on this platform".into(),
            ));
        }
        options.backends = backends;
        let instance = wgpu::Instance::new(options);
        let mut adapters = block_on(instance.enumerate_adapters(backends));
        if adapters.is_empty() {
            return Err(RenderError::NoAdapter(format!("{backends:?}")));
        }
        adapters.sort_by_key(|adapter| match adapter.get_info().device_type {
            DeviceType::DiscreteGpu | DeviceType::IntegratedGpu => 0,
            DeviceType::Cpu => 2,
            _ => 1,
        });
        let mut failures = Vec::new();
        for adapter in adapters {
            let name = adapter.get_info().name;
            match Self::connect(adapter) {
                Ok(renderer) => return Ok(renderer),
                Err(e) => failures.push(format!("{name}: {e}")),
            }
        }
        Err(RenderError::Device(failures.join(", ")))
    }

    fn connect(adapter: wgpu::Adapter) -> Result<Self, RenderError> {
        let adapter_info = adapter.get_info();
        let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
        let msaa = [COLOR, DEPTH].iter().all(|&format| {
            adapter
                .get_texture_format_features(format)
                .flags
                .sample_count_supported(4)
        });
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Eirru off-screen device"),
            required_limits: limits,
            ..Default::default()
        }))
        .map_err(|e| RenderError::Gpu(e.to_string()))?;
        let info = AdapterReport {
            backend: format!("{:?}", adapter_info.backend),
            adapter: adapter_info.name,
            device_type: format!("{:?}", adapter_info.device_type),
            software: adapter_info.device_type == DeviceType::Cpu,
            driver: format!("{} {}", adapter_info.driver, adapter_info.driver_info)
                .trim()
                .into(),
            max_texture_dimension_2d: device.limits().max_texture_dimension_2d,
            texture_format: format!("{COLOR:?}"),
            probe: Probe {
                width: 3,
                height: 2,
                row_pitch_bytes: 0,
                verified: false,
            },
        };
        let mut renderer = Self {
            device,
            queue,
            msaa,
            pipelines: Default::default(),
            info,
        };
        renderer.info.probe = renderer.checked(|| renderer.probe())?;
        Ok(renderer)
    }

    pub fn info(&self) -> &AdapterReport {
        &self.info
    }

    pub(crate) fn checked<T>(
        &self,
        work: impl FnOnce() -> Result<T, RenderError>,
    ) -> Result<T, RenderError> {
        let oom = self.device.push_error_scope(ErrorFilter::OutOfMemory);
        let internal = self.device.push_error_scope(ErrorFilter::Internal);
        let validation = self.device.push_error_scope(ErrorFilter::Validation);
        let result = work();
        for guard in [validation, internal, oom] {
            if let Some(error) = block_on(guard.pop()) {
                return Err(RenderError::Gpu(error.to_string()));
            }
        }
        result
    }

    fn probe(&self) -> Result<Probe, RenderError> {
        let target = self.target(3, 2);
        let view = target.create_view(&Default::default());
        let shader = self
            .device
            .create_shader_module(wgpu::include_wgsl!("probe.wgsl"));
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("RGB/CMY readback probe"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    targets: &[Some(COLOR.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("verify channels and orientation"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.draw(0..3, 0..1);
        }
        let image = self.readback(encoder, &target, 1)?;
        let expected = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 255, 255, 255, 255, 0, 255, 255,
            255, 255, 0, 255,
        ];
        if image.rgba != expected {
            return Err(RenderError::Readback(format!(
                "expected RGB/CMY, got {:?}",
                image.rgba
            )));
        }
        Ok(Probe {
            width: image.width,
            height: image.height,
            row_pitch_bytes: image.row_pitch_bytes,
            verified: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a headless hardware or software adapter"]
    fn real_device_round_trip() {
        let renderer = Renderer::new().unwrap();
        println!("{:?}", renderer.info());
        assert!(renderer.info().probe.verified);
        assert_eq!(renderer.info().probe.row_pitch_bytes, 256);
    }
}

#[cfg(test)]
mod scene_variants {
    use super::Renderer;
    use crate::Frame;
    use eirru_core::Scene;
    use serde_json::{Value, json};

    fn different(a: &Frame, b: &Frame) -> usize {
        assert_eq!((a.width, a.height), (b.width, b.height));
        a.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.rgba.as_chunks::<4>().0)
            .filter(|(p, q)| p[1].abs_diff(q[1]) > 10)
            .count()
    }

    #[test]
    #[ignore = "requires a headless hardware or software adapter"]
    fn empty_single_pixel_and_box_only() {
        let gpu = Renderer::new().unwrap();
        let mut data: Value =
            serde_json::from_slice(include_bytes!("../../../examples/doorway.json")).unwrap();
        let render = |s: &Value| {
            gpu.render(&Scene::parse(&serde_json::to_vec(s).unwrap()).unwrap())
                .unwrap()
        };
        data["objects"] = json!([]);
        data["output"] = json!({"pass":"clay","width":1,"height":1});
        let pixel = render(&data);
        assert_eq!(pixel.rgba.len(), 4);
        assert!(pixel.rgba[0].abs_diff(125) < 3);
        assert_eq!(pixel.rgba[3], 255);
        data["output"] = json!({"pass":"clay","width":257,"height":144});
        let empty = render(&data);
        assert!(
            empty
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0].abs_diff(pixel.rgba[0]) <= 1)
        );
        data["objects"] = json!([{"id":"new","kind":"box","center":[0,1,1.5],"size":[1,1,1]}]);
        assert!(different(&empty, &render(&data)) > 1000);
    }

    #[test]
    #[ignore = "requires a headless hardware or software adapter"]
    fn keyframed_arm_rotates_its_tinted_lamp_and_hides_the_whole_assembly() {
        use eirru_core::Document;
        let gpu = Renderer::new().unwrap();
        let data = json!({
            "schema":"director.animation/0.3","id":"hinge","revision":1,"seed":1,
            "camera":{"eye":[0,0,7],"target":[0,0,0],"up":[0,1,0],
                      "fov_y_deg":50,"near":0.1,"far":40},
            "output":{"pass":"clay","width":320,"height":240},
            "objects":[
                {"id":"arm","kind":"box","center":[1,0,0],"size":[2,0.4,0.4]},
                {"id":"lamp","kind":"box","profile":"sphere","center":[2,0,0],
                 "size":[0.8,0.8,0.8],"tint":[1,0,0]}
            ],
            "timeline":{"fps":24,"duration_s":3,"transforms":[
                {"target":"lamp","parent":"arm","keys":[{"time_s":0}]},
                {"target":"arm","pivot":[0,0,0],"keys":[{"time_s":0},
                  {"time_s":1,"rotation_deg":[0,0,90]},{"time_s":2,"visible":false}]}
            ]}
        });
        let Document::Animated(a) = Document::parse(&serde_json::to_vec(&data).unwrap()).unwrap()
        else {
            panic!("expected animation")
        };
        let draw = |i| gpu.render(&a.sample_frame(i).unwrap().scene).unwrap();
        let right = draw(0);
        let top = draw(24);
        let empty = draw(48);
        let lamp = |frame: &Frame, x: usize, y: usize| {
            let i = (320 * y + x) * 4;
            frame.rgba[i] > frame.rgba[i + 1].saturating_add(60)
        };
        assert!(lamp(&right, 234, 120) && !lamp(&right, 160, 46));
        assert!(lamp(&top, 160, 46) && !lamp(&top, 234, 120));
        assert!(different(&right, &top) > 1300);
        assert!(
            empty
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0].abs_diff(125) < 3)
        );
        assert_eq!(right.rgba, draw(0).rgba);
    }

    #[test]
    #[ignore = "requires a headless hardware or software adapter"]
    fn horizontal_facing_and_height_drive_rendered_geometry() {
        let gpu = Renderer::new().unwrap();
        let mut data: Value =
            serde_json::from_slice(include_bytes!("../../../examples/doorway.json")).unwrap();
        data["objects"] = json!([data["objects"][4]]);
        data["output"] = json!({"pass":"clay","width":320,"height":180});
        let render = |s: &Value| {
            gpu.render(&Scene::parse(&serde_json::to_vec(s).unwrap()).unwrap())
                .unwrap()
        };
        let front = render(&data);
        data["id"] = json!("unrelated");
        data["objects"][0]["id"] = json!("one");
        data["objects"][0]["forward"] = json!([0, 0, 10]);
        assert_eq!(different(&front, &render(&data)), 0);
        data["objects"][0]["forward"] = json!([1, 0, 0]);
        let profile = render(&data);
        assert!(different(&front, &profile) > 300);
        data["objects"][0]["height"] = json!(0.9);
        assert!(different(&profile, &render(&data)) > 300);
    }
}
