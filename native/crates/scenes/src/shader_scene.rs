//! Shared full-screen WGSL scene runner and uniform buffer contract.
//!
//! Every full-screen visualiser scene shares one 16-byte-aligned `SceneUniforms`
//! layout so `naga` can validate both WGSL syntax and exact struct offsets for
//! every scene in the catalogue.

use std::mem::size_of;
use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use psvl_core::{FidelityMode, ThemeColor};

use crate::{FrameInputs, Scene};

/// Shared CPU/GPU uniform block (416 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub seed: u32,
    /// Sensitivity-scaled `[bass, mid, high, rms]` clamped to `0..=1`.
    pub audio: [f32; 4],
    /// Effective reactivity (`0.0` in Authentic mode, `0..=1` in Enhanced).
    pub reactivity: f32,
    pub intensity: f32,
    pub hue: f32,
    /// Bit 0 = retro 480x272 / 16-bit mode (PSP), Bit 1 = Authentic mode.
    pub flags: u32,
    /// Resolved theme palette top RGB (fourth lane unused).
    pub palette_top: [f32; 4],
    /// Resolved theme palette bottom RGB (fourth lane unused).
    pub palette_bot: [f32; 4],
    /// Resolved theme palette ribbon/accent RGB (fourth lane unused).
    pub palette_acc: [f32; 4],
    /// 16 log-spaced spectrum bands (0..=1), packed into 4 `vec4<f32>`s.
    pub bands: [[f32; 4]; 4],
    /// 64 mono PCM waveform samples (-1..=1), packed into 16 `vec4<f32>`s.
    pub waveform: [[f32; 4]; 16],
}

/// Which console palette family a scene draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteSystem {
    Ps3,
    Psp,
}

/// Generic full-screen fragment-shader scene (one draw call, no vertex buffer).
pub struct ShaderScene {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    palette_system: PaletteSystem,
    uses_peak_hold: bool,
    peaks: [f32; 16],
    hold_timers: [f32; 16],
    last_time: Option<f64>,
}

impl ShaderScene {
    pub fn new(
        label: &'static str,
        shader_wgsl: &str,
        palette_system: PaletteSystem,
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(shader_wgsl.into()),
        });
        let uniform_size = NonZeroU64::new(size_of::<SceneUniforms>() as u64);
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: uniform_size,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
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
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }],
        });
        let uses_peak_hold = matches!(label, "psp/dot-spectrum" | "psp/bars");
        Self {
            pipeline,
            uniform_buffer,
            bind_group,
            palette_system,
            uses_peak_hold,
            peaks: [0.0; 16],
            hold_timers: [0.0; 16],
            last_time: None,
        }
    }
}

fn clean_unit(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

fn clean_signed(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }
}

