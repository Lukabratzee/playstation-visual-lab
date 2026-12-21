//! Native Metal `wgpu` renderer (`CAMetalLayer`) + lazy scene loader + `egui` HUD for Apple TV (tvOS).

use std::error::Error;
use std::ffi::c_void;
use std::sync::Arc;
use std::time::Instant;

use psvl_scenes::{FrameInputs, PersistencePass, Scene, SceneId};

use crate::audio_tvos::TvosAudioRouter;
use crate::osd::TvosController;
use crate::overlay::{TvosOverlayParams, TvosOverlayRenderer};

pub struct TvosGpuRenderer {
    overlay: TvosOverlayRenderer,
    persistence: PersistencePass,
    active_scene: Option<(SceneId, Box<dyn Scene>)>,
    egui_ctx: egui::Context,
    egui_renderer: egui_wgpu::Renderer,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    last_frame: Instant,
    presented: u64,
    fps: f64,
}

impl TvosGpuRenderer {
    /// Create a Metal `wgpu` swapchain directly from a `CAMetalLayer*` on Apple TV / tvOS Simulator.
    ///
    /// # Safety
    /// `metal_layer` must be a valid `CAMetalLayer*` pointer that outlives this [`TvosGpuRenderer`].
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos"))]
    pub unsafe fn from_metal_layer(metal_layer: *mut c_void, width: u32, height: u32) -> Result<Self, Box<dyn Error>> {
        let instance =
            wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::METAL, ..Default::default() });
        let surface =
            unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(metal_layer)) }?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))?;
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor { label: Some("psvl tvos metal"), ..Default::default() }),
        )?;
        device.on_uncaptured_error(Arc::new(|err| eprintln!("[psvl-tvos metal] {err}")));

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let persistence = PersistencePass::new(&device, format);
        let egui_ctx = egui::Context::default();
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());

        Ok(Self {
            overlay: TvosOverlayRenderer::new(),
            persistence,
            active_scene: None,
            egui_ctx,
            egui_renderer,
            device,
            queue,
            surface,
            config,
            last_frame: Instant::now(),
            presented: 0,
            fps: 60.0,
        })
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "tvos")))]
    pub unsafe fn from_metal_layer(
        _metal_layer: *mut c_void,
        _width: u32,
        _height: u32,
    ) -> Result<Self, Box<dyn Error>> {
        Err("CAMetalLayer is only available on Apple platforms".into())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.config.width && height == self.config.height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render_frame(&mut self, ctrl: &mut TvosController, audio: &mut TvosAudioRouter) {
        let now = Instant::now();
        let dt = if self.presented == 0 { 0.0 } else { now.duration_since(self.last_frame).as_secs_f64() };
        self.last_frame = now;
        if dt > 0.0 {
            self.fps = 0.9 * self.fps + 0.1 / dt;
        }
        ctrl.tick_timers(now);

        let need_create = self.active_scene.as_ref().is_none_or(|(id, _)| *id != ctrl.scene);
        if std::mem::take(&mut ctrl.scene_changed) || need_create {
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
        let (spectrum, live_track, status_line) = audio.poll(ctrl.input_mode, time);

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
        let fps = self.fps;
        let clock_paused = ctrl.clock.is_paused();
        let active_scene_id = ctrl.scene;
        let overlay_style = ctrl.settings.overlay_style;
        let only_when_playing = ctrl.settings.overlay_only_when_playing;

        let egui::FullOutput { textures_delta, shapes, .. } = ctx.run(raw_input, |ctx| {
            self.overlay.draw(
                ctx,
                &TvosOverlayParams {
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
            ctrl.draw_osd(ctx, canvas_rect, &status_line, fps, &spectrum);
        });

        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point };
        for (id, delta) in &textures_delta.set {
            self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
        }
        let paint_jobs = ctx.tessellate(shapes, pixels_per_point);
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("psvl_tvos_frame") });
        let extra_commands =
            self.egui_renderer.update_buffers(&self.device, &self.queue, &mut encoder, &paint_jobs, &screen);

        if let Some((_, ref mut active_scene)) = self.active_scene {
            active_scene.update(
                &self.queue,
                &FrameInputs {
                    clock: &ctrl.clock,
                    spectrum: &spectrum,
                    settings: &ctrl.settings,
                    viewport: [width, height],
                },
            );
            let sim_dt = if ctrl.clock.is_paused() {
                0.0
            } else if dt > 0.0 {
                dt
            } else {
                1.0 / 60.0
            };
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
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("psvl_tvos_hud"),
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
