//! PlayStation Visual Lab - native host: winit + wgpu + egui standalone visualiser.
//!
//! Runs natively on macOS (Metal) and Windows (Vulkan / DX12).
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod audio_live;
mod cli;
mod config;
mod gpu;
mod lan_sync;
mod media_tags;
mod now_playing;
mod overlay;
mod snapshot;
mod ui;

use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use psvl_audio_core::{Analyzer, AudioSource, Signal, SyntheticSource};
use psvl_core::{AnimationClock, FidelityMode, SpectrumFrame};
use psvl_scenes::{FrameInputs, GAIA_CAMERA_NAMES, PersistencePass, Scene, SceneId};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::audio_live::{LiveAudioSource, LiveKind};
use crate::cli::{Cli, SourceChoice};
use crate::gpu::Gpu;
use crate::lan_sync::{LanBroadcaster, LanReceiver};
use crate::now_playing::NowPlayingMonitor;
use crate::overlay::{OverlayParams, OverlayRenderer};
use crate::ui::{Controls, Diagnostics};

const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const MAX_SURFACE_FAILURES: u32 = 120;
const CURSOR_HIDE_DELAY: Duration = Duration::from_secs(2);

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
    worst_frame_at: u64,
    fps: f64,
    frame_ms: f64,
}

struct State {
    // Field order is drop order: GPU-backed objects go before the window.
    // All 10 scenes are pre-compiled & cached so Left/Right scene switches take 0.00 ms (zero hitch).
    overlay: OverlayRenderer,
    persistence: PersistencePass,
    scenes: Vec<Box<dyn Scene>>,
    egui: EguiLayer,
    gpu: Gpu,
    window: Arc<Window>,

    now_playing: NowPlayingMonitor,
    scene_id: SceneId,
    clock: AnimationClock,
    analyzer: Analyzer,
    source: Option<Box<dyn AudioSource>>,
    lan_receiver: Option<LanReceiver>,
    lan_broadcaster: Option<LanBroadcaster>,
    active_source: SourceChoice,
    source_started: Instant,
    source_error: Option<String>,
    controls: Controls,
    last_pointer_move: Instant,
    cursor_hidden: bool,
    last_frame: Instant,
    stats: Stats,
    frame_limit: Option<u64>,
    lose_device_at: Option<u64>,
    device_recoveries: u32,
    surface_failures: u32,
}

