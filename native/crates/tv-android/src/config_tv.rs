//! Persistent preferences for the Android TV host (`<filesDir>/psvl_tv_config.txt`).

use std::path::{Path, PathBuf};

use psvl_core::{FidelityMode, OverlayStyle, SceneSettings, ThemeColor};
use psvl_scenes::SceneId;

use crate::audio_router::TvInputMode;

/// Internal GPU render resolution for procedural shaders (HUD & overlays always render at native 1080p/4K).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TvRenderScale {
    /// 960x540 internal shaders (4x fewer Mali GPU pixels -> smooth 50-60 FPS, 4x less persistence RAM).
    #[default]
    Turbo540p,
    /// 1280x720 internal shaders (authentic PS3 RSX native resolution, 2.25x fewer pixels).
    Balanced720p,
    /// Full native display resolution (1080p/4K).
    NativeFull,
}

impl TvRenderScale {
    pub const ALL: [Self; 3] = [Self::Turbo540p, Self::Balanced720p, Self::NativeFull];

    pub fn label(self) -> &'static str {
        match self {
            Self::Turbo540p => "540p Turbo (60 FPS)",
            Self::Balanced720p => "720p Balanced (PS3)",
            Self::NativeFull => "Native 1080p / 4K",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Turbo540p => "540p",
            Self::Balanced720p => "720p",
            Self::NativeFull => "native",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "540p" | "turbo" => Some(Self::Turbo540p),
            "720p" | "balanced" => Some(Self::Balanced720p),
            "native" | "1080p" | "4k" => Some(Self::NativeFull),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Turbo540p => Self::Balanced720p,
            Self::Balanced720p => Self::NativeFull,
            Self::NativeFull => Self::Turbo540p,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Turbo540p => Self::NativeFull,
            Self::Balanced720p => Self::Turbo540p,
            Self::NativeFull => Self::Balanced720p,
        }
    }

    /// Compute scaled internal shader dimensions preserving aspect ratio.
    pub fn scaled_viewport(self, surface_w: u32, surface_h: u32) -> [u32; 2] {
        let target_h = match self {
            Self::Turbo540p => 540,
            Self::Balanced720p => 720,
            Self::NativeFull => return [surface_w.max(1), surface_h.max(1)],
        };
        if surface_h <= target_h {
            return [surface_w.max(1), surface_h.max(1)];
        }
        let scale = target_h as f32 / surface_h as f32;
        let w = ((surface_w as f32 * scale).round() as u32).max(16);
        [w, target_h]
    }
}

#[derive(Clone, Debug)]
pub struct TvSavedConfig {
    pub scene: SceneId,
    pub input_mode: TvInputMode,
    pub render_scale: TvRenderScale,
    pub settings: SceneSettings,
    pub plex_token: String,
    pub plex_servers: String,
}

impl Default for TvSavedConfig {
    fn default() -> Self {
        Self {
            scene: SceneId::Ps3XmbWaves,
            input_mode: TvInputMode::Auto,
            render_scale: TvRenderScale::Turbo540p,
            settings: SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() },
            plex_token: String::new(),
            plex_servers: String::new(),
        }
    }
}

pub fn config_file_in(dir: &Path) -> PathBuf {
    dir.join("psvl_tv_config.txt")
}

pub fn load_from(dir: Option<&Path>) -> TvSavedConfig {
    let mut cfg = TvSavedConfig::default();
    let Some(dir) = dir else { return cfg };
    let Ok(text) = std::fs::read_to_string(config_file_in(dir)) else { return cfg };

    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "scene" => {
                if let Some(id) = SceneId::from_id(v) {
                    cfg.scene = id;
                }
            }
            "input_mode" => {
                if let Some(m) = TvInputMode::from_slug(v) {
                    cfg.input_mode = m;
                }
            }
            "render_scale" => {
                if let Some(s) = TvRenderScale::from_slug(v) {
                    cfg.render_scale = s;
                }
            }
            "theme" => {
                if let Some(t) = ThemeColor::ALL.into_iter().find(|t| format!("{t:?}").eq_ignore_ascii_case(v)) {
                    cfg.settings.theme = t;
                }
            }
            "mode" => match v {
                "authentic" => cfg.settings.fidelity_mode = FidelityMode::Authentic,
                "enhanced" => cfg.settings.fidelity_mode = FidelityMode::Enhanced,
                _ => {}
            },
            "sensitivity" => {
                if let Ok(val) = v.parse::<f32>() {
                    cfg.settings.sensitivity = val.clamp(0.2, 3.0);
                }
            }
            "reactivity" => {
                if let Ok(val) = v.parse::<f32>() {
                    cfg.settings.reactivity = val.clamp(0.0, 1.0);
                }
            }
            "intensity" => {
                if let Ok(val) = v.parse::<f32>() {
                    cfg.settings.intensity = val.clamp(0.1, 1.0);
                }
            }
            "retro_pixel_mode" => cfg.settings.retro_pixel_mode = v == "true",
            "psp_lcd_ghosting" => {
                if let Ok(val) = v.parse::<f32>() {
                    cfg.settings.psp_lcd_ghosting = val.clamp(0.0, 1.0);
                }
            }
            "gaia_camera" => {
                if let Ok(val) = v.parse::<u8>() {
                    cfg.settings.gaia_camera = val.min(8);
                }
            }
            "gaia_high_res" => cfg.settings.gaia_high_res = v != "false",
            "overlay_style" => {
                if let Some(style) = OverlayStyle::from_slug(v) {
                    cfg.settings.overlay_style = style;
                }
            }
            "overlay_only_when_playing" => cfg.settings.overlay_only_when_playing = v == "true",
            "plex_token" => cfg.plex_token = v.to_owned(),
            "plex_servers" => cfg.plex_servers = v.to_owned(),
            _ => {}
        }
    }
    cfg
}

pub fn save_to(
    dir: Option<&Path>,
    scene: SceneId,
    input_mode: TvInputMode,
    render_scale: TvRenderScale,
    settings: &SceneSettings,
    plex_token: &str,
    plex_servers: &str,
) {
    let Some(dir) = dir else { return };
    let _ = std::fs::create_dir_all(dir);
    let mode = match settings.fidelity_mode {
        FidelityMode::Authentic => "authentic",
        FidelityMode::Enhanced => "enhanced",
    };
    let body = format!(
        "scene={}\ninput_mode={}\nrender_scale={}\ntheme={:?}\nmode={}\nsensitivity={:.3}\nreactivity={:.3}\nintensity={:.3}\nretro_pixel_mode={}\npsp_lcd_ghosting={:.3}\ngaia_camera={}\ngaia_high_res={}\noverlay_style={}\noverlay_only_when_playing={}\nplex_token={}\nplex_servers={}\n",
        scene.info().id,
        input_mode.slug(),
        render_scale.slug(),
        settings.theme,
        mode,
        settings.sensitivity,
        settings.reactivity,
        settings.intensity,
        settings.retro_pixel_mode,
        settings.psp_lcd_ghosting,
        settings.gaia_camera,
        settings.gaia_high_res,
        settings.overlay_style.slug(),
        settings.overlay_only_when_playing,
        plex_token.trim(),
        plex_servers.trim(),
    );
    let _ = std::fs::write(config_file_in(dir), body);
}
