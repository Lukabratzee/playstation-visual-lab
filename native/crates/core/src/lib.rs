//! Shared data contracts for PlayStation Visual Lab.
//!
//! Nothing in this crate knows about wgpu, winit, egui or an operating-system
//! audio API. ADR-002 requires cross-platform interfaces to stay free of
//! platform-specific types, so everything that crosses a crate boundary
//! (clock, settings, analysed audio) is defined here as plain data.

mod clock;
pub mod lan_packet;
pub mod plex;
mod theme;

pub use clock::{AnimationClock, ClockMode, DEFAULT_SEED};
pub use theme::{ResolvedPalette, ThemeColor, current_month_and_hour, resolve_ps3_palette, resolve_psp_palette};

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

/// Console "Now Playing" HUD overlay style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayStyle {
    /// Match the active visualiser's console (PS3 XMB on PS3 scenes, PSP 6.61 on PSP scenes).
    #[default]
    Auto,
    /// PS3 XMB Music Player overlay (bottom-left album/music-note tile + Track & Artist / Album).
    Ps3,
    /// PSP 6.61 Visual Player overlay (top album header, track badge, codec pill, bottom blue progress bar).
    Psp,
    /// Hide the Now Playing overlay completely.
    Off,
}

impl OverlayStyle {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Ps3, Self::Psp, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Match Console)",
            Self::Ps3 => "PS3 XMB Overlay",
            Self::Psp => "PSP 6.61 Overlay",
            Self::Off => "Off",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ps3 => "ps3",
            Self::Psp => "psp",
            Self::Off => "off",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "ps3" | "xmb" => Some(Self::Ps3),
            "psp" | "psp661" => Some(Self::Psp),
            "off" | "none" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Ps3,
            Self::Ps3 => Self::Psp,
            Self::Psp => Self::Off,
            Self::Off => Self::Auto,
        }
    }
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
    /// Audio input sensitivity / gain multiplier, 0.2..=3.0 (default 1.0).
    pub sensitivity: f32,
    /// Overall effect brightness, 0..=1.
    pub intensity: f32,
    /// Hue rotation in radians.
    pub hue_radians: f32,
    /// Console XMB theme colour (Original follows date/time, or one of 12 fixed colours).
    pub theme: ThemeColor,
    /// Optional month override (1..=12) for Original theme; `None` uses the clock.
    pub month_override: Option<u8>,
    /// Optional hour override (0.0..24.0) for PS3 Original theme; `None` uses the clock.
    pub hour_override: Option<f32>,
    /// When true, PSP scenes quantise resolution to 480x272 and 16-bit colour steps.
    pub retro_pixel_mode: bool,
    /// PSP LCD ghosting & framebuffer persistence strength (`0.0` = instant per-frame clear,
    /// `0.65` = authentic PSP-1000/2000 TFT LCD decay & temporal afterimage, `1.0` = heavy trail).
    pub psp_lcd_ghosting: f32,
    /// Gaia camera preset: `0` = Auto-cycle all angles, `1..=8` = lock to specific camera angle.
    pub gaia_camera: u8,
    /// Gaia visual style: `true` = true-colour Modern 4K NASA Blue Marble,
    /// `false` = authentic PS3 Classic RSX shader grading (crisp 4K detail with PS3 warm rose clouds,
    /// petrol-teal oceans, thin icy-cyan/sunset-horn limb, RSX glint bloom, and twilight storm flashes).
    pub gaia_high_res: bool,
    /// Console "Now Playing" music overlay style (`Auto`, `Ps3`, `Psp`, `Off`).
    pub overlay_style: OverlayStyle,
    /// When true, hide the overlay unless an external media player track is actively detected.
    pub overlay_only_when_playing: bool,
}

impl Default for SceneSettings {
    fn default() -> Self {
        Self {
            fidelity_mode: FidelityMode::default(),
            reactivity: 0.40,
            sensitivity: 1.0,
            intensity: 0.75,
            hue_radians: 0.0,
            theme: ThemeColor::Original,
            month_override: None,
            hour_override: None,
            retro_pixel_mode: false,
            psp_lcd_ghosting: 0.65,
            gaia_camera: 0,
            gaia_high_res: true,
            overlay_style: OverlayStyle::Auto,
            overlay_only_when_playing: false,
        }
    }
}

impl SceneSettings {
    /// Reset all visual & colour tweaks (theme, hue shift, gain, reactivity, intensity, retro mode,
    /// time-of-day overrides, and Gaia camera/style) back to out-of-the-box defaults while keeping
    /// the user's preferred Now Playing overlay mode intact.
    pub fn reset_visual_defaults(&mut self) {
        let overlay_style = self.overlay_style;
        let overlay_only_when_playing = self.overlay_only_when_playing;
        *self =
            Self { fidelity_mode: FidelityMode::Enhanced, overlay_style, overlay_only_when_playing, ..Self::default() };
    }

    /// The reactivity a scene should actually apply. This is where the
    /// Authentic/Enhanced rule lives, so no scene can forget it: in
    /// `Authentic` mode audio never changes the picture.
    pub fn effective_reactivity(&self) -> f32 {
        match self.fidelity_mode {
            FidelityMode::Authentic => 0.0,
            FidelityMode::Enhanced => self.reactivity.clamp(0.0, 1.0),
        }
    }

    /// Resolve the active PS3 palette using overrides or the current date/time.
    pub fn ps3_palette(&self) -> ResolvedPalette {
        let (sys_month, sys_hour) = current_month_and_hour();
        let month = self.month_override.unwrap_or(sys_month);
        let hour = self.hour_override.unwrap_or(sys_hour);
        resolve_ps3_palette(self.theme, month, hour)
    }

    /// Resolve the active PSP palette using overrides or the current month.
    pub fn psp_palette(&self) -> ResolvedPalette {
        let (sys_month, _) = current_month_and_hour();
        let month = self.month_override.unwrap_or(sys_month);
        resolve_psp_palette(self.theme, month)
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
    /// 16 perceptually spaced log-frequency spectrum bands (0..=1, smoothed).
    pub bands: [f32; 16],
    /// 64 downsampled mono PCM samples (-1..=1) for oscilloscope-style scenes.
    pub waveform: [f32; 64],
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
        Self {
            timestamp,
            bins: Vec::new(),
            bands: [0.0; 16],
            waveform: [0.0; 64],
            bass: 0.0,
            mid: 0.0,
            high: 0.0,
            rms: 0.0,
            silent: true,
        }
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
