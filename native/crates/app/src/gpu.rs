//! GPU context: instance, surface, adapter, device and queue, plus the
//! explicit resize / device-loss handling the first-session gate asks for.
//!
//! The instance and surface outlive a device loss. Only the adapter, device and
//! queue are rebuilt ([`Gpu::rebuild_device`]), which avoids creating a second
//! surface for the same window.

use std::error::Error;
use std::sync::{Arc, Mutex};

use winit::window::Window;

pub struct Gpu {
    /// Adapter facts shown in diagnostics and the test log.
    pub info: wgpu::AdapterInfo,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    instance: wgpu::Instance,
    /// Filled by wgpu's device-lost callback with "<reason>: <message>".
    lost: Arc<Mutex<Option<String>>>,
}

/// Metal on macOS (explicitly, per ADR-002), Vulkan + DX12 on Windows (so both
/// can be profiled), Vulkan elsewhere. `WGPU_BACKEND` overrides.
fn default_backends() -> wgpu::Backends {
    if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else if cfg!(target_os = "windows") {
        wgpu::Backends::VULKAN | wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    }
}

impl Gpu {
    pub fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let backends = wgpu::Backends::from_env().unwrap_or_else(default_backends);
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
        let surface = instance.create_surface(window.clone())?;
        let size = window.inner_size();
        let (info, device, queue, config, lost) = open_device(&instance, &surface, [size.width, size.height])?;
        Ok(Self { info, device, queue, surface, config, instance, lost })
    }

    /// Recreate adapter, device and queue after a loss, keeping instance and surface.
    pub fn rebuild_device(&mut self, window_size: [u32; 2]) -> Result<(), Box<dyn Error>> {
        let (info, device, queue, config, lost) = open_device(&self.instance, &self.surface, window_size)?;
        (self.info, self.device, self.queue, self.config, self.lost) = (info, device, queue, config, lost);
        Ok(())
    }

    /// Returns the reason once if the device has been lost since the last call.
    pub fn take_device_loss(&self) -> Option<String> {
        self.lost.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// Current surface size in physical pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Resize the swapchain to a new physical size. Zero sizes (a minimised
    /// window on some platforms) are ignored: configuring a zero-sized surface
    /// is a wgpu validation error.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || [width, height] == self.size() {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Re-apply the current configuration (after `Outdated` / `Lost` surface errors).
    pub fn reconfigure(&self) {
        self.surface.configure(&self.device, &self.config);
    }
}

type Opened = (wgpu::AdapterInfo, wgpu::Device, wgpu::Queue, wgpu::SurfaceConfiguration, Arc<Mutex<Option<String>>>);

fn open_device(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'static>,
    size: [u32; 2],
) -> Result<Opened, Box<dyn Error>> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance),
        compatible_surface: Some(surface),
        force_fallback_adapter: false,
    }))?;
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(
        adapter.request_device(&wgpu::DeviceDescriptor { label: Some("psvl device"), ..Default::default() }),
    )?;

    let lost = Arc::new(Mutex::new(None));
    let lost_for_callback = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        *lost_for_callback.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{reason:?}: {message}"));
    });
    // The default handler panics. After a device loss, ordinary calls report
    // errors until the app has rebuilt the device, so log instead of crashing.
    device.on_uncaptured_error(Arc::new(|error| eprintln!("[wgpu] uncaptured error: {error}")));

    let caps = surface.get_capabilities(&adapter);
    // Non-sRGB so shader output is written as-is, like the browser canvas the
    // studies were tuned in, and as egui-wgpu expects. Colour management gets
    // revisited once captures give us something to match.
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size[0].max(1),
        height: size[1].max(1),
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
    };
    surface.configure(&device, &config);
    Ok((info, device, queue, config, lost))
}
