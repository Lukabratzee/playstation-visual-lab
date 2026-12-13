//! Renders the XMB-wave study offscreen on a real GPU adapter (Metal on the
//! Mac) and inspects the pixels. No window or display is needed.
//!
//! These tests fail loudly when no adapter exists. On GPU-less CI set
//! `PSVL_SKIP_GPU_TESTS=1` to skip them explicitly rather than silently pass.
//! Set `PSVL_DUMP_DIR=<dir>` to also write each rendered frame as a PPM image.

use std::sync::OnceLock;

use psvl_core::{AnimationClock, FidelityMode, SceneSettings, SpectrumFrame};
use psvl_scenes::{FrameInputs, Scene, SceneId};

const W: u32 = 320;
const H: u32 = 180;
/// Non-sRGB, like the swapchain format the app picks (see app/src/gpu.rs), so
/// shader output values are stored as-is, matching the browser canvas.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<&'static Gpu> {
    static GPU: OnceLock<Option<Gpu>> = OnceLock::new();
    GPU.get_or_init(|| {
        if std::env::var_os("PSVL_SKIP_GPU_TESTS").is_some() {
            eprintln!("PSVL_SKIP_GPU_TESTS set: skipping GPU tests");
            return None;
        }
        let instance =
            wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..Default::default() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .expect("no GPU adapter found (set PSVL_SKIP_GPU_TESTS=1 to skip GPU tests)");
        let info = adapter.get_info();
        eprintln!("GPU test adapter: {} / backend {:?} / {:?}", info.name, info.backend, info.device_type);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("failed to create GPU device");
        Some(Gpu { device, queue })
    })
    .as_ref()
}

/// A fixed-step 60 Hz clock advanced to `frame`.
fn clock_at(frame: u32, seed: u64) -> AnimationClock {
    let mut clock = AnimationClock::fixed_step(60, seed);
    for _ in 0..frame {
        clock.advance(0.0);
    }
    clock
}

fn test_settings() -> SceneSettings {
    // Pin month & noon hour so frame-comparison tests stay 100% deterministic even when the
    // host wall clock crosses a minute boundary during PS3 Original sunset/sunrise fades.
    SceneSettings { month_override: Some(6), hour_override: Some(12.0), ..SceneSettings::default() }
}

fn spectrum(bass: f32, mid: f32, high: f32) -> SpectrumFrame {
    SpectrumFrame { bass, mid, high, rms: 0.3, silent: false, ..SpectrumFrame::default() }
}

/// Render one frame and return tightly packed RGBA8 pixels (W * H * 4 bytes).
fn render(name: &str, clock: &AnimationClock, spectrum: &SpectrumFrame, settings: &SceneSettings) -> Vec<u8> {
    let gpu = gpu().expect("GPU required");
    let mut scene = psvl_scenes::create(SceneId::Ps3XmbWaves, &gpu.device, FORMAT);
    draw(gpu, scene.as_mut(), name, clock, spectrum, settings)
}