impl Scene for ShaderScene {
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>) {
        let spectrum = inputs.spectrum;
        let settings = inputs.settings;
        let seed = inputs.clock.seed();
        let gain = settings.sensitivity.clamp(0.1, 4.0);

        let palette = match self.palette_system {
            PaletteSystem::Ps3 => settings.ps3_palette(),
            PaletteSystem::Psp => settings.psp_palette(),
        };

        let mut bands = [[0.0_f32; 4]; 4];
        for i in 0..16 {
            bands[i / 4][i % 4] = clean_unit(spectrum.bands[i] * gain);
        }

        let mut waveform = [[0.0_f32; 4]; 16];
        if self.uses_peak_hold {
            let now_t = inputs.clock.time();
            let dt = match self.last_time {
                Some(prev) if now_t >= prev => ((now_t - prev) as f32).clamp(0.0, 0.25),
                _ => {
                    self.peaks = [0.0; 16];
                    self.hold_timers = [0.0; 16];
                    0.0
                }
            };
            self.last_time = Some(now_t);
            for i in 0..16 {
                let lvl = bands[i / 4][i % 4];
                if lvl >= self.peaks[i] {
                    self.peaks[i] = lvl;
                    self.hold_timers[i] = 0.20;
                } else if self.hold_timers[i] > 0.0 {
                    self.hold_timers[i] = (self.hold_timers[i] - dt).max(0.0);
                } else {
                    self.peaks[i] = (self.peaks[i] - dt * 0.66).max(lvl);
                }
                if self.peaks[i] < 0.004 {
                    self.peaks[i] = 0.0;
                }
                waveform[i / 4][i % 4] = self.peaks[i];
            }
        } else {
            for i in 0..64 {
                waveform[i / 4][i % 4] = clean_signed(spectrum.waveform[i] * gain);
            }
        }

        let mut flags = 0_u32;
        if settings.retro_pixel_mode {
            flags |= 1;
        }
        if settings.fidelity_mode == FidelityMode::Authentic {
            flags |= 2;
        }
        if settings.theme != ThemeColor::Original {
            flags |= 8;
        }
        if settings.psp_lcd_ghosting > 0.01 {
            flags |= 16;
        }

        let uniforms = SceneUniforms {
            resolution: [inputs.viewport[0].max(1) as f32, inputs.viewport[1].max(1) as f32],
            time: inputs.clock.time() as f32,
            seed: (seed ^ (seed >> 32)) as u32,
            audio: [
                clean_unit(spectrum.bass * gain),
                clean_unit(spectrum.mid * gain),
                clean_unit(spectrum.high * gain),
                clean_unit(spectrum.rms * gain),
            ],
            reactivity: settings.effective_reactivity(),
            intensity: settings.intensity.clamp(0.0, 1.0),
            hue: settings.hue_radians,
            flags,
            palette_top: [palette.top[0], palette.top[1], palette.top[2], 0.0],
            palette_bot: [palette.bottom[0], palette.bottom[1], palette.bottom[2], 0.0],
            palette_acc: [palette.accent[0], palette.accent[1], palette.accent[2], 0.0],
            bands,
            waveform,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn render(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn reset(&mut self) {
        self.peaks = [0.0; 16];
        self.hold_timers = [0.0; 16];
        self.last_time = None;
    }
}

#[cfg(test)]
pub(crate) fn assert_wgsl_valid(name: &str, shader_src: &str) {
    use std::mem::offset_of;

    use naga::{TypeInner, front::wgsl, valid};

    let module = wgsl::parse_str(shader_src)
        .unwrap_or_else(|e| panic!("{name}: WGSL parse error:\n{}", e.emit_to_string(shader_src)));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: WGSL validation failed: {e}"));

    let (members, span) = module
        .types
        .iter()
        .find_map(|(_, ty)| match (&ty.name, &ty.inner) {
            (Some(n), TypeInner::Struct { members, span }) if n == "Uniforms" => Some((members, *span)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name}: shader must declare struct Uniforms"));

    let expected = [
        ("resolution", offset_of!(SceneUniforms, resolution)),
        ("time", offset_of!(SceneUniforms, time)),
        ("seed", offset_of!(SceneUniforms, seed)),
        ("audio", offset_of!(SceneUniforms, audio)),
        ("reactivity", offset_of!(SceneUniforms, reactivity)),
        ("intensity", offset_of!(SceneUniforms, intensity)),
        ("hue", offset_of!(SceneUniforms, hue)),
        ("flags", offset_of!(SceneUniforms, flags)),
        ("palette_top", offset_of!(SceneUniforms, palette_top)),
        ("palette_bot", offset_of!(SceneUniforms, palette_bot)),
        ("palette_acc", offset_of!(SceneUniforms, palette_acc)),
        ("bands", offset_of!(SceneUniforms, bands)),
        ("waveform", offset_of!(SceneUniforms, waveform)),
    ];
    assert_eq!(members.len(), expected.len(), "{name}: member count differs between WGSL and Rust");
    for (member, (field, offset)) in members.iter().zip(expected) {
        assert_eq!(member.name.as_deref(), Some(field), "{name}: field name mismatch");
        assert_eq!(member.offset as usize, offset, "{name}: offset mismatch for `{field}`");
    }
    assert_eq!(span as usize, size_of::<SceneUniforms>(), "{name}: total Uniforms size mismatch");
}
