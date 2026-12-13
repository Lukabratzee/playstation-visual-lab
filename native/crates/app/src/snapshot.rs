//! Offscreen deterministic PNG snapshot renderer (`--snapshot <path.png>`).
//!
//! Renders a single frame of any scene on a real GPU adapter with no window
//! and writes a standard RGBA8 PNG using a zero-dependency stored-DEFLATE encoder.

use std::error::Error;
use std::path::Path;
use std::time::Instant;

use psvl_audio_core::{Analyzer, AudioSource, Signal, SyntheticSource};
use psvl_core::{AnimationClock, OverlayStyle, SceneSettings, SpectrumFrame};
use psvl_scenes::{FrameInputs, PersistencePass, SceneId};

use crate::now_playing::NowPlayingTrack;
use crate::overlay::{OverlayParams, OverlayRenderer};

const DEFAULT_WIDTH: u32 = 1280;
const DEFAULT_HEIGHT: u32 = 720;
const SAMPLE_RATE: u32 = 48_000;

pub fn render_snapshot(
    path: &Path,
    scene_id: SceneId,
    signal: Option<Signal>,
    settings: &SceneSettings,
    seed: u64,
    frame_index: u64,
    draw_overlay: bool,
) -> Result<(), Box<dyn Error>> {
    let instance =
        wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .map_err(|e| format!("no GPU adapter for snapshot: {e}"))?;

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut scene = psvl_scenes::create(scene_id, &device, format);
    let mut persistence = PersistencePass::new(&device, format);
    let mut clock = AnimationClock::fixed_step(60, seed);
    let mut analyzer = Analyzer::new(SAMPLE_RATE);
    let mut source: Option<Box<dyn AudioSource>> =
        signal.map(|sig| Box::new(SyntheticSource::new(sig, SAMPLE_RATE)) as Box<dyn AudioSource>);

    let (w, h) = (DEFAULT_WIDTH, DEFAULT_HEIGHT);
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot target"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let row_bytes = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapshot readback"),
        size: u64::from(row_bytes * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    // For PSP scenes with temporal LCD ghosting / persistence, warm up the GPU history buffer
    // across the preceding 28 frames (~0.47 s) so snapshots capture full multi-frame phosphor webs
    // and falling orange peak-hold trails!
    let gpu_warmup_start =
        if scene_id.psp_persistence_profile().is_some() { frame_index.saturating_sub(28) } else { frame_index };

    for step in 0..=frame_index {
        let t = clock.time();
        let spectrum = match source.as_mut() {
            Some(src) => analyzer.analyse_source(src.as_mut(), t).clone(),
            None => SpectrumFrame::silent(t),
        };
        if step >= gpu_warmup_start && step < frame_index {
            scene.update(&queue, &FrameInputs { clock: &clock, spectrum: &spectrum, settings, viewport: [w, h] });
            let mut warm_enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            persistence.render_scene(
                &device,
                &queue,
                &mut warm_enc,
                scene_id,
                scene.as_ref(),
                settings,
                &view,
                [w, h],
                1.0 / 60.0,
            );
            queue.submit(std::iter::once(warm_enc.finish()));
        } else if step == frame_index {
            scene.update(&queue, &FrameInputs { clock: &clock, spectrum: &spectrum, settings, viewport: [w, h] });
        }
        if clock.frame() < frame_index {
            clock.advance(0.0);
        }
    }

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    persistence.render_scene(
        &device,
        &queue,
        &mut encoder,
        scene_id,
        scene.as_ref(),
        settings,
        &view,
        [w, h],
        1.0 / 60.0,
    );

    let mut extra_commands = Vec::new();
    if draw_overlay && settings.overlay_style != OverlayStyle::Off {
        let egui_ctx = egui::Context::default();
        let mut egui_renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        let mut overlay = OverlayRenderer::new();
        let sample_track = NowPlayingTrack {
            source_app: "Music Player".to_owned(),
            title: "Dark & Long".to_owned(),
            artist: "Underworld".to_owned(),
            album: "A Tribute To Lara Croft".to_owned(),
            track_number: Some(3),
            track_count: Some(7),
            codec: Some("AAC".to_owned()),
            duration_secs: Some(249.0),
            position_secs: Some(45.0),
            sampled_at: Instant::now(),
            is_playing: true,
            track_key: "snapshot-sample".to_owned(),
            artwork: None,
        };
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let raw_input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
        let full_output = egui_ctx.run(raw_input, |ctx| {
            overlay.draw(
                ctx,
                &OverlayParams {
                    canvas: rect,
                    style: settings.overlay_style,
                    scene: scene_id,
                    live_track: Some(&sample_track),
                    only_when_playing: false,
                    fallback_source_label: "Snapshot",
                    clock_time_secs: clock.time(),
                    clock_paused: false,
                },
            );
        });
        for (id, delta) in &full_output.textures_delta.set {
            egui_renderer.update_texture(&device, &queue, *id, delta);
        }
        let paint_jobs = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
        extra_commands = egui_renderer.update_buffers(&device, &queue, &mut encoder, &paint_jobs, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("snapshot overlay"),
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
            egui_renderer.render(&mut pass, &paint_jobs, &screen);
        }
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
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes), rows_per_image: Some(h) },
        },
        size,
    );
    queue.submit(extra_commands.into_iter().chain(std::iter::once(encoder.finish())));

    readback.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("snapshot map failed"));
    device.poll(wgpu::PollType::wait_indefinitely())?;

    let mapped = readback.slice(..).get_mapped_range();
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for row in mapped.chunks(row_bytes as usize).take(h as usize) {
        pixels.extend_from_slice(&row[..(w * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();

    let png_bytes = encode_rgba_png(w, h, &pixels);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, png_bytes)?;
    eprintln!(
        "psvl: snapshot saved {} ({}x{}, scene={}, frame={})",
        path.display(),
        w,
        h,
        scene_id.info().id,
        frame_index
    );
    Ok(())
}

/// Minimal zero-dependency valid RGBA8 PNG encoder (zlib stored blocks).
fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((height as usize) * (1 + width as usize * 4));
    for row in rgba.chunks_exact((width * 4) as usize) {
        raw.push(0); // filter type 0 (None)
        raw.extend_from_slice(row);
    }

    let mut zlib = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 16);
    zlib.push(0x78); // CMF: deflate, 32K window
    zlib.push(0x01); // FLG: no dict, check bits
    let chunks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i + 1 == chunks.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    push_chunk(&mut out, *b"IHDR", &ihdr);
    push_chunk(&mut out, *b"IDAT", &zlib);
    push_chunk(&mut out, *b"IEND", &[]);
    out
}

fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32(&kind, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in kind.iter().chain(data.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
