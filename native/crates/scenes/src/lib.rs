//! Scene interface and the full v1 PlayStation visualiser catalogue (3 PS3 + 7 PSP).
//!
//! Every scene here is an **independently authored study** informed by the Session 2
//! RPCS3 and PPSSPP reference captures. None is derived from console firmware.

mod gaia;
mod nebula;
mod persistence;
mod shader_scene;

use gaia::GaiaScene;
use nebula::NebulaScene;
pub use persistence::{PersistencePass, PspPersistenceProfile};
use psvl_core::{AnimationClock, SceneSettings, SpectrumFrame};
use shader_scene::{PaletteSystem, ShaderScene};

const COMMON_WGSL: &str = include_str!("shaders/common.wgsl");
const PS3_XMB_WAVES_WGSL: &str = include_str!("shaders/ps3_xmb_waves.wgsl");
const PS3_CANYON_WGSL: &str = include_str!("shaders/ps3_canyon.wgsl");
const PS3_GAIA_WGSL: &str = include_str!("shaders/ps3_gaia.wgsl");
const PSP_WAVE_WGSL: &str = include_str!("shaders/psp_wave.wgsl");
const PSP_DOT_SPECTRUM_WGSL: &str = include_str!("shaders/psp_dot_spectrum.wgsl");
const PSP_NEBULA_WGSL: &str = include_str!("shaders/psp_nebula.wgsl");
const PSP_OSCILLOSCOPE_WGSL: &str = include_str!("shaders/psp_oscilloscope.wgsl");
const PSP_BARS_WGSL: &str = include_str!("shaders/psp_bars.wgsl");
const PSP_GREEN_CURL_WGSL: &str = include_str!("shaders/psp_green_curl.wgsl");
const PSP_PAPER_RIPPLE_WGSL: &str = include_str!("shaders/psp_paper_ripple.wgsl");

/// Everything a scene needs to draw one frame.
pub struct FrameInputs<'a> {
    pub clock: &'a AnimationClock,
    pub spectrum: &'a SpectrumFrame,
    pub settings: &'a SceneSettings,
    /// Size in pixels of the render target the scene will draw into.
    pub viewport: [u32; 2],
}