impl State {
    fn new(event_loop: &ActiveEventLoop, cli: &Cli) -> Result<Self, Box<dyn Error>> {
        let saved = config::load();
        let scene_id = cli.scene.unwrap_or(saved.scene);
        let mut settings = saved.settings;
        if let Some(theme) = cli.theme {
            settings.theme = theme;
        }
        if let Some(cam) = cli.camera {
            settings.gaia_camera = cam;
        }
        if let Some(high_res) = cli.gaia_high_res {
            settings.gaia_high_res = high_res;
        }
        if let Some(ghosting) = cli.psp_ghosting {
            settings.psp_lcd_ghosting = ghosting;
        }
        if let Some(overlay) = cli.overlay {
            settings.overlay_style = overlay;
        }
        if let Some(mode) = cli.mode {
            settings.fidelity_mode = mode;
        }

        let mut attributes = Window::default_attributes()
            .with_title("PlayStation Visual Lab")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        if cli.fullscreen {
            attributes = attributes.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let window = Arc::new(event_loop.create_window(attributes)?);
        let gpu = Gpu::new(window.clone())?;

        let info = &gpu.info;
        eprintln!("psvl: backend={:?} adapter={:?} type={:?}", info.backend, info.name, info.device_type);
        eprintln!(
            "psvl: surface format={:?} present={:?} size={}x{} scale={:.1}",
            gpu.config.format,
            gpu.config.present_mode,
            gpu.config.width,
            gpu.config.height,
            window.scale_factor()
        );

        let mut scenes: Vec<Box<dyn Scene>> =
            SceneId::ALL.into_iter().map(|id| psvl_scenes::create(id, &gpu.device, gpu.config.format)).collect();
        let persistence = PersistencePass::new(&gpu.device, gpu.config.format);
        let egui = EguiLayer::new(&window, &gpu);
        let live_seed = if cli.fixed_step || cli.seed_explicit { cli.seed } else { fresh_time_seed() };
        let clock = if cli.fixed_step {
            AnimationClock::fixed_step(60, live_seed)
        } else {
            AnimationClock::real_time(live_seed)
        };

        // Pre-warm all scenes (especially Gaia's 2048x1024 texture upload) at startup so switching is 0 ms.
        let warm_spec = SpectrumFrame::silent(0.0);
        let warm_inputs = FrameInputs {
            clock: &clock,
            spectrum: &warm_spec,
            settings: &settings,
            viewport: [gpu.config.width.max(1), gpu.config.height.max(1)],
        };
        for s in &mut scenes {
            s.update(&gpu.queue, &warm_inputs);
        }

        let (source, lan_receiver, source_error) = open_source_or_lan(cli.source);
        let sample_rate = source.as_ref().map_or(DEFAULT_SAMPLE_RATE, |s| s.sample_rate());
        let lan_broadcast = cli.lan_broadcast || saved.lan_broadcast;
        let lan_broadcaster =
            if lan_broadcast && cli.source != SourceChoice::LanSync { LanBroadcaster::bind(None).ok() } else { None };
        let now = Instant::now();

        Ok(Self {
            overlay: OverlayRenderer::new(),
            persistence,
            scenes,
            egui,
            gpu,
            window,
            now_playing: NowPlayingMonitor::spawn(),
            scene_id,
            clock,
            analyzer: Analyzer::new(sample_rate),
            source,
            lan_receiver,
            lan_broadcaster,
            active_source: cli.source,
            source_started: now,
            source_error,
            controls: Controls {
                scene: scene_id,
                settings,
                source: cli.source,
                lan_broadcast,
                show_panel: !cli.fullscreen,
                restart: false,
                toggle_pause: false,
                toggle_fullscreen: false,
                simulate_device_loss: false,
            },
            last_pointer_move: now,
            cursor_hidden: false,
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

    fn on_key(&mut self, key: &Key) {
        match key {
            Key::Named(NamedKey::ArrowRight) => {
                self.controls.scene = self.controls.scene.next();
            }
            Key::Named(NamedKey::ArrowLeft) => {
                self.controls.scene = self.controls.scene.prev();
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.controls.settings.theme = self.controls.settings.theme.next();
                self.controls.settings.hue_radians = 0.0;
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.controls.settings.theme = self.controls.settings.theme.prev();
                self.controls.settings.hue_radians = 0.0;
            }
            Key::Named(NamedKey::Backspace) => {
                self.controls.settings.reset_visual_defaults();
            }
            Key::Named(NamedKey::Space) => self.controls.toggle_pause = true,
            Key::Named(NamedKey::Escape) => {
                if self.window.fullscreen().is_some() {
                    self.controls.toggle_fullscreen = true;
                }
            }
            Key::Character(c) => {
                let s = c.as_str();
                match s {
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "0" => {
                        let idx = if s == "0" { 9 } else { s.as_bytes()[0] as usize - b'1' as usize };
                        if let Some(&id) = SceneId::ALL.get(idx) {
                            self.controls.scene = id;
                        }
                    }
                    "[" => {
                        self.controls.settings.sensitivity =
                            (self.controls.settings.sensitivity - 0.15).clamp(0.2, 3.0);
                    }
                    "]" => {
                        self.controls.settings.sensitivity =
                            (self.controls.settings.sensitivity + 0.15).clamp(0.2, 3.0);
                    }
                    _ if s.eq_ignore_ascii_case("f") => self.controls.toggle_fullscreen = true,
                    _ if s.eq_ignore_ascii_case("r") => self.controls.restart = true,
                    _ if s.eq_ignore_ascii_case("h") => self.controls.show_panel = !self.controls.show_panel,
                    _ if s.eq_ignore_ascii_case("m") => {
                        self.controls.settings.fidelity_mode = match self.controls.settings.fidelity_mode {
                            FidelityMode::Authentic => FidelityMode::Enhanced,
                            FidelityMode::Enhanced => FidelityMode::Authentic,
                        };
                    }
                    _ if s.eq_ignore_ascii_case("p") => {
                        self.controls.settings.retro_pixel_mode = !self.controls.settings.retro_pixel_mode;
                    }
                    _ if s.eq_ignore_ascii_case("g") => {
                        self.controls.settings.psp_lcd_ghosting =
                            if self.controls.settings.psp_lcd_ghosting > 0.01 { 0.0 } else { 0.65 };
                    }
                    _ if s.eq_ignore_ascii_case("c") => {
                        let count = GAIA_CAMERA_NAMES.len() as u8;
                        self.controls.settings.gaia_camera = (self.controls.settings.gaia_camera + 1) % count;
                    }
                    _ if s.eq_ignore_ascii_case("v") => {
                        let count = GAIA_CAMERA_NAMES.len() as u8;
                        self.controls.settings.gaia_camera = (self.controls.settings.gaia_camera + count - 1) % count;
                    }
                    _ if s.eq_ignore_ascii_case("o") => {
                        self.controls.settings.overlay_style = self.controls.settings.overlay_style.next();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn apply_controls(&mut self) {
        if self.controls.scene != self.scene_id {
            self.scene_id = self.controls.scene;
            self.scenes[self.scene_id.index()].reset();
            self.persistence.reset();
            if matches!(self.clock.mode(), psvl_core::ClockMode::RealTime) {
                self.clock = AnimationClock::real_time(fresh_time_seed());
            }
        }

        if self.controls.source != self.active_source {
            self.active_source = self.controls.source;
            self.source_started = Instant::now();
            let (source, lan_recv, err) = open_source_or_lan(self.active_source);
            let rate = source.as_ref().map_or(DEFAULT_SAMPLE_RATE, |s| s.sample_rate());
            self.source = source;
            self.lan_receiver = lan_recv;
            self.source_error = err;
            self.analyzer = Analyzer::new(rate);
            if self.active_source == SourceChoice::LanSync {
                self.lan_broadcaster = None;
            }
        }

        let want_bcast = self.controls.lan_broadcast && self.active_source != SourceChoice::LanSync;
        if want_bcast && self.lan_broadcaster.is_none() {
            self.lan_broadcaster = LanBroadcaster::bind(None).ok();
        } else if !want_bcast && self.lan_broadcaster.is_some() {
            self.lan_broadcaster = None;
        }

        if std::mem::take(&mut self.controls.toggle_pause) {
            self.clock.set_paused(!self.clock.is_paused());
        }
        if std::mem::take(&mut self.controls.restart) {
            if matches!(self.clock.mode(), psvl_core::ClockMode::RealTime) {
                self.clock = AnimationClock::real_time(fresh_time_seed());
            } else {
                self.clock.reset();
            }
            self.scenes[self.scene_id.index()].reset();
            self.persistence.reset();
            self.analyzer.reset();
        }
        if std::mem::take(&mut self.controls.toggle_fullscreen) {
            let entering = self.window.fullscreen().is_none();
            let next = if entering { Some(Fullscreen::Borderless(None)) } else { None };
            self.window.set_fullscreen(next);
            if entering {
                self.controls.show_panel = false;
            } else if self.cursor_hidden {
                self.window.set_cursor_visible(true);
                self.cursor_hidden = false;
            }
        }

        // Auto-hide cursor in fullscreen when panel is hidden and mouse is idle.
        let should_hide = self.window.fullscreen().is_some()
            && !self.controls.show_panel
            && self.last_pointer_move.elapsed() >= CURSOR_HIDE_DELAY;
        if should_hide != self.cursor_hidden {
            self.window.set_cursor_visible(!should_hide);
            self.cursor_hidden = should_hide;
        }
    }

    fn recover_from_device_loss(&mut self, reason: &str) -> Result<(), Box<dyn Error>> {
        eprintln!("psvl: GPU device lost ({reason}); rebuilding device, scene and UI renderer");
        let size = self.window.inner_size();
        self.gpu.rebuild_device([size.width, size.height])?;
        self.scenes = SceneId::ALL
            .into_iter()
            .map(|id| psvl_scenes::create(id, &self.gpu.device, self.gpu.config.format))
            .collect();
        self.persistence = PersistencePass::new(&self.gpu.device, self.gpu.config.format);
        self.egui = EguiLayer::new(&self.window, &self.gpu);
        self.overlay.reset_textures();
        self.device_recoveries += 1;
        eprintln!("psvl: recovered on {:?} / {:?}", self.gpu.info.name, self.gpu.info.backend);
        Ok(())
    }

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
        if std::mem::take(&mut self.controls.simulate_device_loss) || self.lose_device_at == Some(self.stats.presented)
        {
            self.lose_device_at = None;
            eprintln!("psvl: debug: destroying the GPU device to simulate a loss");
            self.gpu.device.destroy();
        }
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        if let Some(reason) = self.gpu.take_device_loss() {
            self.recover_from_device_loss(&reason)?;
        }

        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.gpu.resize(size.width, size.height);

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

        let time = self.clock.time();
        let local_track = self.now_playing.current();
        let (spectrum, current_track, source_name_owned) = if let Some(ref mut lan) = self.lan_receiver {
            let (spec, tr, label) = lan.poll(time);
            (spec.clone(), tr.cloned().or(local_track), label.to_owned())
        } else {
            let spec = match self.source.as_mut() {
                Some(source) => self.analyzer.analyse_source(source.as_mut(), time).clone(),
                None => SpectrumFrame::silent(time),
            };
            let label = self.source.as_ref().map_or("none", |s| s.name()).to_owned();
            (spec, local_track, label)
        };
        if let Some(ref mut bcast) = self.lan_broadcaster {
            bcast.send_frame(&spectrum, current_track.as_ref());
        }
        let source_name = source_name_owned.as_str();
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
            source_error: self.source_error.as_deref(),
            spectrum: &spectrum,
            now_playing: current_track.as_ref(),
            device_recoveries: self.device_recoveries,
        };
        let fallback_label = ui::source_label(self.active_source);
        // Use continuous audio-source uptime (not scene animation clock) so flipping visualisers
        // or pressing Restart (R) never resets the fallback `00:XX / LIVE` counter!
        let live_uptime = self.source_started.elapsed().as_secs_f64();
        let clock_paused = self.clock.is_paused();
        let active_scene_id = self.scene_id;
        let ctx = self.egui.ctx.clone();
        let egui::FullOutput { platform_output, textures_delta, shapes, pixels_per_point, .. } =
            ctx.run(raw_input, |ctx| {
                ui::draw(ctx, &mut self.controls, &diag);
                let canvas = egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| ui.max_rect()).inner;
                self.overlay.draw(
                    ctx,
                    &OverlayParams {
                        canvas,
                        style: self.controls.settings.overlay_style,
                        scene: active_scene_id,
                        live_track: current_track.as_ref(),
                        only_when_playing: self.controls.settings.overlay_only_when_playing,
                        fallback_source_label: fallback_label,
                        clock_time_secs: live_uptime,
                        clock_paused,
                    },
                );
            });
        self.egui.state.handle_platform_output(&self.window, platform_output);

        let output = match self.gpu.surface.get_current_texture() {
            Ok(output) => {
                self.surface_failures = 0;
                output
            }
            Err(error) => return self.surface_unavailable(error),
        };
        let suboptimal = output.suboptimal;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let [width, height] = self.gpu.size();
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point };
        for (id, delta) in &textures_delta.set {
            self.egui.renderer.update_texture(device, queue, *id, delta);
        }
        let paint_jobs = ctx.tessellate(shapes, pixels_per_point);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let extra_commands = self.egui.renderer.update_buffers(device, queue, &mut encoder, &paint_jobs, &screen);

        let active_scene = &mut self.scenes[self.scene_id.index()];
        active_scene.update(
            queue,
            &FrameInputs {
                clock: &self.clock,
                spectrum: &spectrum,
                settings: &self.controls.settings,
                viewport: [width, height],
            },
        );
        let sim_dt = if self.clock.is_paused() {
            0.0
        } else {
            match self.clock.mode() {
                psvl_core::ClockMode::FixedStep { hz } => 1.0 / f64::from(hz.max(1)),
                psvl_core::ClockMode::RealTime => {
                    if dt > 0.0 {
                        dt
                    } else {
                        1.0 / 60.0
                    }
                }
            }
        };
        self.persistence.render_scene(
            device,
            queue,
            &mut encoder,
            self.scene_id,
            active_scene.as_ref(),
            &self.controls.settings,
            &view,
            [width, height],
            sim_dt,
        );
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

        self.apply_controls();
        self.clock.advance(dt);
        self.stats.presented += 1;
        if self.frame_limit.is_some_and(|limit| self.stats.presented >= limit) {
            event_loop.exit();
        }
        Ok(())
    }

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

fn fresh_time_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x5053_564C_u64, |d| d.as_nanos() as u64);
    nanos ^ (nanos >> 29).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn open_source_or_lan(choice: SourceChoice) -> (Option<Box<dyn AudioSource>>, Option<LanReceiver>, Option<String>) {
    if choice == SourceChoice::LanSync {
        return match LanReceiver::bind(psvl_core::lan_packet::LAN_SYNC_PORT) {
            Ok(rx) => (None, Some(rx), None),
            Err(err) => (None, None, Some(err)),
        };
    }
    let (src, err) = open_source(choice);
    (src, None, err)
}

fn open_source(choice: SourceChoice) -> (Option<Box<dyn AudioSource>>, Option<String>) {
    match choice {
        SourceChoice::Off | SourceChoice::LanSync => (None, None),
        SourceChoice::Synthetic(sig) => (Some(Box::new(SyntheticSource::new(sig, DEFAULT_SAMPLE_RATE))), None),
        SourceChoice::LiveSystem => match LiveAudioSource::start(LiveKind::SystemAudio) {
            Ok(src) => (Some(Box::new(src)), None),
            Err(err) => (None, Some(err)),
        },
        SourceChoice::LiveInput => match LiveAudioSource::start(LiveKind::Microphone) {
            Ok(src) => (Some(Box::new(src)), None),
            Err(err) => (None, Some(err)),
        },
    }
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
            WindowEvent::CursorMoved { .. } => {
                state.last_pointer_move = Instant::now();
                if state.cursor_hidden {
                    state.window.set_cursor_visible(true);
                    state.cursor_hidden = false;
                }
            }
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

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            config::save(state.scene_id, &state.controls.settings, state.controls.lan_broadcast);
            state.print_summary();
        }
    }
}

fn main() -> ExitCode {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        // Attach to parent PowerShell/cmd when run from a terminal (`ATTACH_PARENT_PROCESS`),
        // while opening zero black console window when double-clicked in Windows Explorer.
        unsafe {
            let _ = AttachConsole(u32::MAX);
        }
    }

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

    // Headless always-on LAN TV Relay daemon mode (`psvl --lan-relay`):
    // Ideal for an always-on Mac Mini, Windows server, or Raspberry Pi — captures local
    // system audio / microphone + Now Playing metadata & cover art and broadcasts 60 Hz
    // `PSVL` UDP packets on port 5053 to any Sony Bravia or Apple TV on the network.
    if cli.lan_relay {
        let mut bcast = match LanBroadcaster::bind(None) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("psvl: {e}");
                return ExitCode::FAILURE;
            }
        };
        let monitor = NowPlayingMonitor::spawn();
        let choice = if cli.source == SourceChoice::LanSync { SourceChoice::LiveSystem } else { cli.source };
        let (mut src, src_err) = open_source(choice);
        if let Some(err) = src_err {
            eprintln!("psvl: audio warning: {err}");
        } else if let Some(s) = src.as_ref() {
            eprintln!(
                "psvl: LAN TV relay active on UDP :{} (source: {})",
                psvl_core::lan_packet::LAN_SYNC_PORT,
                s.name()
            );
        }
        let rate = src.as_ref().map_or(DEFAULT_SAMPLE_RATE, |s| s.sample_rate());
        let mut analyzer = Analyzer::new(rate);
        let started = Instant::now();
        let tick = Duration::from_micros(16_667);
        let mut count = 0u64;
        loop {
            let t0 = Instant::now();
            let elapsed = started.elapsed().as_secs_f64();
            let spec = match src.as_mut() {
                Some(s) => analyzer.analyse_source(s.as_mut(), elapsed).clone(),
                None => SpectrumFrame::silent(elapsed),
            };
            let track = monitor.current();
            bcast.send_frame(&spec, track.as_ref());
            count += 1;
            if cli.frames.is_some_and(|limit| count >= limit) {
                break;
            }
            if let Some(rem) = tick.checked_sub(t0.elapsed()) {
                std::thread::sleep(rem);
            }
        }
        return ExitCode::SUCCESS;
    }

