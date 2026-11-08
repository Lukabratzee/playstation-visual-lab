use std::mem::size_of;
use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};

use crate::{FrameInputs, Scene, SceneInfo};

pub(crate) const INFO: SceneInfo = SceneInfo {
    id: "ps3/xmb-waves",
    title: "XMB Waves (study)",
    system: "PS3",
    experimental: true,
    description: "Layered translucent ribbons and drifting sparkles. A first approximation, not matched to firmware.",
};

const SHADER: &str = include_str!("xmb_waves.wgsl");

/// CPU mirror of the WGSL `Uniforms` struct. Field order, sizes and padding
/// must match the shader's std140-style layout; the `layout_matches_wgsl`
/// test checks this against the real shader so a mismatch cannot go unnoticed.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Uniforms {
    resolution: [f32; 2],
    time: f32,
    seed: u32,
    audio: [f32; 3],
    reactivity: f32,
    intensity: f32,
    hue: f32,
    _pad: [f32; 2],
}

/// Full-screen fragment-shader scene: one draw call, no vertex buffers.
pub struct XmbWaves {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl XmbWaves {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xmb_waves"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniform_size = NonZeroU64::new(size_of::<Uniforms>() as u64);
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("xmb_waves bind group layout"),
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
            label: Some("xmb_waves pipeline layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("xmb_waves pipeline"),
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
            label: Some("xmb_waves uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("xmb_waves bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }],
        });
        Self { pipeline, uniform_buffer, bind_group }
    }
}

impl Scene for XmbWaves {
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>) {
        let spectrum = inputs.spectrum;
        let settings = inputs.settings;
        let seed = inputs.clock.seed();
        let uniforms = Uniforms {
            // Zero-sized targets can occur transiently while a window is minimised.
            resolution: [inputs.viewport[0].max(1) as f32, inputs.viewport[1].max(1) as f32],
            // f32 time loses sub-frame precision after many hours; fine for a study.
            // ponytail: wrap or split time into integer + fraction if multi-day runs matter.
            time: inputs.clock.time() as f32,
            seed: (seed ^ (seed >> 32)) as u32,
            audio: [spectrum.bass, spectrum.mid, spectrum.high]
                .map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }),
            // Authentic mode resolves to 0 here, so audio cannot move the picture.
            reactivity: settings.effective_reactivity(),
            intensity: settings.intensity.clamp(0.0, 1.0),
            hue: settings.hue_radians,
            _pad: [0.0; 2],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn render(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn reset(&mut self) {
        // Stateless: every pixel is a pure function of clock time, seed and
        // the spectrum frame, so there is nothing to clear.
    }
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use naga::{TypeInner, front::wgsl, valid};

    use super::*;

    /// No GPU needed: the shader must parse and validate.
    #[test]
    fn wgsl_parses_and_validates() {
        let module = wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
            .validate(&module)
            .expect("WGSL failed naga validation");
    }

    /// The CPU struct must have exactly the byte layout the shader expects.
    #[test]
    fn layout_matches_wgsl() {
        let module = wgsl::parse_str(SHADER).expect("parse");
        let (members, span) = module
            .types
            .iter()
            .find_map(|(_, ty)| match (&ty.name, &ty.inner) {
                (Some(name), TypeInner::Struct { members, span }) if name == "Uniforms" => Some((members, *span)),
                _ => None,
            })
            .expect("shader declares struct Uniforms");

        let expected = [
            ("resolution", offset_of!(Uniforms, resolution)),
            ("time", offset_of!(Uniforms, time)),
            ("seed", offset_of!(Uniforms, seed)),
            ("audio", offset_of!(Uniforms, audio)),
            ("reactivity", offset_of!(Uniforms, reactivity)),
            ("intensity", offset_of!(Uniforms, intensity)),
            ("hue", offset_of!(Uniforms, hue)),
        ];
        assert_eq!(members.len(), expected.len(), "member count differs between WGSL and Rust");
        for (member, (name, offset)) in members.iter().zip(expected) {
            assert_eq!(member.name.as_deref(), Some(name));
            assert_eq!(member.offset as usize, offset, "offset of `{name}`");
        }
        assert_eq!(span as usize, size_of::<Uniforms>(), "total uniform size");
    }
}
