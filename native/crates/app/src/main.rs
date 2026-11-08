//! PlayStation Visual Lab - native host: a winit window, wgpu (Metal on macOS)
//! and an egui control panel around the scenes in `psvl-scenes`.
//!
//! Frame order: GPU-loss check -> measure time -> analyse audio for the frame
//! about to be drawn -> build UI -> draw scene -> draw UI -> present -> advance
//! the animation clock. Everything the scene draws is a pure function of the
//! clock and the spectrum frame, so `--fixed-step` reproduces frames exactly.

mod cli;
mod gpu;
mod ui;

use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use psvl_audio_core::{Analyzer, AudioSource, Signal, SyntheticSource};
use psvl_core::{AnimationClock, SceneSettings, SpectrumFrame};
use psvl_scenes::{FrameInputs, Scene, SceneId};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::cli::Cli;
use crate::gpu::Gpu;
use crate::ui::{Controls, Diagnostics};

/// Rate of the built-in synthetic sources (typical macOS output rate).
const SAMPLE_RATE: u32 = 48_000;

/// Give up (with an error, not a silent spin) after this many consecutive
/// frames without a swapchain image: about two seconds at 60 Hz.
const MAX_SURFACE_FAILURES: u32 = 120;

/// egui context, winit input state and the wgpu renderer. Rebuilt as a unit
/// after a GPU device loss so the font atlas is re-uploaded to the new device.
struct EguiLayer {
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
}

impl EguiLayer {
    fn new(window: &Window, gpu: &Gpu) -> Self {
        let ctx = egui::Context::default();
        let state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let renderer = egui_wgpu::Renderer::new(&gpu.device, gpu.config.format, egui_wgpu::RendererOptions::default());
        Self { ctx, state, renderer }
    }
}

struct Stats {
    started: Instant,
    presented: u64,
    worst_frame_ms: f64,
    /// Index of the frame that took longest: tells a start-up hitch from recurring stutter.
    worst_frame_at: u64,
    fps: f64,
    frame_ms: f64,
}

struct State {
    // Field order is drop order: GPU-backed objects go before the window.
    scene: Box<dyn Scene>,
    egui: EguiLayer,
    gpu: Gpu,
    window: Arc<Window>,

    scene_id: SceneId,
    clock: AnimationClock,
    analyzer: Analyzer,
    source: Option<Box<dyn AudioSource>>,
    active_signal: Option<Signal>,
    controls: Controls,
    last_frame: Instant,
    stats: Stats,
    frame_limit: Option<u64>,
    lose_device_at: Option<u64>,
    device_recoveries: u32,
    /// Consecutive frames for which no swapchain image could be acquired.
    surface_failures: u32,
}

impl State {
    fn new(event_loop: &ActiveEventLoop, cli: &Cli) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("PlayStation Visual Lab (native, experimental)")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let gpu = Gpu::new(window.clone())?;

        let info = &gpu.info;
        eprintln!(
            "psvl: backend={:?} adapter={:?} type={:?} driver={:?}",
            info.backend,
            info.name,
            info.device_type,
            format!("{} {}", info.driver, info.driver_info).trim()
        );
        eprintln!(
            "psvl: surface format={:?} present={:?} size={}x{} scale={:.1}",
            gpu.config.format,
            gpu.config.present_mode,
            gpu.config.width,
            gpu.config.height,
            window.scale_factor()
        );

        let scene_id = SceneId::Ps3XmbWaves;
        let scene = psvl_scenes::create(scene_id, &gpu.device, gpu.config.format);
        let egui = EguiLayer::new(&window, &gpu);
        let clock =
            if cli.fixed_step { AnimationClock::fixed_step(60, cli.seed) } else { AnimationClock::real_time(cli.seed) };
        let settings = SceneSettings { fidelity_mode: cli.mode, ..SceneSettings::default() };
        let now = Instant::now();

