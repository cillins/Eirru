use crate::{
    COLOR, DEPTH, Frame, RenderError, Renderer,
    geometry::{Geometry, Instance},
    mesh::Vertex,
};
use bytemuck::{Pod, Zeroable};
use eirru_core::{Appearance, Scene};
use glam::{Vec3, vec3};
use std::sync::OnceLock;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    camera: [[f32; 4]; 4],
    light_camera: [[f32; 4]; 4],
    key_and_texel: [f32; 4],
    inverse_camera: [[f32; 4]; 4],
    eye_and_focal: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Shadow,
    CameraDepth,
    Clay,
    Director,
    Reference,
}

/// Device-specific pipelines are compiled once, regardless of shot length.
/// A large still can disable MSAA after a small one, so keep both colour variants.
#[derive(Default)]
pub(crate) struct Pipelines {
    module: OnceLock<wgpu::ShaderModule>,
    shadow: OnceLock<wgpu::RenderPipeline>,
    contact: OnceLock<wgpu::RenderPipeline>,
    clay: OnceLock<wgpu::RenderPipeline>,
    multisampled: OnceLock<wgpu::RenderPipeline>,
    director: OnceLock<wgpu::RenderPipeline>,
    director_msaa: OnceLock<wgpu::RenderPipeline>,
    reference: OnceLock<wgpu::RenderPipeline>,
    reference_msaa: OnceLock<wgpu::RenderPipeline>,
}

fn depth(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.0),
            store,
        }),
        stencil_ops: None,
    }
}

impl Renderer {
    pub fn render(&self, scene: &Scene) -> Result<Frame, RenderError> {
        self.render_with(scene, Appearance::Clay)
    }

    /// All levels share the camera, depth test, sample positions and readback.
    pub fn render_with(&self, scene: &Scene, appearance: Appearance) -> Result<Frame, RenderError> {
        let (width, height) = (scene.output().width, scene.output().height);
        let max_side = self.info().max_texture_dimension_2d;
        if width.max(height) > max_side {
            return Err(RenderError::TextureLimit(max_side));
        }
        self.checked(|| self.draw(scene, width, height, appearance))
    }

    fn pipeline(&self, samples: u32, kind: Pass) -> &wgpu::RenderPipeline {
        let cache = &self.pipelines;
        let slot = match kind {
            Pass::Shadow => &cache.shadow,
            Pass::CameraDepth => &cache.contact,
            Pass::Clay if samples > 1 => &cache.multisampled,
            Pass::Clay => &cache.clay,
            Pass::Director if samples > 1 => &cache.director_msaa,
            Pass::Director => &cache.director,
            Pass::Reference if samples > 1 => &cache.reference_msaa,
            Pass::Reference => &cache.reference,
        };
        slot.get_or_init(|| {
            let module = cache.module.get_or_init(|| {
                self.device
                    .create_shader_module(wgpu::include_wgsl!("clay.wgsl"))
            });
            self.make_pipeline(module, samples, kind)
        })
    }

