//! Persistent preferences for the Android TV host (`<filesDir>/psvl_tv_config.txt`).

use std::path::{Path, PathBuf};

use psvl_core::{FidelityMode, OverlayStyle, SceneSettings, ThemeColor};
use psvl_scenes::SceneId;

use crate::audio_router::TvInputMode;

#[derive(Clone, Debug)]
pub struct TvSavedConfig {
    pub scene: SceneId,
    pub input_mode: TvInputMode,
    pub settings: SceneSettings,
}

impl Default for TvSavedConfig {
    fn default() -> Self {
        Self {
            scene: SceneId::Ps3XmbWaves,
            input_mode: TvInputMode::Auto,
            settings: SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() },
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
            _ => {}
        }
    }
    cfg
}

pub fn save_to(dir: Option<&Path>, scene: SceneId, input_mode: TvInputMode, settings: &SceneSettings) {
    let Some(dir) = dir else { return };
    let _ = std::fs::create_dir_all(dir);
    let mode = match settings.fidelity_mode {
        FidelityMode::Authentic => "authentic",
        FidelityMode::Enhanced => "enhanced",
    };
    let body = format!(
        "scene={}\ninput_mode={}\ntheme={:?}\nmode={}\nsensitivity={:.3}\nreactivity={:.3}\nintensity={:.3}\nretro_pixel_mode={}\npsp_lcd_ghosting={:.3}\ngaia_camera={}\ngaia_high_res={}\noverlay_style={}\noverlay_only_when_playing={}\n",
        scene.info().id,
        input_mode.slug(),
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
    );
    let _ = std::fs::write(config_file_in(dir), body);
}