/// A visual scene.
pub trait Scene {
    /// Upload this frame's parameters. All motion is a pure function of
    /// `inputs.clock` (time and seed), `inputs.spectrum`, and `inputs.settings`.
    fn update(&mut self, queue: &wgpu::Queue, inputs: &FrameInputs<'_>);

    /// Record draw commands into an already-begun pass.
    fn render(&self, pass: &mut wgpu::RenderPass<'_>);

    /// Drop any internal simulation state (the clock is rewound separately).
    fn reset(&mut self);
}

/// Static description of a scene for menus, toasts, and diagnostics.
#[derive(Debug, PartialEq, Eq)]
pub struct SceneInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub system: &'static str,
    /// True until matched quantitatively against console captures.
    pub experimental: bool,
    pub description: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneId {
    Ps3XmbWaves,
    Ps3Canyon,
    Ps3Gaia,
    PspWave,
    PspDotSpectrum,
    PspNebula,
    PspOscilloscope,
    PspBars,
    PspGreenCurl,
    PspPaperRipple,
}

const INFOS: [SceneInfo; 10] = [
    SceneInfo {
        id: "ps3/xmb-waves",
        title: "XMB Waves",
        system: "PS3",
        experimental: true,
        description: "Silky layered ribbons and drifting sparkles over the measured PS3 theme/month/time-of-day backdrop.",
    },
    SceneInfo {
        id: "ps3/canyon",
        title: "Canyon",
        system: "PS3",
        experimental: true,
        description: "PS3 Music Visualiser #2: 3D canyon valley flight across 5 procedural worlds with glossy specular ridges.",
    },
    SceneInfo {
        id: "ps3/gaia",
        title: "Gaia",
        system: "PS3",
        experimental: true,
        description: "PS3 Music Visualiser #3: 3D planetary Earth with all 8 sweeping RPCS3 orbital animation cycles (press C/V).",
    },
    SceneInfo {
        id: "psp/wave",
        title: "Wave (Mode 1)",
        system: "PSP",
        experimental: true,
        description: "Classic PSP layered translucent sine-wave bands tinted by the active PSP theme colour.",
    },
    SceneInfo {
        id: "psp/dot-spectrum",
        title: "Dot Spectrum (Mode 2)",
        system: "PSP",
        experimental: true,
        description: "12-column glowing cyan dot-matrix analyser with falling orange peak-hold dots and LCD trails.",
    },
    SceneInfo {
        id: "psp/nebula",
        title: "Particle Nebula (Mode 3)",
        system: "PSP",
        experimental: true,
        description: "Swirling emerald-and-white luminous bokeh cloud vortex with soft PSP LCD afterimage.",
    },
    SceneInfo {
        id: "psp/oscilloscope",
        title: "Oscilloscope (Mode 4)",
        system: "PSP",
        experimental: true,
        description: "Single live phosphor audio waveform painting a decaying ~20-frame 3D web of historical echoes.",
    },
    SceneInfo {
        id: "psp/bars",
        title: "Retro Bars (Mode 5)",
        system: "PSP",
        experimental: true,
        description: "Chunky square-block spectrum bars on silver-grey with fading translucent ghost blocks.",
    },
    SceneInfo {
        id: "psp/green-curl",
        title: "Green Curl (Mode 6)",
        system: "PSP",
        experimental: true,
        description: "Vibrant lime-green canvas with a dancing luminous neon light-ribbon curl.",
    },
    SceneInfo {
        id: "psp/paper-ripple",
        title: "Parchment (Mode 7)",
        system: "PSP",
        experimental: true,
        description: "Official PSP 6.61 Visual Player Mode 7: warm terracotta parchment with wandering hairline ink tendrils.",
    },
];

/// Selectable Gaia camera presets (`0` = Auto-cycle all 8 RPCS3 cycles, `1..=8` = locked cycle).
pub const GAIA_CAMERA_NAMES: [&str; 9] = [
    "Auto Cycle (All 8 PS3 Sequences)",
    "1 \u{b7} Orbital Phase Eclipse",
    "2 \u{b7} Blazing Glint Fly-By",
    "3 \u{b7} Diamond-Ring Sunrise",
    "4 \u{b7} Low-Orbit Cyclone Dawn",
    "5 \u{b7} Earthrise Horizon",
    "6 \u{b7} Lunar Eclipse & Corona",
    "7 \u{b7} Close Pacific Glint Pass",
    "8 \u{b7} Twilight Space Approach",
];

impl SceneId {
    pub const ALL: [SceneId; 10] = [
        SceneId::Ps3XmbWaves,
        SceneId::Ps3Canyon,
        SceneId::Ps3Gaia,
        SceneId::PspWave,
        SceneId::PspDotSpectrum,
        SceneId::PspNebula,
        SceneId::PspOscilloscope,
        SceneId::PspBars,
        SceneId::PspGreenCurl,
        SceneId::PspPaperRipple,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&id| id == self).unwrap_or(0)
    }

    pub fn info(self) -> &'static SceneInfo {
        &INFOS[self.index()]
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn from_id(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|&id| id.info().id.eq_ignore_ascii_case(text))
    }

