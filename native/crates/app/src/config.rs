//! Minimal zero-dependency persistent user preferences for `psvl`.
//! Stored as plain `key=value` lines in `$HOME/.config/psvl/config.txt`
//! (or `%APPDATA%\psvl\config.txt` on Windows).

use std::path::PathBuf;

use psvl_core::{FidelityMode, OverlayStyle, SceneSettings, ThemeColor};
use psvl_scenes::SceneId;

#[derive(Clone, Debug)]
pub struct SavedConfig {
    pub scene: SceneId,
    pub settings: SceneSettings,
    pub lan_broadcast: bool,
}

impl Default for SavedConfig {
    fn default() -> Self {
        Self {
            scene: SceneId::Ps3XmbWaves,
            settings: SceneSettings { fidelity_mode: FidelityMode::Enhanced, ..SceneSettings::default() },
            lan_broadcast: false,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));

    base.map(|dir| dir.join("psvl").join("config.txt"))
}

pub fn load() -> SavedConfig {
    let mut cfg = SavedConfig::default();
    let Some(path) = config_path() else { return cfg };
    let Ok(text) = std::fs::read_to_string(&path) else { return cfg };

    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "scene" => {
                if let Some(id) = SceneId::from_id(v) {
                    cfg.scene = id;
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
                    cfg.settings.sensitivity = val.clamp(0.1, 4.0);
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
            "retro_pixel_mode" => {
                cfg.settings.retro_pixel_mode = v == "true";
            }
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
            "gaia_high_res" => {
                cfg.settings.gaia_high_res = v != "false";
            }
            "overlay_style" => {
                if let Some(style) = OverlayStyle::from_slug(v) {
                    cfg.settings.overlay_style = style;
                }
            }
            "overlay_only_when_playing" => {
                cfg.settings.overlay_only_when_playing = v == "true";
            }
            "lan_broadcast" => {
                cfg.lan_broadcast = v == "true";
            }
            _ => {}
        }
    }
    cfg
}

pub fn save(scene: SceneId, settings: &SceneSettings, lan_broadcast: bool) {
    let Some(path) = config_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mode = match settings.fidelity_mode {
        FidelityMode::Authentic => "authentic",
        FidelityMode::Enhanced => "enhanced",
    };
    let body = format!(
        "scene={}\ntheme={:?}\nmode={}\nsensitivity={:.3}\nreactivity={:.3}\nintensity={:.3}\nretro_pixel_mode={}\npsp_lcd_ghosting={:.3}\ngaia_camera={}\ngaia_high_res={}\noverlay_style={}\noverlay_only_when_playing={}\nlan_broadcast={}\n",
        scene.info().id,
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
        lan_broadcast,
    );
    let _ = std::fs::write(&path, body);
}