fn draw(
    gpu: &Gpu,
    scene: &mut dyn Scene,
    name: &str,
    clock: &AnimationClock,
    spectrum: &SpectrumFrame,
    settings: &SceneSettings,
) -> Vec<u8> {
    scene.update(&gpu.queue, &FrameInputs { clock, spectrum, settings, viewport: [W, H] });

    let size = wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("headless target"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    // Buffer rows must be 256-byte aligned for texture -> buffer copies.
    let row_bytes = (W * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row_bytes * H),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("headless pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        scene.render(&mut pass);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes), rows_per_image: Some(H) },
        },
        size,
    );
    gpu.queue.submit([encoder.finish()]);

    readback.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("buffer map failed"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("GPU poll failed");

    let mapped = readback.slice(..).get_mapped_range();
    let mut pixels = Vec::with_capacity((W * H * 4) as usize);
    for row in mapped.chunks(row_bytes as usize).take(H as usize) {
        pixels.extend_from_slice(&row[..(W * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();

    if let Some(dir) = std::env::var_os("PSVL_DUMP_DIR") {
        let path = std::path::Path::new(&dir).join(format!("{name}.ppm"));
        let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
        ppm.extend(pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
        std::fs::write(&path, ppm).expect("write PPM dump");
        eprintln!("wrote {}", path.display());
    }
    pixels
}

fn differing_pixels(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x, y)| x != y).count()
}

fn luma(p: &[u8]) -> f32 {
    0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])
}

#[test]
fn renders_an_opaque_lit_image_with_structure() {
    if gpu().is_none() {
        return;
    }
    let pixels = render("xmb_t1s", &clock_at(60, 1), &SpectrumFrame::default(), &test_settings());
    assert_eq!(pixels.len(), (W * H * 4) as usize);
    assert!(pixels.chunks_exact(4).all(|p| p[3] == 255), "output must be fully opaque");
    let lumas: Vec<f32> = pixels.chunks_exact(4).map(luma).collect();
    let (min, max) = lumas.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &l| (lo.min(l), hi.max(l)));
    let mean = lumas.iter().sum::<f32>() / lumas.len() as f32;
    assert!(max - min > 60.0, "image is flat: luma range {min}..{max}");
    assert!((20.0..200.0).contains(&mean), "implausible mean brightness {mean}");
}

#[test]
fn same_inputs_give_byte_identical_frames() {
    if gpu().is_none() {
        return;
    }
    let (clock, audio, settings) = (clock_at(90, 7), spectrum(0.5, 0.2, 0.1), test_settings());
    assert_eq!(render("repeat_a", &clock, &audio, &settings), render("repeat_b", &clock, &audio, &settings));
}

#[test]
fn animation_time_moves_the_picture() {
    if gpu().is_none() {
        return;
    }
    let settings = test_settings();
    let a = render("xmb_t0s", &clock_at(0, 1), &SpectrumFrame::default(), &settings);
    let b = render("xmb_t5s", &clock_at(300, 1), &SpectrumFrame::default(), &settings);
    let changed = differing_pixels(&a, &b);
    assert!(changed > (W * H / 20) as usize, "only {changed} pixels changed between t=0 and t=5 s");
}

#[test]
fn seed_selects_the_sparkle_pattern() {
    if gpu().is_none() {
        return;
    }
    let (audio, settings) = (SpectrumFrame::default(), test_settings());
    let one = render("seed1", &clock_at(120, 1), &audio, &settings);
    let one_again = render("seed1_again", &clock_at(120, 1), &audio, &settings);
    let two = render("seed2", &clock_at(120, 2), &audio, &settings);
    assert_eq!(differing_pixels(&one, &one_again), 0, "same seed must reproduce the frame");
    assert!(differing_pixels(&one, &two) > 0, "a different seed must move the sparkles");
}

#[test]
fn authentic_mode_ignores_audio_and_enhanced_mode_reacts() {
    if gpu().is_none() {
        return;
    }
    let clock = clock_at(100, 3);
    let (quiet, loud) = (SpectrumFrame::default(), spectrum(1.0, 0.8, 0.6));

    let authentic = SceneSettings { fidelity_mode: FidelityMode::Authentic, reactivity: 1.0, ..test_settings() };
    assert_eq!(
        differing_pixels(
            &render("auth_quiet", &clock, &quiet, &authentic),
            &render("auth_loud", &clock, &loud, &authentic)
        ),
        0,
        "Authentic mode: audio must not change the picture"
    );

    let enhanced = SceneSettings { fidelity_mode: FidelityMode::Enhanced, reactivity: 1.0, ..test_settings() };
    let changed = differing_pixels(
        &render("enh_quiet", &clock, &quiet, &enhanced),
        &render("enh_loud", &clock, &loud, &enhanced),
    );
    assert!(changed > 100, "Enhanced mode: loud bass should visibly move the ribbons ({changed} pixels)");
}

#[test]
fn intensity_and_hue_reach_the_shader() {
    if gpu().is_none() {
        return;
    }
    let (clock, audio) = (clock_at(30, 1), SpectrumFrame::default());
    let base = test_settings();
    let reference = render("settings_base", &clock, &audio, &base);
    let dim = render("settings_dim", &clock, &audio, &SceneSettings { intensity: 0.1, ..base });
    let shifted = render("settings_hue", &clock, &audio, &SceneSettings { hue_radians: 2.0, ..base });
    assert!(differing_pixels(&reference, &dim) > 100, "intensity has no effect");
    assert!(differing_pixels(&reference, &shifted) > (W * H / 2) as usize, "hue has no effect");
}

#[test]
fn every_scene_renders_an_opaque_non_blank_image() {
    let Some(gpu) = gpu() else { return };
    let clock = clock_at(90, 42);
    let mut audio = spectrum(0.7, 0.5, 0.4);
    for (i, b) in audio.bands.iter_mut().enumerate() {
        *b = 0.25 + 0.65 * ((i as f32 / 15.0) * std::f32::consts::PI).sin();
    }
    for (i, w) in audio.waveform.iter_mut().enumerate() {
        *w = 0.55 * (i as f32 * 0.4).sin();
    }
    let settings = SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() };

    for id in SceneId::ALL {
        let mut scene = psvl_scenes::create(id, &gpu.device, FORMAT);
        let pixels = draw(gpu, scene.as_mut(), id.info().id, &clock, &audio, &settings);
        assert_eq!(pixels.len(), (W * H * 4) as usize, "{}", id.info().id);
        assert!(pixels.chunks_exact(4).all(|p| p[3] == 255), "{}: must be opaque", id.info().id);
        let lumas: Vec<f32> = pixels.chunks_exact(4).map(luma).collect();
        let (min, max) = lumas.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &l| (lo.min(l), hi.max(l)));
        assert!(max - min > 12.0, "{}: image is flat (luma {min:.1}..{max:.1})", id.info().id);
    }
}

