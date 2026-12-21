//! `wgpu` surface + lazy single-scene loader + scaled internal shader target + native-res `egui` HUD
//! optimised for low-RAM Smart-TV GPUs (e.g. Sony Bravia ARM Mali-G71 / Mali-G52).

use std::error::Error;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Instant;

use psvl_scenes::{FrameInputs, PersistencePass, Scene, SceneId};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::audio_router::TvAudioRouter;
use crate::osd::TvController;
use crate::overlay::{TvOverlayParams, TvOverlayRenderer};

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var t_src: texture_2d<f32>;
@group(0) @binding(1) var s_lin: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VsOut;
    out.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(t_src, s_lin, in.uv, 0.0).rgb, 1.0);
}
"#;

struct ScaledTarget {
    size: [u32; 2],
    view: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,
}

struct BlitPass {
    bgl: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    target: Option<ScaledTarget>,
}

impl BlitPass {
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tv_scene_blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tv_scene_blit_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tv_scene_blit_layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tv_scene_blit_pipe"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tv_scene_blit_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Self { bgl, pipeline, sampler, target: None }
    }

    fn ensure_target(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2]) {
        let needs_rebuild = self.target.as_ref().is_none_or(|t| t.size != size);
        if needs_rebuild {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tv_scaled_scene"),
                size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tv_scene_blit_bg"),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.target = Some(ScaledTarget { size, view, blit_bg });
        }
    }
}

pub struct TvGpuRenderer {
    overlay: TvOverlayRenderer,
    persistence: PersistencePass,
    blit: BlitPass,
    /// Lazy single-scene slot: holds ONLY the active scene so 2 GB RAM TVs keep background music apps alive!
    active_scene: Option<(SceneId, Box<dyn Scene>)>,
    egui_ctx: egui::Context,
    egui_renderer: egui_wgpu::Renderer,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    backend_label: String,
    last_frame: Instant,
    presented: u64,
    fps: f64,
}

impl TvGpuRenderer {
    /// Open a Vulkan (preferred) or OpenGL ES 3.x (fallback) `wgpu` swapchain on an `ANativeWindow*`.
    ///
    /// # Safety
    /// `a_native_window` must be a valid, acquired `ANativeWindow*` that outlives this [`TvGpuRenderer`].
    pub unsafe fn from_android_native_window(
        a_native_window: NonNull<std::ffi::c_void>,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn Error>> {
        let (device, queue, surface, config, info) =
            match unsafe { try_open_backend(wgpu::Backends::VULKAN, a_native_window, [width, height]) } {
                Ok(opened) => opened,
                Err(vk_err) => {
                    eprintln!("psvl-tv: Vulkan surface init unavailable ({vk_err}); falling back to OpenGL ES");
                    unsafe { try_open_backend(wgpu::Backends::GL, a_native_window, [width, height]) }?
                }
            };

        let backend_label = format!("{:?}", info.backend);
        let format = config.format;
        let persistence = PersistencePass::new(&device, format);
        let blit = BlitPass::new(&device, format);
        let egui_ctx = egui::Context::default();
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());

        Ok(Self {
            overlay: TvOverlayRenderer::new(),
            persistence,
            blit,
            active_scene: None,
            egui_ctx,
            egui_renderer,
            device,
            queue,
            surface,
            config,
            backend_label,
            last_frame: Instant::now(),
            presented: 0,
            fps: 60.0,
        })
    }