    // Diagnostic probe mode: verify live OS audio capture + Now Playing metadata detection.
    if cli.debug_now_playing {
        let monitor = NowPlayingMonitor::spawn();
        let (mut src, src_err) = open_source(cli.source);
        let rate = src.as_ref().map_or(DEFAULT_SAMPLE_RATE, |s| s.sample_rate());
        let mut analyzer = Analyzer::new(rate);
        let mut peak_rms = 0.0_f32;
        for step in 0..16 {
            std::thread::sleep(Duration::from_millis(120));
            if let Some(s) = src.as_mut() {
                let frame = analyzer.analyse_source(s.as_mut(), f64::from(step) * 0.12);
                peak_rms = peak_rms.max(frame.rms);
            }
        }
        if let Some(err) = src_err {
            println!("AUDIO_ERROR={err}");
        } else if let Some(s) = src.as_ref() {
            println!("AUDIO_SOURCE={} RATE={} PEAK_RMS={peak_rms:.5}", s.name(), s.sample_rate());
        }
        match monitor.current() {
            Some(t) => {
                let art_dim =
                    t.artwork.as_ref().map_or_else(|| "none".to_owned(), |a| format!("{}x{}", a.width, a.height));
                println!(
                    "NOW_PLAYING app={:?} playing={} title={:?} artist={:?} album={:?} track={:?}/{:?} codec={:?} dur={:?} pos={:?} art={art_dim}",
                    t.source_app,
                    t.is_playing,
                    t.title,
                    t.artist,
                    t.album,
                    t.track_number,
                    t.track_count,
                    t.codec,
                    t.duration_secs,
                    t.position_secs,
                );
            }
            None => println!("NOW_PLAYING none"),
        }
        return ExitCode::SUCCESS;
    }