#[test]
fn psp_persistence_pass_retains_ghost_trails_and_decays_cleanly() {
    let Some(gpu) = gpu() else { return };
    use psvl_scenes::PersistencePass;

    let mut scene = psvl_scenes::create(SceneId::PspOscilloscope, &gpu.device, FORMAT);
    let mut pass = PersistencePass::new(&gpu.device, FORMAT);

    let size = wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("persist test target"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let row_bytes = (W * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("persist readback"),
        size: u64::from(row_bytes * H),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let run_seq = |ghosting: f32, scene: &mut dyn Scene, pass: &mut PersistencePass| -> Vec<u8> {
        scene.reset();
        pass.reset();
        let settings =
            SceneSettings { fidelity_mode: FidelityMode::Enhanced, psp_lcd_ghosting: ghosting, ..test_settings() };
        for f in 0..16_u32 {
            let clk = clock_at(f, 7);
            let mut audio = spectrum(0.8, 0.6, 0.4);
            for (i, w) in audio.waveform.iter_mut().enumerate() {
                // Shift waveform phase across frames so frame 0..14 sit at different y coordinates than frame 15.
                *w = 0.75 * (i as f32 * 0.25 + f as f32 * 0.45).sin();
            }
            scene.update(
                &gpu.queue,
                &FrameInputs { clock: &clk, spectrum: &audio, settings: &settings, viewport: [W, H] },
            );
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            pass.render_scene(
                &gpu.device,
                &gpu.queue,
                &mut enc,
                SceneId::PspOscilloscope,
                scene,
                &settings,
                &view,
                [W, H],
                1.0 / 60.0,
            );
            if f == 15 {
                enc.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &readback,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row_bytes),
                            rows_per_image: Some(H),
                        },
                    },
                    size,
                );
            }
            gpu.queue.submit([enc.finish()]);
        }
        readback.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map failed"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll failed");
        let mapped = readback.slice(..).get_mapped_range();
        let mut pixels = Vec::with_capacity((W * H * 4) as usize);
        for row in mapped.chunks(row_bytes as usize).take(H as usize) {
            pixels.extend_from_slice(&row[..(W * 4) as usize]);
        }
        drop(mapped);
        readback.unmap();
        pixels
    };

    let no_ghost = run_seq(0.0, scene.as_mut(), &mut pass);
    let with_ghost = run_seq(0.65, scene.as_mut(), &mut pass);

    let lit_no_ghost = no_ghost.chunks_exact(4).filter(|p| luma(p) > 8.0).count();
    let lit_with_ghost = with_ghost.chunks_exact(4).filter(|p| luma(p) > 8.0).count();
    assert!(
        lit_with_ghost > lit_no_ghost * 2,
        "expected multi-frame phosphor web with PSP ghosting ({lit_with_ghost} lit px vs {lit_no_ghost} without)"
    );
}
