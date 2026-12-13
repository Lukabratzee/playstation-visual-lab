//! PSP LCD ghosting & framebuffer temporal persistence post-processor.
//!
//! Emulates both sources of the trailing fade seen on real PSP hardware and in our
//! 60 fps lossless PPSSPP `acc1` captures:
//!   1. **PSP-1000 / PSP-2000 Sharp ASV TFT LCD response physics:** asymmetric pixel
//!      transitions (fast electrical excitation on attack, slower ~35-55 ms liquid-crystal
//!      elastic relaxation on release with warm R/G > B subpixel decay).
//!   2. **PSP 6.61 Visual Player firmware persistence:** per-mode framebuffer feedback
//!      (most notably Mode 4 Oscilloscope's ~20-frame historical phosphor waveform web
//!      and Mode 7 Parchment's lingering sepia ink flourishes).
//!
//! Accumulation runs in `Rgba16Float` ping-pong textures so exponential decay never
//! suffers from 8-bit `1/255` rounding stickiness and always settles cleanly to zero.

use std::mem::size_of;
use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use psvl_core::SceneSettings;

use crate::{Scene, SceneId};

const HISTORY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const PERSISTENCE_WGSL: &str = r#"
struct PersistUniforms {
    inv_res: vec2<f32>,
    ret_attack: f32,
    ret_release: f32,
    trail_softness: f32,
    first_frame: u32,
    dark_on_light: u32,
    retro_quantize: u32,
}

@group(0) @binding(0) var<uniform> p: PersistUniforms;
@group(0) @binding(1) var t_cur: texture_2d<f32>;
@group(0) @binding(2) var t_prev: texture_2d<f32>;
@group(0) @binding(3) var s_lin: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_accum(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy * p.inv_res;
    let cur = textureSampleLevel(t_cur, s_lin, uv, 0.0).rgb;
    if (p.first_frame != 0u) {
        return vec4<f32>(cur, 1.0);
    }

    let prev_c = textureSampleLevel(t_prev, s_lin, uv, 0.0).rgb;

    var releasing = 0.0;
    if (p.dark_on_light != 0u) {
        // Dark bars / sepia ink over a light silver or parchment canvas (Modes 5 & 7):
        // darkening = crisp attack; brightening back toward canvas = slow trailing fade.
        let cur_l = dot(cur, vec3<f32>(0.299, 0.587, 0.114));
        let prev_l = dot(prev_c, vec3<f32>(0.299, 0.587, 0.114));
        releasing = smoothstep(-0.006, 0.022, cur_l - prev_l);
    } else {
        // Luminous waves / LEDs / bokeh / phosphor / neon beads (Modes 1, 2, 3, 4, 6):
        // rising peak channel = crisp attack; falling peak channel = slow LCD / phosphor trail.
        let cur_m = max(cur.r, max(cur.g, cur.b));
        let prev_m = max(prev_c.r, max(prev_c.g, prev_c.b));
        releasing = smoothstep(-0.006, 0.022, prev_m - cur_m);
    }

    // Subtle spatial relaxation only on decaying ghost pixels (keeps static & leading edges razor-sharp).
    var prev = prev_c;
    let soft = p.trail_softness * releasing;
    if (soft > 0.001) {
        let step_uv = p.inv_res * 1.25;
        let n = 0.25 * (
            textureSampleLevel(t_prev, s_lin, uv + vec2<f32>(step_uv.x, 0.0), 0.0).rgb +
            textureSampleLevel(t_prev, s_lin, uv - vec2<f32>(step_uv.x, 0.0), 0.0).rgb +
            textureSampleLevel(t_prev, s_lin, uv + vec2<f32>(0.0, step_uv.y), 0.0).rgb +
            textureSampleLevel(t_prev, s_lin, uv - vec2<f32>(0.0, step_uv.y), 0.0).rgb
        );
        prev = mix(prev_c, n, soft);
    }

    let base_ret = mix(p.ret_attack, p.ret_release, releasing);
    // PSP-1000/2000 LCD + CCFL warm persistence: R/G relax slightly slower than B on release.
    let subpixel = mix(vec3<f32>(1.0), vec3<f32>(1.000, 0.996, 0.978), releasing);
    let ret = clamp(vec3<f32>(base_ret) * subpixel, vec3<f32>(0.0), vec3<f32>(0.985));

    var out_col = mix(cur, prev, ret);
    // Snap sub-16-bit-visible residuals cleanly to target so silence settles to exact 0.
    let diff = abs(out_col - cur);
    out_col = select(out_col, cur, diff < vec3<f32>(0.00035));
    return vec4<f32>(out_col, 1.0);
}

