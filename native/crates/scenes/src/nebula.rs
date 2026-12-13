//! Hardware-instanced GPU particle renderer for PSP Mode 3 (Particle Nebula).
//!
//! Computes 3D spiral-arm particle positions in the vertex shader (`480` instanced
//! quads = 2,880 vertices) instead of looping over all particles in every screen
//! pixel, cutting Retina/4K frame time from ~35 ms to <0.1 ms.

use std::mem::size_of;
use std::num::NonZeroU64;

use psvl_core::FidelityMode;

use crate::shader_scene::SceneUniforms;
use crate::{COMMON_WGSL, FrameInputs, PSP_NEBULA_WGSL, Scene};

const PARTICLE_COUNT: u32 = 560; // 14 curved 3D arms x 40 overlapping bokeh-cloud sprites

pub struct NebulaScene {
    bg_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl NebulaScene {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let wgsl = format!("{COMMON_WGSL}\n{PSP_NEBULA_WGSL}");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("psp/nebula"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });

        let uniform_size = NonZeroU64::new(size_of::<SceneUniforms>() as u64);
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("psp/nebula bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: uniform_size,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("psp/nebula layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("psp/nebula bg"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_bg"),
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

        // PSP GU-style additive sprite blending so overlapping bokeh rings sum to incandescent cream-white.
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };

        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("psp/nebula sprites"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_sprite"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_sprite"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(additive),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("psp/nebula uniforms"),
            size: size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("psp/nebula bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }],
        });

        Self { bg_pipeline, sprite_pipeline, uniform_buffer, bind_group }
    }
}

fn clean_unit(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

impl Scene for NebulaScene {
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>) {
        let spectrum = inputs.spectrum;
        let settings = inputs.settings;
        let seed = inputs.clock.seed();
        let gain = settings.sensitivity.clamp(0.1, 4.0);
        let pal = settings.psp_palette();

        let mut flags = 0_u32;
        if settings.retro_pixel_mode {
            flags |= 1;
        }
        if settings.fidelity_mode == FidelityMode::Authentic {
            flags |= 2;
        }
        if settings.theme != psvl_core::ThemeColor::Original {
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
            palette_top: [pal.top[0], pal.top[1], pal.top[2], 0.0],
            palette_bot: [pal.bottom[0], pal.bottom[1], pal.bottom[2], 0.0],
            palette_acc: [pal.accent[0], pal.accent[1], pal.accent[2], 0.0],
            bands: [[0.0; 4]; 4],
            waveform: [[0.0; 4]; 16],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn render(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.bg_pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);

        pass.set_pipeline(&self.sprite_pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..6, 0..PARTICLE_COUNT);
    }

    fn reset(&mut self) {}
}