    /// Per-mode PSP-1000/2000 LCD + firmware temporal persistence profile (`None` for PS3 scenes).
    pub fn psp_persistence_profile(self) -> Option<PspPersistenceProfile> {
        match self {
            SceneId::Ps3XmbWaves | SceneId::Ps3Canyon | SceneId::Ps3Gaia => None,
            SceneId::PspWave => Some(PspPersistenceProfile {
                attack_tau: 0.022,
                release_tau: 0.068,
                trail_softness: 0.08,
                dark_on_light: false,
            }),
            SceneId::PspDotSpectrum => Some(PspPersistenceProfile {
                attack_tau: 0.007,
                release_tau: 0.072,
                trail_softness: 0.05,
                dark_on_light: false,
            }),
            SceneId::PspNebula => Some(PspPersistenceProfile {
                attack_tau: 0.015,
                release_tau: 0.105,
                trail_softness: 0.14,
                dark_on_light: false,
            }),
            SceneId::PspOscilloscope => Some(PspPersistenceProfile {
                // PSP 6.61 Mode 4 firmware accumulates ~18-22 crisp historical waveform echoes (`m4_osc_strip.png`).
                attack_tau: 0.003,
                release_tau: 0.185,
                trail_softness: 0.03,
                dark_on_light: false,
            }),
            SceneId::PspBars => Some(PspPersistenceProfile {
                attack_tau: 0.008,
                release_tau: 0.086,
                trail_softness: 0.04,
                dark_on_light: true,
            }),
            SceneId::PspGreenCurl => Some(PspPersistenceProfile {
                attack_tau: 0.009,
                release_tau: 0.095,
                trail_softness: 0.11,
                dark_on_light: false,
            }),
            SceneId::PspPaperRipple => Some(PspPersistenceProfile {
                // Lingering sepia ink flourishes slowly fading back into terracotta parchment (`m7_paper_strip.png`).
                attack_tau: 0.014,
                release_tau: 0.230,
                trail_softness: 0.06,
                dark_on_light: true,
            }),
        }
    }

    fn shader_body(self) -> &'static str {
        match self {
            SceneId::Ps3XmbWaves => PS3_XMB_WAVES_WGSL,
            SceneId::Ps3Canyon => PS3_CANYON_WGSL,
            SceneId::Ps3Gaia => PS3_GAIA_WGSL,
            SceneId::PspWave => PSP_WAVE_WGSL,
            SceneId::PspDotSpectrum => PSP_DOT_SPECTRUM_WGSL,
            SceneId::PspNebula => PSP_NEBULA_WGSL,
            SceneId::PspOscilloscope => PSP_OSCILLOSCOPE_WGSL,
            SceneId::PspBars => PSP_BARS_WGSL,
            SceneId::PspGreenCurl => PSP_GREEN_CURL_WGSL,
            SceneId::PspPaperRipple => PSP_PAPER_RIPPLE_WGSL,
        }
    }

    fn palette_system(self) -> PaletteSystem {
        match self {
            SceneId::Ps3XmbWaves | SceneId::Ps3Canyon | SceneId::Ps3Gaia => PaletteSystem::Ps3,
            _ => PaletteSystem::Psp,
        }
    }

    fn full_wgsl(self) -> String {
        format!("{COMMON_WGSL}\n{}", self.shader_body())
    }
}

/// Build a scene's GPU resources for a render target of `target_format`.
pub fn create(id: SceneId, device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Box<dyn Scene> {
    match id {
        SceneId::Ps3Gaia => Box::new(GaiaScene::new(device, target_format)),
        SceneId::PspNebula => Box::new(NebulaScene::new(device, target_format)),
        _ => {
            let wgsl = id.full_wgsl();
            Box::new(ShaderScene::new(id.info().id, &wgsl, id.palette_system(), device, target_format))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_wgsl_parses_validates_and_matches_uniform_layout() {
        for id in SceneId::ALL {
            let wgsl = id.full_wgsl();
            shader_scene::assert_wgsl_valid(id.info().id, &wgsl);
        }
    }

    #[test]
    fn scene_cycle_and_lookup_work() {
        let mut s = SceneId::Ps3XmbWaves;
        for _ in 0..SceneId::ALL.len() {
            assert_eq!(SceneId::from_id(s.info().id), Some(s));
            s = s.next();
        }
        assert_eq!(s, SceneId::Ps3XmbWaves);
        assert_eq!(s.prev().next(), SceneId::Ps3XmbWaves);
    }
}