@fragment
fn fs_blit(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy * p.inv_res;
    var col = clamp(textureSampleLevel(t_prev, s_lin, uv, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (p.retro_quantize != 0u) {
        let steps = vec3<f32>(31.0, 63.0, 31.0);
        col = floor(col * steps + 0.5) / steps;
    }
    return vec4<f32>(col, 1.0);
}
"#;

/// Measured per-mode temporal response constants (in seconds at default `0.65` ghosting).
#[derive(Clone, Copy, Debug)]
pub struct PspPersistenceProfile {
    /// Attack time constant (seconds) when a feature lights up / arrives.
    pub attack_tau: f32,
    /// Release time constant (seconds) for the trailing LCD / framebuffer fade.
    pub release_tau: f32,
    /// Softness of decaying trail diffusion (`0.0..=0.35`).
    pub trail_softness: f32,
    /// True when active visual elements are darker than a light canvas (Modes 5 & 7).
    pub dark_on_light: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PersistUniforms {
    inv_res: [f32; 2],
    ret_attack: f32,
    ret_release: f32,
    trail_softness: f32,
    first_frame: u32,
    dark_on_light: u32,
    retro_quantize: u32,
}

struct Targets {
    width: u32,
    height: u32,
    raw_view: wgpu::TextureView,
    hist_views: [wgpu::TextureView; 2],
    accum_bgs: [wgpu::BindGroup; 2],
    blit_bgs: [wgpu::BindGroup; 2],
}

/// GPU ping-pong temporal persistence pass for PSP scenes.
pub struct PersistencePass {
    target_format: wgpu::TextureFormat,
    bgl: wgpu::BindGroupLayout,
    accum_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    targets: Option<Targets>,
    ping: usize,
    primed_scene: Option<SceneId>,
}

impl PersistencePass {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("psp_persistence"),
            source: wgpu::ShaderSource::Wgsl(PERSISTENCE_WGSL.into()),
        });

        let uniform_size = NonZeroU64::new(size_of::<PersistUniforms>() as u64);
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("psp_persistence bgl"),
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
            label: Some("psp_persistence layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let make_pipe = |label, entry, format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let accum_pipeline = make_pipe("psp_persistence accum", "fs_accum", HISTORY_FORMAT);
        let blit_pipeline = make_pipe("psp_persistence blit", "fs_blit", target_format);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("psp_persistence sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("psp_persistence uniforms"),
            size: size_of::<PersistUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            target_format,
            bgl,
            accum_pipeline,
            blit_pipeline,
            sampler,
            uniform_buffer,
            targets: None,
            ping: 0,
            primed_scene: None,
        }
    }

    /// Clear history on scene restart or device rebuild so old frames never bleed across cuts.
    pub fn reset(&mut self) {
        self.primed_scene = None;
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        if self.targets.as_ref().is_some_and(|t| t.width == w && t.height == h) {
            return;
        }

        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;

        let raw_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("psp_raw_frame"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.target_format,
            usage,
            view_formats: &[],
        });
        let raw_view = raw_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let make_hist = |label| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HISTORY_FORMAT,
                usage,
                view_formats: &[],
            });
            tex.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let h0 = make_hist("psp_hist_0");
        let h1 = make_hist("psp_hist_1");

        let make_bg = |label, prev_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.uniform_buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&raw_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(prev_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        };

        // `accum_bgs[ping]` reads `hist_views[ping]` as `t_prev` while writing `hist_views[1 - ping]`.
        let accum_bgs = [make_bg("psp_accum_0", &h0), make_bg("psp_accum_1", &h1)];
        // `blit_bgs[next]` reads `hist_views[next]` as `t_prev` to present to the output view.
        let blit_bgs = [make_bg("psp_blit_0", &h0), make_bg("psp_blit_1", &h1)];

        self.targets = Some(Targets { width: w, height: h, raw_view, hist_views: [h0, h1], accum_bgs, blit_bgs });
        self.ping = 0;
        self.primed_scene = None;
    }

    /// Render `scene` into `output_view`, automatically applying PSP LCD ghosting & temporal
    /// framebuffer persistence when `scene_id` is a PSP visualiser and `psp_lcd_ghosting > 0`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene_id: SceneId,
        scene: &dyn Scene,
        settings: &SceneSettings,
        output_view: &wgpu::TextureView,
        viewport: [u32; 2],
        dt_secs: f64,
    ) {
        let ghosting = settings.psp_lcd_ghosting.clamp(0.0, 1.0);
        let Some(profile) = scene_id.psp_persistence_profile().filter(|_| ghosting > 0.01) else {
            self.primed_scene = None;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene_direct"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output_view,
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
            scene.render(&mut pass);
            return;
        };

        self.ensure_targets(device, viewport[0], viewport[1]);
        let first_frame = self.primed_scene != Some(scene_id);
        self.primed_scene = Some(scene_id);

        // When paused after priming (`dt_secs <= 0.0`), freeze and present the accumulated history
        // buffer as-is so multi-frame oscilloscope phosphor webs & LCD trails do not decay while paused.
        if !first_frame && dt_secs <= 0.0 {
            let targets = self.targets.as_ref().expect("targets ensured");
            let uniforms = PersistUniforms {
                inv_res: [1.0 / targets.width as f32, 1.0 / targets.height as f32],
                ret_attack: 0.0,
                ret_release: 0.0,
                trail_softness: 0.0,
                first_frame: 0,
                dark_on_light: u32::from(profile.dark_on_light),
                retro_quantize: u32::from(settings.retro_pixel_mode),
            };
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("psp_persistence_paused_blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output_view,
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
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &targets.blit_bgs[self.ping], &[]);
            pass.draw(0..3, 0..1);
            return;
        }

        // Normalize slider so `0.65` = 1.0x measured PSP hardware persistence, `1.0` = ~1.65x lush trail.
        let scale = (ghosting / 0.65).powf(1.15);
        let dt = if dt_secs > 0.0 && dt_secs.is_finite() {
            (dt_secs as f32).clamp(1.0 / 240.0, 1.0 / 15.0)
        } else {
            1.0 / 60.0
        };
        let ret_attack = (-dt / (profile.attack_tau * scale).max(1.0e-4)).exp().clamp(0.0, 0.72);
        let ret_release = (-dt / (profile.release_tau * scale).max(1.0e-4)).exp().clamp(0.0, 0.965);

        let targets = self.targets.as_ref().expect("targets ensured");
        let uniforms = PersistUniforms {
            inv_res: [1.0 / targets.width as f32, 1.0 / targets.height as f32],
            ret_attack,
            ret_release,
            trail_softness: (profile.trail_softness * scale.min(1.35)).clamp(0.0, 0.40),
            first_frame: u32::from(first_frame),
            dark_on_light: u32::from(profile.dark_on_light),
            retro_quantize: u32::from(settings.retro_pixel_mode),
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let prev_idx = self.ping;
        let next_idx = 1 - self.ping;

        // 1. Render crisp current scene frame into `raw_view`.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("psp_scene_raw"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.raw_view,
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
            scene.render(&mut pass);
        }

        // 2. Accumulate `raw_view` + `hist_views[prev_idx]` -> `hist_views[next_idx]` in `Rgba16Float`.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("psp_persistence_accum"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.hist_views[next_idx],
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
            pass.set_pipeline(&self.accum_pipeline);
            pass.set_bind_group(0, &targets.accum_bgs[prev_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        // 3. Present `hist_views[next_idx]` to `output_view`.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("psp_persistence_blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output_view,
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
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &targets.blit_bgs[next_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        self.ping = next_idx;
    }
}
