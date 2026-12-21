//! Persistent Apple TV preferences (`<ApplicationSupport>/psvl_tvos_config.txt`).

use std::path::{Path, PathBuf};

use psvl_core::{FidelityMode, OverlayStyle, SceneSettings, ThemeColor};
use psvl_scenes::SceneId;

use crate::audio_tvos::TvosInputMode;

/// Internal GPU shader render resolution on Apple TV (Now Playing HUD & OSD always render at crisp native 1080p).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TvosRenderScale {
    /// 1280x720 internal shaders (authentic PS3 RSX resolution, 2.25x faster -> locked 60 FPS on A10X/A12/A15).
    #[default]
    Ps3Native720p,
    /// Full 1920x1080 native HD shaders.
    FullHd1080p,
    /// 960x540 ultra-fast shader mode for heavy scenes on older Apple TVs.
    Turbo540p,
}

impl TvosRenderScale {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ps3Native720p => "720p PS3 Native (60 FPS)",
            Self::FullHd1080p => "1080p Full HD",
            Self::Turbo540p => "540p Turbo (Max FPS)",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Ps3Native720p => "720p",
            Self::FullHd1080p => "1080p",
            Self::Turbo540p => "540p",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "720p" => Some(Self::Ps3Native720p),
            "1080p" | "native" => Some(Self::FullHd1080p),
            "540p" | "turbo" => Some(Self::Turbo540p),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Ps3Native720p => Self::FullHd1080p,
            Self::FullHd1080p => Self::Turbo540p,
            Self::Turbo540p => Self::Ps3Native720p,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Ps3Native720p => Self::Turbo540p,
            Self::FullHd1080p => Self::Ps3Native720p,
            Self::Turbo540p => Self::FullHd1080p,
        }
    }

    pub fn scaled_viewport(self, surface_w: u32, surface_h: u32) -> [u32; 2] {
        let target_h = match self {
            Self::Turbo540p => 540,
            Self::Ps3Native720p => 720,
            Self::FullHd1080p => return [surface_w.max(1), surface_h.max(1)],
        };
        if surface_h <= target_h {
            return [surface_w.max(1), surface_h.max(1)];
        }
        let scale = target_h as f32 / surface_h as f32;
        [((surface_w as f32 * scale).round() as u32).max(16), target_h]
    }
}

#[derive(Clone, Debug)]
pub struct TvosSavedConfig {
    pub scene: SceneId,
    pub input_mode: TvosInputMode,
    pub render_scale: TvosRenderScale,
    pub settings: SceneSettings,
    pub plex_token: String,
    pub plex_servers: String,
}

impl Default for TvosSavedConfig {
    fn default() -> Self {
        Self {
            scene: SceneId::Ps3XmbWaves,
            input_mode: TvosInputMode::Auto,
            render_scale: TvosRenderScale::Ps3Native720p,
            settings: SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() },
            plex_token: String::new(),
            plex_servers: String::new(),
        }
    }
}

pub fn config_file_in(dir: &Path) -> PathBuf {
    dir.join("psvl_tvos_config.txt")
}

pub fn load_from(dir: Option<&Path>) -> TvosSavedConfig {
    let mut cfg = TvosSavedConfig::default();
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
                if let Some(m) = TvosInputMode::from_slug(v) {
                    cfg.input_mode = m;
                }
            }
            "render_scale" => {
                if let Some(s) = TvosRenderScale::from_slug(v) {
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
    input_mode: TvosInputMode,
    render_scale: TvosRenderScale,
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
        "scene={}\ninput_mode={}\nrender_scale={}\ntheme={:?}\nmode={}\nreactivity={:.3}\nintensity={:.3}\nretro_pixel_mode={}\npsp_lcd_ghosting={:.3}\ngaia_camera={}\ngaia_high_res={}\noverlay_style={}\noverlay_only_when_playing={}\nplex_token={}\nplex_servers={}\n",
        scene.info().id,
        input_mode.slug(),
        render_scale.slug(),
        settings.theme,
        mode,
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
