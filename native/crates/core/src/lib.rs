//! Shared data contracts for PlayStation Visual Lab.
//!
//! Nothing in this crate knows about wgpu, winit, egui or an operating-system
//! audio API. ADR-002 requires cross-platform interfaces to stay free of
//! platform-specific types, so everything that crosses a crate boundary
//! (clock, settings, analysed audio) is defined here as plain data.

mod clock;

pub use clock::{AnimationClock, ClockMode, DEFAULT_SEED};

/// Visual profile of a scene (docs/DECISIONS_V0.2.md, "Two profiles").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FidelityMode {
    /// Reproduce only behaviour that has been observed on console output.
    /// Audio does not move the picture unless a capture shows the original
    /// effect doing so. This is the conservative default for reference work.
    #[default]
    Authentic,
    /// Allow optional audio responsiveness and other modern additions.
    Enhanced,
}

/// User-adjustable scene parameters. Defaults match the browser prototype
/// (`web/index.html`: reactivity 40 %, intensity 75 %, hue 0 deg) so native and
/// browser studies can be compared like for like.
///
/// Planned but not yet present (docs/ARCHITECTURE.md): fidelity preset, aspect
/// ratio, internal resolution and an optional colour transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneSettings {
    pub fidelity_mode: FidelityMode,
    /// Strength of audio reactivity, 0..=1. Only honoured in [`FidelityMode::Enhanced`].
    pub reactivity: f32,
    /// Overall effect brightness, 0..=1.
    pub intensity: f32,
    /// Hue rotation in radians.
    pub hue_radians: f32,
}

impl Default for SceneSettings {
    fn default() -> Self {
        Self { fidelity_mode: FidelityMode::default(), reactivity: 0.40, intensity: 0.75, hue_radians: 0.0 }
    }
}

impl SceneSettings {
    /// The reactivity a scene should actually apply. This is where the
    /// Authentic/Enhanced rule lives, so no scene can forget it: in
    /// `Authentic` mode audio never changes the picture.
    pub fn effective_reactivity(&self) -> f32 {
        match self.fidelity_mode {
            FidelityMode::Authentic => 0.0,
            FidelityMode::Enhanced => self.reactivity.clamp(0.0, 1.0),
        }
    }
}

/// RMS below this is reported as silence (about -80 dBFS).
pub const SILENCE_RMS: f32 = 1.0e-4;

/// One analysed slice of audio, produced by `psvl-audio-core` and consumed by
/// scenes. Band values use the same 0..=1 scale and smoothing as the browser
/// prototype's `u_audio` uniform (`web/audio.js`).
///
/// Not yet carried (docs/ARCHITECTURE.md lists them): onset confidence and a
/// tempo/phase estimate. Add them when a scene needs them.
#[derive(Clone, Debug, PartialEq)]
pub struct SpectrumFrame {
    /// Time in seconds on the animation clock this frame describes.
    pub timestamp: f64,
    /// Per-FFT-bin level, 0..=1 (dB-scaled like Web Audio's byte spectrum).
    pub bins: Vec<f32>,
    /// Smoothed bass band, about 30-180 Hz, 0..=1.
    pub bass: f32,
    /// Smoothed mid band, about 180-2200 Hz, 0..=1.
    pub mid: f32,
    /// Smoothed high band, about 2200-12000 Hz, 0..=1.
    pub high: f32,
    /// Root-mean-square of the raw PCM window (linear, 0..=1 full scale).
    pub rms: f32,
    /// True when `rms` is below [`SILENCE_RMS`].
    pub silent: bool,
}

impl SpectrumFrame {
    /// The frame for "no audio": all zero and flagged silent.
    pub fn silent(timestamp: f64) -> Self {
        Self { timestamp, bins: Vec::new(), bass: 0.0, mid: 0.0, high: 0.0, rms: 0.0, silent: true }
    }
}

impl Default for SpectrumFrame {
    fn default() -> Self {
        Self::silent(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentic_mode_never_reacts_to_audio() {
        let settings = SceneSettings { reactivity: 1.0, ..SceneSettings::default() };
        assert_eq!(settings.fidelity_mode, FidelityMode::Authentic);
        assert_eq!(settings.effective_reactivity(), 0.0);
    }

    #[test]
    fn enhanced_mode_applies_clamped_reactivity() {
        let mut settings = SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() };
        assert_eq!(settings.effective_reactivity(), 0.40);
        settings.reactivity = 7.0;
        assert_eq!(settings.effective_reactivity(), 1.0);
        settings.reactivity = -1.0;
        assert_eq!(settings.effective_reactivity(), 0.0);
    }

    #[test]
    fn default_spectrum_frame_is_silent() {
        let frame = SpectrumFrame::default();
        assert!(frame.silent);
        assert_eq!((frame.bass, frame.mid, frame.high, frame.rms), (0.0, 0.0, 0.0, 0.0));
    }
}
