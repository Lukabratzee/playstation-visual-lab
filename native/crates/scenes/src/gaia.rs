//! Dedicated textured GPU scene for PS3 Gaia ("Planetary Earth").
//!
//! Uses embedded 2048x1024 public-domain NASA Blue Marble surface, MODIS cloud,
//! ocean specular, and DMSP city-lights maps (`assets/PROVENANCE.md`).

use std::mem::size_of;
use std::num::NonZeroU64;
use std::sync::OnceLock;

use psvl_core::FidelityMode;

use crate::shader_scene::SceneUniforms;
use crate::{COMMON_WGSL, FrameInputs, PS3_GAIA_WGSL, Scene};

const DAY_JPG: &[u8] = include_bytes!("../assets/gaia_day.jpg");
const MASKS_JPG: &[u8] = include_bytes!("../assets/gaia_masks.jpg");

struct DecodedMaps {
    width: u32,
    height: u32,
    day_rgba: Vec<u8>,
    masks_rgba: Vec<u8>,
}

fn maps() -> &'static DecodedMaps {
    static MAPS: OnceLock<DecodedMaps> = OnceLock::new();
    MAPS.get_or_init(|| {
        let day = image::load_from_memory_with_format(DAY_JPG, image::ImageFormat::Jpeg)
            .expect("decode embedded gaia_day.jpg")
            .into_rgba8();
        let masks = image::load_from_memory_with_format(MASKS_JPG, image::ImageFormat::Jpeg)
            .expect("decode embedded gaia_masks.jpg")
            .into_rgba8();
        assert_eq!(day.dimensions(), masks.dimensions(), "Gaia texture dimensions must match");
        let (width, height) = day.dimensions();
        DecodedMaps { width, height, day_rgba: day.into_raw(), masks_rgba: masks.into_raw() }
    })
}

pub(crate) fn full_wgsl() -> String {
    format!("{COMMON_WGSL}\n{PS3_GAIA_WGSL}")
}

pub struct GaiaScene {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    day_texture: wgpu::Texture,
    masks_texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    uploaded: bool,
}

impl GaiaScene {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let decoded = maps();
        let wgsl = full_wgsl();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ps3/gaia"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });

        let tex_size = wgpu::Extent3d { width: decoded.width, height: decoded.height, depth_or_array_layers: 1 };
        let make_tex = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: tex_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let day_texture = make_tex("gaia_day");
        let masks_texture = make_tex("gaia_masks");
        let day_view = day_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let masks_view = masks_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gaia_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let uniform_size = NonZeroU64::new(size_of::<SceneUniforms>() as u64);
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ps3/gaia bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: uniform_size,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ps3/gaia layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ps3/gaia pipeline"),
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
            label: Some("ps3/gaia uniforms"),
            size: size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ps3/gaia bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&day_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&masks_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        Self { pipeline, uniform_buffer, day_texture, masks_texture, bind_group, uploaded: false }
    }

    fn upload_textures_if_needed(&mut self, queue: &wgpu::Queue) {
        if self.uploaded {
            return;
        }
        let decoded = maps();
        let size = wgpu::Extent3d { width: decoded.width, height: decoded.height, depth_or_array_layers: 1 };
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(decoded.width * 4),
            rows_per_image: Some(decoded.height),
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.day_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &decoded.day_rgba,
            layout,
            size,
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.masks_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &decoded.masks_rgba,
            layout,
            size,
        );
        self.uploaded = true;
    }
}

fn clean_unit(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

impl Scene for GaiaScene {
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>) {
        self.upload_textures_if_needed(queue);
        let spectrum = inputs.spectrum;
        let settings = inputs.settings;
        let seed = inputs.clock.seed();
        let gain = settings.sensitivity.clamp(0.1, 4.0);
        let pal = settings.ps3_palette();

        let mut flags = 0_u32;
        if settings.fidelity_mode == FidelityMode::Authentic {
            flags |= 2;
        }
        if settings.gaia_high_res {
            flags |= 4;
        }
        if settings.theme != psvl_core::ThemeColor::Original {
            flags |= 8;
        }
        // Bits 8..15 carry `gaia_camera` (`0` = Auto-cycle all 8 RPCS3 angles, `1..=8` = locked angle).
        flags |= u32::from(settings.gaia_camera) << 8;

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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn reset(&mut self) {}
}