    pub fn backend_summary(&self) -> &str {
        &self.backend_label
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.config.width && height == self.config.height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render_frame(&mut self, ctrl: &mut TvController, audio: &mut TvAudioRouter) {
        let now = Instant::now();
        let dt = if self.presented == 0 { 0.0 } else { now.duration_since(self.last_frame).as_secs_f64() };
        self.last_frame = now;
        if dt > 0.0 {
            self.fps = 0.9 * self.fps + 0.1 / dt;
        }
        ctrl.tick_timers(now);

        let need_scene_create = self.active_scene.as_ref().is_none_or(|(id, _)| *id != ctrl.scene);
        if std::mem::take(&mut ctrl.scene_changed) || need_scene_create {
            // Drop previous scene first to immediately free GPU buffers/textures before allocating the next one.
            self.active_scene = None;
            let scene = psvl_scenes::create(ctrl.scene, &self.device, self.config.format);
            self.active_scene = Some((ctrl.scene, scene));
            self.persistence.reset();
        }
        if std::mem::take(&mut ctrl.restart_requested) {
            if let Some((_, ref mut scene)) = self.active_scene {
                scene.reset();
            }
            self.persistence.reset();
            audio.reset_analyzers();
        }

        let [width, height] = [self.config.width, self.config.height];
        if width == 0 || height == 0 {
            return;
        }

        let time = ctrl.clock.time();
        let (spectrum, live_track, status_line) = audio.poll(ctrl.input_mode, time, ctrl.settings.sensitivity);

        let output = match self.surface.get_current_texture() {
            Ok(out) => out,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let suboptimal = output.suboptimal;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let pixels_per_point = (height as f32 / 720.0).clamp(1.0, 4.0);
        let logical_size = egui::Vec2::new(width as f32 / pixels_per_point, height as f32 / pixels_per_point);
        let canvas_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, logical_size);
        let uptime_secs = ctrl.started_at.elapsed().as_secs_f64();
        let raw_input =
            egui::RawInput { screen_rect: Some(canvas_rect), time: Some(uptime_secs), ..Default::default() };

        let ctx = self.egui_ctx.clone();
        let backend_label = self.backend_label.clone();
        let fps = self.fps;
        let clock_paused = ctrl.clock.is_paused();
        let active_scene_id = ctrl.scene;
        let overlay_style = ctrl.settings.overlay_style;
        let only_when_playing = ctrl.settings.overlay_only_when_playing;

        let egui::FullOutput { textures_delta, shapes, .. } = ctx.run(raw_input, |ctx| {
            self.overlay.draw(
                ctx,
                &TvOverlayParams {
                    canvas: canvas_rect,
                    style: overlay_style,
                    scene: active_scene_id,
                    live_track: live_track.as_ref(),
                    only_when_playing,
                    fallback_source_label: &status_line,
                    clock_time_secs: uptime_secs,
                    clock_paused,
                },
            );
            ctrl.draw_osd(ctx, canvas_rect, &status_line, &backend_label, fps, &spectrum);
        });

        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point };
        for (id, delta) in &textures_delta.set {
            self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
        }
        let paint_jobs = ctx.tessellate(shapes, pixels_per_point);
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("psvl_tv_frame") });
        let extra_commands =
            self.egui_renderer.update_buffers(&self.device, &self.queue, &mut encoder, &paint_jobs, &screen);

        let scene_vp = ctrl.render_scale.scaled_viewport(width, height);
        let use_scaled = scene_vp != [width, height];

        if let Some((_, ref mut active_scene)) = self.active_scene {
            active_scene.update(
                &self.queue,
                &FrameInputs { clock: &ctrl.clock, spectrum: &spectrum, settings: &ctrl.settings, viewport: scene_vp },
            );
            let sim_dt = if ctrl.clock.is_paused() {
                0.0
            } else if dt > 0.0 {
                dt
            } else {
                1.0 / 60.0
            };

            if use_scaled {
                self.blit.ensure_target(&self.device, self.config.format, scene_vp);
                let target = self.blit.target.as_ref().expect("target ensured");
                self.persistence.render_scene(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    ctrl.scene,
                    active_scene.as_ref(),
                    &ctrl.settings,
                    &target.view,
                    scene_vp,
                    sim_dt,
                );
                let mut blit_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("psvl_tv_upscale_blit"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                blit_pass.set_pipeline(&self.blit.pipeline);
                blit_pass.set_bind_group(0, &target.blit_bg, &[]);
                blit_pass.draw(0..3, 0..1);
            } else {
                self.blit.target = None;
                self.persistence.render_scene(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    ctrl.scene,
                    active_scene.as_ref(),
                    &ctrl.settings,
                    &view,
                    [width, height],
                    sim_dt,
                );
            }
        }

        // Render PS3/PSP Now Playing overlay & TV OSD at razor-sharp native 1080p/4K over the upscaled visualiser.
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("psvl_tv_hud"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime();
            self.egui_renderer.render(&mut pass, &paint_jobs, &screen);
        }

        self.queue.submit(extra_commands.into_iter().chain(std::iter::once(encoder.finish())));
        output.present();
        for id in &textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
        }

        ctrl.clock.advance(dt);
        self.presented += 1;
    }
}

type OpenedBackend = (wgpu::Device, wgpu::Queue, wgpu::Surface<'static>, wgpu::SurfaceConfiguration, wgpu::AdapterInfo);

unsafe fn try_open_backend(
    backends: wgpu::Backends,
    a_native_window: NonNull<std::ffi::c_void>,
    size: [u32; 2],
) -> Result<OpenedBackend, Box<dyn Error>> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    let raw_window = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(a_native_window));
    let raw_display = RawDisplayHandle::Android(AndroidDisplayHandle::new());
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: raw_display,
            raw_window_handle: raw_window,
        })
    }?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))?;
    let info = adapter.get_info();
    let adapter_limits = adapter.limits();
    let required_limits = wgpu::Limits::downlevel_webgl2_defaults()
        .using_resolution(adapter_limits.clone())
        .using_alignment(adapter_limits);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("psvl tv device"),
        required_limits,
        ..Default::default()
    }))?;
    device.on_uncaptured_error(Arc::new(|error| eprintln!("[psvl-tv wgpu] uncaptured error: {error}")));

    let caps = surface.get_capabilities(&adapter);
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
    let alpha_mode = caps
        .alpha_modes
        .iter()
        .copied()
        .find(|&m| m == wgpu::CompositeAlphaMode::Opaque)
        .unwrap_or(caps.alpha_modes[0]);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size[0].max(1),
        height: size[1].max(1),
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: vec![],
    };
    surface.configure(&device, &config);
    Ok((device, queue, surface, config, info))
}