    fn make_pipeline(
        &self,
        module: &wgpu::ShaderModule,
        samples: u32,
        kind: Pass,
    ) -> wgpu::RenderPipeline {
        let targets = [Some(COLOR.into())];
        let (label, vertex) = match kind {
            Pass::Shadow => ("sun shadow map", "shadow_vertex"),
            Pass::CameraDepth => ("contact depth", "depth_vertex"),
            Pass::Clay => ("clay shading", "clay_vertex"),
            Pass::Director => ("director blocking", "clay_vertex"),
            Pass::Reference => ("reference shading", "clay_vertex"),
        };
        let fragment = match kind {
            Pass::Clay => Some("clay_fragment"),
            Pass::Director => Some("director_fragment"),
            Pass::Reference => Some("reference_fragment"),
            Pass::Shadow | Pass::CameraDepth => None,
        };
        let bias = if kind == Pass::Shadow {
            wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 1.7,
                clamp: 0.0,
            }
        } else {
            Default::default()
        };
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT), Some(Instance::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: fragment.map(|entry_point| wgpu::FragmentState {
                    module,
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
    }

    fn draw(
        &self,
        scene: &Scene,
        width: u32,
        height: u32,
        appearance: Appearance,
    ) -> Result<Frame, RenderError> {
        // Avoid allocating multisampled color and depth at the largest resolutions.
        let samples = if self.msaa && width * height <= 3840 * 2160 {
            4
        } else {
            1
        };
        let map_size = 2048.min(self.info().max_texture_dimension_2d);
        let pass = match appearance {
            Appearance::Clay => Pass::Clay,
            Appearance::Director | Appearance::Action => Pass::Director,
            _ => Pass::Reference,
        };
        let lit = pass != Pass::Reference;
        let geometry = Geometry::for_appearance(scene, appearance);
        let light = vec3(-0.58, 1.0, 0.65).normalize();
        let (light_camera, diameter) = if lit {
            geometry.light_matrix(light)
        } else {
            (glam::Mat4::IDENTITY, 0.0)
        };
        if !light_camera.is_finite() {
            return Err(RenderError::Gpu(
                "scene bounds exceed light projection precision".into(),
            ));
        }
        let camera = scene.view_projection();
        let focal_px = height as f32 * 0.5 / (scene.camera().fov_y_deg.to_radians() * 0.5).tan();
        let batches = geometry.upload(&self.device);
        let focus = Vec3::from(scene.camera().eye).distance(scene.camera().target.into());
        let key = if lit {
            light.extend(diameter / map_size as f32)
        } else {
            // Reference passes need no shadow map. W controls diffuse modelling.
            light.extend(if appearance == Appearance::Structure {
                1.0
            } else {
                0.0
            })
        };
        let uniform = self.device.create_buffer_init(&BufferInitDescriptor {
            label: Some("scene matrices and light"),
            usage: wgpu::BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&Uniforms {
                camera: camera.to_cols_array_2d(),
                light_camera: light_camera.to_cols_array_2d(),
                key_and_texel: key.to_array(),
                inverse_camera: camera.inverse().to_cols_array_2d(),
                eye_and_focal: Vec3::from(scene.camera().eye)
                    .extend(if lit { focal_px } else { focus })
                    .to_array(),
            }),
        });
        let pipeline = self.pipeline(samples, pass);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let uniform_entry = wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        };
        // The light and eye each need a single-sample, readable depth texture.
        // The final color pass keeps its own multisampled depth attachment.
        let mut depth_pass = |kind: Pass, label: &str, width: u32, height: u32| {
            let pipeline = self.pipeline(1, kind);
            let view = self
                .texture(
                    label,
                    width,
                    height,
                    1,
                    DEPTH,
                    wgpu::TextureUsages::TEXTURE_BINDING,
                )
                .create_view(&Default::default());
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &pipeline.get_bind_group_layout(0),
                entries: std::slice::from_ref(&uniform_entry),
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                depth_stencil_attachment: Some(depth(&view, wgpu::StoreOp::Store)),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            for batch in &batches {
                batch.draw(&mut pass);
            }
            drop(pass);
            view
        };
        let group = if lit {
            let shadow = depth_pass(Pass::Shadow, "light-space depth", map_size, map_size);
            let contact = depth_pass(Pass::CameraDepth, "view-space depth", width, height);

            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("filtered shadow comparison"),
                compare: Some(wgpu::CompareFunction::LessEqual),
                min_filter: wgpu::FilterMode::Linear,
                mag_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camera and shadow map"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    uniform_entry,
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&shadow),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&contact),
                    },
                ],
            })
        } else {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("reference camera"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[uniform_entry],
            })
        };
        let background = if pass == Pass::Clay { 0.205 } else { 0.93 };
        let target = self.target(width, height);
        let resolved = target.create_view(&Default::default());
        let msaa = (samples > 1).then(|| {
            self.texture(
                "multisampled color",
                width,
                height,
                samples,
                COLOR,
                wgpu::TextureUsages::empty(),
            )
            .create_view(&Default::default())
        });
        let camera_depth = self
            .texture(
                "camera depth",
                width,
                height,
                samples,
                DEPTH,
                wgpu::TextureUsages::empty(),
            )
            .create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("camera frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: msaa.as_ref().unwrap_or(&resolved),
                    resolve_target: msaa.as_ref().map(|_| &resolved),
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: background,
                            g: background,
                            b: background,
                            a: 1.0,
                        }),
                        store: if msaa.is_some() {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(depth(&camera_depth, wgpu::StoreOp::Discard)),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            for batch in &batches {
                batch.draw(&mut pass);
            }
        }
        self.readback(encoder, &target, samples)
    }
}