        Ok(Self {
            scene,
            egui,
            gpu,
            window,
            scene_id,
            clock,
            analyzer: Analyzer::new(SAMPLE_RATE),
            source: cli.source.map(make_source),
            active_signal: cli.source,
            controls: Controls {
                settings,
                source: cli.source,
                show_panel: true,
                restart: false,
                toggle_pause: false,
                toggle_fullscreen: false,
                simulate_device_loss: false,
            },
            last_frame: now,
            stats: Stats {
                started: now,
                presented: 0,
                worst_frame_ms: 0.0,
                worst_frame_at: 0,
                fps: 0.0,
                frame_ms: 0.0,
            },
            frame_limit: cli.frames,
            lose_device_at: cli.lose_device_at,
            device_recoveries: 0,
            surface_failures: 0,
        })
    }

    /// Keyboard shortcuts are routed through the same flags the buttons set.
    fn on_key(&mut self, key: &Key) {
        match key {
            Key::Named(NamedKey::Space) => self.controls.toggle_pause = true,
            Key::Named(NamedKey::Escape) => {
                if self.window.fullscreen().is_some() {
                    self.controls.toggle_fullscreen = true;
                }
            }
            Key::Character(c) if c.eq_ignore_ascii_case("f") => self.controls.toggle_fullscreen = true,
            Key::Character(c) if c.eq_ignore_ascii_case("r") => self.controls.restart = true,
            Key::Character(c) if c.eq_ignore_ascii_case("h") => self.controls.show_panel = !self.controls.show_panel,
            _ => {}
        }
    }

    /// Apply source changes and one-shot requests from the UI or keyboard.
    fn apply_controls(&mut self) {
        if self.controls.source != self.active_signal {
            self.active_signal = self.controls.source;
            self.source = self.active_signal.map(make_source);
            self.analyzer.reset(); // old smoothing history belongs to the old source
        }
        if std::mem::take(&mut self.controls.toggle_pause) {
            self.clock.set_paused(!self.clock.is_paused());
        }
        if std::mem::take(&mut self.controls.restart) {
            self.clock.reset();
            self.scene.reset();
            self.analyzer.reset();
        }
        if std::mem::take(&mut self.controls.toggle_fullscreen) {
            let next = if self.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
            self.window.set_fullscreen(next);
        }
    }

    /// Rebuild everything that lived on the lost device. Instance, surface,
    /// clock, settings and audio selection survive.
    fn recover_from_device_loss(&mut self, reason: &str) -> Result<(), Box<dyn Error>> {
        eprintln!("psvl: GPU device lost ({reason}); rebuilding device, scene and UI renderer");
        let size = self.window.inner_size();
        self.gpu.rebuild_device([size.width, size.height])?;
        self.scene = psvl_scenes::create(self.scene_id, &self.gpu.device, self.gpu.config.format);
        self.egui = EguiLayer::new(&self.window, &self.gpu);
        self.device_recoveries += 1;
        eprintln!("psvl: recovered on {:?} / {:?}", self.gpu.info.name, self.gpu.info.backend);
        Ok(())
    }

    /// No swapchain image this frame. Reconfigure where that is the documented
    /// remedy, otherwise try again next frame (the device-loss check runs first
    /// every frame). Persistent failure is an error: retrying forever would
    /// spin the CPU with no vsync pacing and flood the log.
    fn surface_unavailable(&mut self, error: wgpu::SurfaceError) -> Result<(), Box<dyn Error>> {
        self.surface_failures += 1;
        if self.surface_failures == 1 {
            eprintln!("psvl: swapchain image unavailable: {error}");
        }
        match error {
            wgpu::SurfaceError::OutOfMemory => Err("GPU out of memory".into()),
            _ if self.surface_failures > MAX_SURFACE_FAILURES => {
                Err(format!("no swapchain image for {MAX_SURFACE_FAILURES} consecutive frames (last error: {error})")
                    .into())
            }
            wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost => {
                self.gpu.reconfigure();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        // 1. Explicit GPU-loss handling, with a debug trigger to exercise it.
        if std::mem::take(&mut self.controls.simulate_device_loss) || self.lose_device_at == Some(self.stats.presented)
        {
            self.lose_device_at = None;
            eprintln!("psvl: debug: destroying the GPU device to simulate a loss");
            self.gpu.device.destroy();
        }
        // wgpu runs the device-lost callback from its maintenance step, i.e. from
        // `poll`, not from `destroy()` itself. Polling every frame (non-blocking)
        // makes loss detection prompt even when nothing else touches the device.
        // The result is irrelevant here: a lost device is reported via the callback.
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        if let Some(reason) = self.gpu.take_device_loss() {
            self.recover_from_device_loss(&reason)?;
        }

        // 2. Nothing to draw into while minimised; also catches a missed Resized event.
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.gpu.resize(size.width, size.height);

        // 3. Timing. The first delta includes start-up work, so it is not used.
        let now = Instant::now();
        let dt = if self.stats.presented == 0 { 0.0 } else { now.duration_since(self.last_frame).as_secs_f64() };
        self.last_frame = now;
        if dt > 0.0 {
            self.stats.frame_ms = dt * 1000.0;
            if self.stats.frame_ms > self.stats.worst_frame_ms {
                (self.stats.worst_frame_ms, self.stats.worst_frame_at) = (self.stats.frame_ms, self.stats.presented);
            }
            self.stats.fps = if self.stats.fps == 0.0 { 1.0 / dt } else { 0.9 * self.stats.fps + 0.1 / dt };
        }

        // 4. Audio for the frame about to be drawn.
        let time = self.clock.time();
        let spectrum = match self.source.as_mut() {
            Some(source) => self.analyzer.analyse_source(source.as_mut(), time).clone(),
            None => SpectrumFrame::silent(time),
        };

        // 5. UI.
        let source_name = self.source.as_ref().map_or("none", |s| s.name());
        let raw_input = self.egui.state.take_egui_input(&self.window);
        let diag = Diagnostics {
            scene: self.scene_id.info(),
            adapter: &self.gpu.info,
            surface_format: self.gpu.config.format,
            present_mode: self.gpu.config.present_mode,
            size_px: self.gpu.size(),
            fps: self.stats.fps,
            frame_ms: self.stats.frame_ms,
            clock: &self.clock,
            source_name,
            spectrum: &spectrum,
            device_recoveries: self.device_recoveries,
        };
        let ctx = self.egui.ctx.clone();
        let egui::FullOutput { platform_output, textures_delta, shapes, pixels_per_point, .. } =
            ctx.run(raw_input, |ctx| ui::draw(ctx, &mut self.controls, &diag));
        self.egui.state.handle_platform_output(&self.window, platform_output);

        // 6. Acquire the swapchain image, handling every documented failure.
        let output = match self.gpu.surface.get_current_texture() {
            Ok(output) => {
                self.surface_failures = 0;
                output
            }
            Err(error) => return self.surface_unavailable(error),
        };
        let suboptimal = output.suboptimal;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        // 7. Record: scene pass, then UI pass on top.
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let [width, height] = self.gpu.size();
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point };
        for (id, delta) in &textures_delta.set {
            self.egui.renderer.update_texture(device, queue, *id, delta);
        }
        let paint_jobs = ctx.tessellate(shapes, pixels_per_point);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let extra_commands = self.egui.renderer.update_buffers(device, queue, &mut encoder, &paint_jobs, &screen);

        self.scene.update(
            queue,
            &FrameInputs {
                clock: &self.clock,
                spectrum: &spectrum,
                settings: &self.controls.settings,
                viewport: [width, height],
            },
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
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
            self.scene.render(&mut pass);
        }
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui"),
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
            self.egui.renderer.render(&mut pass, &paint_jobs, &screen);
        }
        queue.submit(extra_commands.into_iter().chain(std::iter::once(encoder.finish())));
        self.window.pre_present_notify();
        output.present();
        for id in &textures_delta.free {
            self.egui.renderer.free_texture(id);
        }
        if suboptimal {
            self.gpu.reconfigure();
        }

        // 8. Controls changed this frame take effect now; then advance time.
        self.apply_controls();
        self.clock.advance(dt);
        self.stats.presented += 1;
        if self.frame_limit.is_some_and(|limit| self.stats.presented >= limit) {
            event_loop.exit();
        }
        Ok(())
    }

    /// One greppable line for logs and the status document.
    fn print_summary(&self) {
        let elapsed = self.stats.started.elapsed().as_secs_f64();
        eprintln!(
            "psvl: summary frames={} elapsed={:.2}s avg_fps={:.1} worst_frame_ms={:.1}@{} device_recoveries={} backend={:?} adapter={:?}",
            self.stats.presented,
            elapsed,
            self.stats.presented as f64 / elapsed.max(1e-9),
            self.stats.worst_frame_ms,
            self.stats.worst_frame_at,
            self.device_recoveries,
            self.gpu.info.backend,
            self.gpu.info.name,
        );
    }
}