    // Offscreen deterministic PNG snapshot mode (no window required).
    if let Some(ref snapshot_path) = cli.snapshot {
        let saved = config::load();
        let scene_id = cli.scene.unwrap_or(saved.scene);
        let mut settings = saved.settings;
        if let Some(theme) = cli.theme {
            settings.theme = theme;
        }
        if let Some(cam) = cli.camera {
            settings.gaia_camera = cam;
        }
        if let Some(high_res) = cli.gaia_high_res {
            settings.gaia_high_res = high_res;
        }
        if let Some(ghosting) = cli.psp_ghosting {
            settings.psp_lcd_ghosting = ghosting;
        }
        if let Some(overlay) = cli.overlay {
            settings.overlay_style = overlay;
        }
        if let Some(mode) = cli.mode {
            settings.fidelity_mode = mode;
        }
        let signal = match cli.source {
            SourceChoice::Synthetic(sig) => Some(sig),
            _ => Some(Signal::Pulse75Bpm),
        };
        let frame_index = cli.frames.unwrap_or(60);
        let draw_overlay = cli.overlay.is_some();
        return match snapshot::render_snapshot(
            snapshot_path,
            scene_id,
            signal,
            &settings,
            cli.seed,
            frame_index,
            draw_overlay,
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("psvl: snapshot failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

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
