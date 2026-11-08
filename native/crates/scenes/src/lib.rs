//! Scene interface and the scene catalogue.
//!
//! Every scene here is an **independently authored study**. None is derived
//! from console firmware and none has been compared against a capture yet, so
//! each is flagged `experimental` until a reference comparison says otherwise
//! (docs/DECISIONS_V0.2.md, docs/REFERENCE_CAPTURE.md).

mod xmb_waves;

pub use xmb_waves::XmbWaves;

use psvl_core::{AnimationClock, SceneSettings, SpectrumFrame};

/// Everything a scene needs to draw one frame.
pub struct FrameInputs<'a> {
    pub clock: &'a AnimationClock,
    pub spectrum: &'a SpectrumFrame,
    pub settings: &'a SceneSettings,
    /// Size in pixels of the render target the scene will draw into.
    pub viewport: [u32; 2],
}

/// A visual scene.
///
/// docs/ARCHITECTURE.md lists `prepare / update / render / reset`. In Rust,
/// `prepare` is the constructor ([`create`]): it needs the device and target
/// format, and after a lost GPU device the app simply creates the scene again.
pub trait Scene {
    /// Upload this frame's parameters. All motion must be a pure function of
    /// `inputs.clock` (time and seed) and `inputs.spectrum`, never of wall-clock
    /// time or OS randomness, so that a fixed-step clock reproduces frames exactly.
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>);

    /// Record draw commands into an already-begun pass whose colour target uses
    /// the format given to [`create`].
    fn render(&self, pass: &mut wgpu::RenderPass<'_>);

    /// Drop any internal simulation state (the clock is rewound separately).
    fn reset(&mut self);
}

/// Static description of a scene for menus and diagnostics.
#[derive(Debug, PartialEq, Eq)]
pub struct SceneInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub system: &'static str,
    /// True until the scene has been compared against console captures.
    pub experimental: bool,
    pub description: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneId {
    Ps3XmbWaves,
}

impl SceneId {
    pub const ALL: [SceneId; 1] = [SceneId::Ps3XmbWaves];

    pub fn info(self) -> &'static SceneInfo {
        match self {
            SceneId::Ps3XmbWaves => &xmb_waves::INFO,
        }
    }
}

/// Build a scene's GPU resources for a render target of `target_format`.
pub fn create(id: SceneId, device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Box<dyn Scene> {
    match id {
        SceneId::Ps3XmbWaves => Box::new(XmbWaves::new(device, target_format)),
    }
}