fn make_source(signal: Signal) -> Box<dyn AudioSource> {
    Box::new(SyntheticSource::new(signal, SAMPLE_RATE))
}

struct App {
    cli: Cli,
    state: Option<State>,
    error: Option<String>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match State::new(event_loop, &self.cli) {
            Ok(state) => {
                state.window.request_redraw();
                self.state = Some(state);
            }
            Err(error) => {
                self.error = Some(error.to_string());
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else { return };
        let consumed_by_egui = state.egui.state.on_window_event(&state.window, &event).consumed;
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // High-DPI: both events carry/lead to a new *physical* size; the
            // swapchain is always configured in physical pixels and egui gets
            // the scale factor through pixels_per_point.
            WindowEvent::Resized(size) => state.gpu.resize(size.width, size.height),
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = state.window.inner_size();
                state.gpu.resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. }
                if !consumed_by_egui && event.state == ElementState::Pressed && !event.repeat =>
            {
                state.on_key(&event.logical_key);
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.frame(event_loop) {
                    self.error = Some(error.to_string());
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    /// Continuous rendering; presentation is vsync-paced (`AutoVsync`).
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.print_summary();
        }
    }
}

fn main() -> ExitCode {
    let cli = match cli::parse(std::env::args().skip(1)) {
        Ok(Some(cli)) => cli,
        Ok(None) => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("psvl: {message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("psvl: cannot start the event loop: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut app = App { cli, state: None, error: None };
    if let Err(error) = event_loop.run_app(&mut app) {
        eprintln!("psvl: event loop error: {error}");
        return ExitCode::FAILURE;
    }
    match app.error {
        Some(error) => {
            eprintln!("psvl: fatal: {error}");
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}
