//! Apple TV (tvOS) Siri Remote controller and 10-foot Quick Settings OSD.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Order, Pos2, Rect, Stroke, StrokeKind, Vec2};
use psvl_core::{AnimationClock, FidelityMode, SceneSettings, SpectrumFrame};
use psvl_scenes::{GAIA_CAMERA_NAMES, SceneId};

use crate::audio_tvos::TvosInputMode;
use crate::config_tvos::{self, TvosRenderScale};

const TOAST_DURATION: Duration = Duration::from_millis(2800);
const WELCOME_HINT_DURATION: Duration = Duration::from_secs(5);

/// Siri Remote action codes sent from Swift `PsvlTvOsViewController`.
pub mod actions {
    pub const LEFT: i32 = 1;
    pub const RIGHT: i32 = 2;
    pub const UP: i32 = 3;
    pub const DOWN: i32 = 4;
    pub const SELECT: i32 = 5;
    pub const MENU: i32 = 6;
    pub const PLAY_PAUSE: i32 = 7;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdRow {
    Visualiser,
    AudioSource,
    RenderScale,
    ThemeColor,
    FidelityMode,
    Reactivity,
    OverlayStyle,
    GaiaCamera,
    GaiaStyle,
    PspGhosting,
    PspRetro480p,
    ResetDefaults,
    CloseMenu,
}

impl OsdRow {
    pub const ALL: [Self; 13] = [
        Self::Visualiser,
        Self::AudioSource,
        Self::RenderScale,
        Self::ThemeColor,
        Self::FidelityMode,
        Self::Reactivity,
        Self::OverlayStyle,
        Self::GaiaCamera,
        Self::GaiaStyle,
        Self::PspGhosting,
        Self::PspRetro480p,
        Self::ResetDefaults,
        Self::CloseMenu,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Visualiser => "Visualiser",
            Self::AudioSource => "Audio / Sync Source",
            Self::RenderScale => "Render Resolution",
            Self::ThemeColor => "Theme Colour",
            Self::FidelityMode => "Audio Reactivity",
            Self::Reactivity => "Response Strength",
            Self::OverlayStyle => "Now Playing HUD",
            Self::GaiaCamera => "Gaia Camera",
            Self::GaiaStyle => "Gaia Grading",
            Self::PspGhosting => "PSP LCD Ghosting",
            Self::PspRetro480p => "PSP 480x272 Pixel",
            Self::ResetDefaults => "Reset Defaults",
            Self::CloseMenu => "Close Menu",
        }
    }
}

pub struct TvosController {
    pub scene: SceneId,
    pub input_mode: TvosInputMode,
    pub render_scale: TvosRenderScale,
    pub settings: SceneSettings,
    pub plex_token: String,
    pub plex_servers: String,
    pub clock: AnimationClock,
    pub osd_open: bool,
    pub osd_cursor: usize,
    pub started_at: Instant,
    pub scene_changed: bool,
    pub restart_requested: bool,
    config_dir: Option<PathBuf>,
    toast: Option<(String, Instant)>,
}

impl TvosController {
    pub fn new(config_dir: Option<PathBuf>, initial_plex_token: &str, initial_plex_servers: &str) -> Self {
        let mut saved = config_tvos::load_from(config_dir.as_deref());
        if saved.plex_token.is_empty() && !initial_plex_token.trim().is_empty() {
            saved.plex_token = initial_plex_token.trim().to_owned();
        }
        if saved.plex_servers.is_empty() && !initial_plex_servers.trim().is_empty() {
            saved.plex_servers = initial_plex_servers.trim().to_owned();
        }
        let now = Instant::now();
        Self {
            scene: saved.scene,
            input_mode: saved.input_mode,
            render_scale: saved.render_scale,
            settings: saved.settings,
            plex_token: saved.plex_token,
            plex_servers: saved.plex_servers,
            clock: AnimationClock::real_time(fresh_seed()),
            osd_open: false,
            osd_cursor: 0,
            started_at: now,
            scene_changed: false,
            restart_requested: false,
            config_dir,
            toast: None,
        }
    }

    pub fn tick_timers(&mut self, now: Instant) {
        if self.toast.as_ref().is_some_and(|(_, t)| now.saturating_duration_since(*t) >= TOAST_DURATION) {
            self.toast = None;
        }
    }

    /// Handle a Siri Remote input action. Returns `true` if handled, `false` to pass Menu back to tvOS Home.
    pub fn on_action(&mut self, action: i32) -> bool {
        use actions::*;
        let now = Instant::now();

        if action == PLAY_PAUSE {
            let next_paused = !self.clock.is_paused();
            self.clock.set_paused(next_paused);
            self.show_toast(if next_paused { "Paused" } else { "Playing" }, now);
            return true;
        }

        if self.osd_open {
            match action {
                MENU => {
                    self.osd_open = false;
                    true
                }
                UP => {
                    let len = OsdRow::ALL.len();
                    self.osd_cursor = (self.osd_cursor + len - 1) % len;
                    true
                }
                DOWN => {
                    self.osd_cursor = (self.osd_cursor + 1) % OsdRow::ALL.len();
                    true
                }
                LEFT => {
                    self.adjust_selected_row(-1, now);
                    true
                }
                RIGHT => {
                    self.adjust_selected_row(1, now);
                    true
                }
                SELECT => {
                    if OsdRow::ALL[self.osd_cursor] == OsdRow::CloseMenu {
                        self.osd_open = false;
                    } else {
                        self.adjust_selected_row(1, now);
                    }
                    true
                }
                _ => false,
            }
        } else {
            match action {
                MENU => false,
                LEFT => {
                    self.set_scene(self.scene.prev(), now);
                    true
                }
                RIGHT => {
                    self.set_scene(self.scene.next(), now);
                    true
                }
                UP => {
                    self.settings.theme = self.settings.theme.next();
                    self.settings.hue_radians = 0.0;
                    self.persist();
                    self.show_toast(format!("Theme: {}", self.settings.theme.label()), now);
                    true
                }
                DOWN => {
                    self.settings.theme = self.settings.theme.prev();
                    self.settings.hue_radians = 0.0;
                    self.persist();
                    self.show_toast(format!("Theme: {}", self.settings.theme.label()), now);
                    true
                }
                SELECT => {
                    self.osd_open = true;
                    self.toast = None;
                    true
                }
                _ => false,
            }
        }
    }

    fn set_scene(&mut self, next: SceneId, now: Instant) {
        if self.scene != next {
            self.scene = next;
            self.clock = AnimationClock::real_time(fresh_seed());
            self.scene_changed = true;
            self.persist();
        }
        let info = self.scene.info();
        self.show_toast(format!("{} · {}", info.system, info.title), now);
    }

    fn adjust_selected_row(&mut self, dir: i32, now: Instant) {
        match OsdRow::ALL[self.osd_cursor] {
            OsdRow::Visualiser => {
                let next = if dir >= 0 { self.scene.next() } else { self.scene.prev() };
                if self.scene != next {
                    self.scene = next;
                    self.clock = AnimationClock::real_time(fresh_seed());
                    self.scene_changed = true;
                }
            }
            OsdRow::AudioSource => {
                self.input_mode = if dir >= 0 { self.input_mode.next() } else { self.input_mode.prev() };
            }
            OsdRow::RenderScale => {
                self.render_scale = if dir >= 0 { self.render_scale.next() } else { self.render_scale.prev() };
            }
            OsdRow::ThemeColor => {
                self.settings.theme = if dir >= 0 { self.settings.theme.next() } else { self.settings.theme.prev() };
                self.settings.hue_radians = 0.0;
            }
            OsdRow::FidelityMode => {
                self.settings.fidelity_mode = match self.settings.fidelity_mode {
                    FidelityMode::Enhanced => FidelityMode::Authentic,
                    FidelityMode::Authentic => FidelityMode::Enhanced,
                };
            }
            OsdRow::Reactivity => {
                self.settings.reactivity = (self.settings.reactivity + dir as f32 * 0.10).clamp(0.0, 1.0);
            }
            OsdRow::OverlayStyle => {
                if dir >= 0 {
                    self.settings.overlay_style = self.settings.overlay_style.next();
                } else {
                    for _ in 0..3 {
                        self.settings.overlay_style = self.settings.overlay_style.next();
                    }
                }
            }
            OsdRow::GaiaCamera => {
                let count = GAIA_CAMERA_NAMES.len() as u8;
                self.settings.gaia_camera = if dir >= 0 {
                    (self.settings.gaia_camera + 1) % count
                } else {
                    (self.settings.gaia_camera + count - 1) % count
                };
            }
            OsdRow::GaiaStyle => self.settings.gaia_high_res = !self.settings.gaia_high_res,
            OsdRow::PspGhosting => {
                self.settings.psp_lcd_ghosting = (self.settings.psp_lcd_ghosting + dir as f32 * 0.10).clamp(0.0, 1.0);
            }
            OsdRow::PspRetro480p => self.settings.retro_pixel_mode = !self.settings.retro_pixel_mode,
            OsdRow::ResetDefaults => {
                self.settings.reset_visual_defaults();
                self.restart_requested = true;
                self.show_toast("Visual settings reset to defaults", now);
            }
            OsdRow::CloseMenu => self.osd_open = false,
        }
        self.persist();
    }

    fn row_value(&self, row: OsdRow) -> String {
        match row {
            OsdRow::Visualiser => format!("{} · {}", self.scene.info().system, self.scene.info().title),
            OsdRow::AudioSource => self.input_mode.label().to_owned(),
            OsdRow::RenderScale => self.render_scale.label().to_owned(),
            OsdRow::ThemeColor => self.settings.theme.label().to_owned(),
            OsdRow::FidelityMode => match self.settings.fidelity_mode {
                FidelityMode::Enhanced => "Enhanced (Audio-Reactive)".into(),
                FidelityMode::Authentic => "Authentic (Console Reference)".into(),
            },
            OsdRow::Reactivity => format!("{:.0}%", self.settings.reactivity * 100.0),
            OsdRow::OverlayStyle => self.settings.overlay_style.label().to_owned(),
            OsdRow::GaiaCamera => GAIA_CAMERA_NAMES[self.settings.gaia_camera as usize].to_owned(),
            OsdRow::GaiaStyle => {
                if self.settings.gaia_high_res {
                    "Modern 4K Blue Marble".into()
                } else {
                    "PS3 Classic RSX".into()
                }
            }
            OsdRow::PspGhosting => {
                if self.settings.psp_lcd_ghosting < 0.01 {
                    "Off".into()
                } else {
                    format!("{:.0}%", self.settings.psp_lcd_ghosting * 100.0)
                }
            }
            OsdRow::PspRetro480p => {
                if self.settings.retro_pixel_mode {
                    "On (480x272)".into()
                } else {
                    "Off (Native 4K)".into()
                }
            }
            OsdRow::ResetDefaults => "Click Select".into(),
            OsdRow::CloseMenu => "Click Select / Menu".into(),
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>, now: Instant) {
        self.toast = Some((msg.into(), now));
    }

    fn persist(&self) {
        config_tvos::save_to(
            self.config_dir.as_deref(),
            self.scene,
            self.input_mode,
            self.render_scale,
            &self.settings,
            &self.plex_token,
            &self.plex_servers,
        );
    }

    pub fn draw_osd(&self, ctx: &egui::Context, canvas: Rect, status_line: &str, fps: f64, spectrum: &SpectrumFrame) {
        let now = Instant::now();
        let scale = (canvas.height() / 720.0).clamp(0.75, 2.5);
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("psvl_tvos_osd")));

        if self.osd_open {
            let panel_w = (470.0 * scale).min(canvas.width() - 48.0 * scale);
            let panel_h = (575.0 * scale).min(canvas.height() - 40.0 * scale);
            let panel_rect = Rect::from_min_size(
                Pos2::new(canvas.right() - panel_w - 36.0 * scale, (canvas.height() - panel_h) * 0.5),
                Vec2::new(panel_w, panel_h),
            );
            let radius = CornerRadius::same((14.0 * scale).round() as u8);
            painter.rect_filled(panel_rect, radius, Color32::from_rgba_unmultiplied(14, 18, 28, 234));
            painter.rect_stroke(
                panel_rect,
                radius,
                Stroke::new(1.2 * scale, Color32::from_rgba_unmultiplied(110, 155, 245, 95)),
                StrokeKind::Inside,
            );

            let pad = 20.0 * scale;
            let mut y = panel_rect.top() + pad;
            painter.text(
                Pos2::new(panel_rect.left() + pad, y),
                Align2::LEFT_TOP,
                "PlayStation Visual Lab · Apple TV",
                FontId::new(19.0 * scale, FontFamily::Proportional),
                Color32::from_rgb(244, 247, 255),
            );
            painter.text(
                Pos2::new(panel_rect.right() - pad, y + 3.0 * scale),
                Align2::RIGHT_TOP,
                format!("{fps:.0} FPS · Metal"),
                FontId::new(11.5 * scale, FontFamily::Proportional),
                Color32::from_rgb(152, 172, 206),
            );
            y += 26.0 * scale;

            painter.text(
                Pos2::new(panel_rect.left() + pad, y),
                Align2::LEFT_TOP,
                status_line,
                FontId::new(12.5 * scale, FontFamily::Proportional),
                Color32::from_rgb(122, 198, 255),
            );
            let meter_w = 88.0 * scale;
            let meter_h = 6.0 * scale;
            let meter_rect = Rect::from_min_size(
                Pos2::new(panel_rect.right() - pad - meter_w, y + 5.0 * scale),
                Vec2::new(meter_w, meter_h),
            );
            let meter_r = CornerRadius::same((3.0 * scale).round() as u8);
            painter.rect_filled(meter_rect, meter_r, Color32::from_white_alpha(28));
            let level = (spectrum.bass * 0.55 + spectrum.mid * 0.35 + spectrum.rms * 0.8).clamp(0.0, 1.0);
            if level > 0.01 {
                let fill = Rect::from_min_size(meter_rect.min, Vec2::new(meter_w * level, meter_h));
                painter.rect_filled(fill, meter_r, Color32::from_rgb(66, 178, 255));
            }
            y += 22.0 * scale;

            painter.line_segment(
                [Pos2::new(panel_rect.left() + pad, y), Pos2::new(panel_rect.right() - pad, y)],
                Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
            );
            y += 10.0 * scale;

            let row_h = 32.5 * scale;
            let row_radius = CornerRadius::same((7.0 * scale).round() as u8);
            for (idx, &row) in OsdRow::ALL.iter().enumerate() {
                let selected = idx == self.osd_cursor;
                let r = Rect::from_min_size(
                    Pos2::new(panel_rect.left() + 12.0 * scale, y),
                    Vec2::new(panel_w - 24.0 * scale, row_h - 3.0 * scale),
                );
                if selected {
                    painter.rect_filled(r, row_radius, Color32::from_rgba_unmultiplied(44, 98, 216, 190));
                    painter.rect_stroke(
                        r,
                        row_radius,
                        Stroke::new(1.2 * scale, Color32::from_rgb(150, 205, 255)),
                        StrokeKind::Inside,
                    );
                }
                let label_col = if selected { Color32::WHITE } else { Color32::from_rgb(206, 214, 228) };
                let val_col = if selected { Color32::WHITE } else { Color32::from_rgb(156, 182, 224) };
                painter.text(
                    Pos2::new(r.left() + 12.0 * scale, r.center().y),
                    Align2::LEFT_CENTER,
                    row.label(),
                    FontId::new(13.8 * scale, FontFamily::Proportional),
                    label_col,
                );
                let val = self.row_value(row);
                let display_val = if selected && !matches!(row, OsdRow::ResetDefaults | OsdRow::CloseMenu) {
                    format!("\u{25C0}  {val}  \u{25B6}")
                } else {
                    val
                };
                painter.text(
                    Pos2::new(r.right() - 12.0 * scale, r.center().y),
                    Align2::RIGHT_CENTER,
                    display_val,
                    FontId::new(13.4 * scale, FontFamily::Proportional),
                    val_col,
                );
                y += row_h;
            }

            painter.text(
                Pos2::new(panel_rect.center().x, panel_rect.bottom() - 13.0 * scale),
                Align2::CENTER_BOTTOM,
                "Siri Remote: Swipe/Click to Adjust  \u{00B7}  Menu/Back to Close",
                FontId::new(10.8 * scale, FontFamily::Proportional),
                Color32::from_rgb(158, 170, 194),
            );
            return;
        }

        if let Some((ref text, shown_at)) = self.toast {
            let age = now.saturating_duration_since(shown_at).as_secs_f32();
            let fade = ((TOAST_DURATION.as_secs_f32() - age) / 0.45).clamp(0.0, 1.0);
            let alpha = (fade * 220.0).round() as u8;
            if alpha > 4 {
                let font = FontId::new(15.5 * scale, FontFamily::Proportional);
                let galley = painter.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
                let pill_size = galley.size() + Vec2::new(28.0 * scale, 16.0 * scale);
                let pill_rect = Rect::from_min_size(
                    Pos2::new(canvas.right() - pill_size.x - 36.0 * scale, canvas.top() + 34.0 * scale),
                    pill_size,
                );
                painter.rect_filled(
                    pill_rect,
                    CornerRadius::same((10.0 * scale).round() as u8),
                    Color32::from_rgba_unmultiplied(14, 18, 28, alpha),
                );
                painter.text(
                    pill_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    Color32::from_rgba_unmultiplied(246, 249, 255, alpha.saturating_add(25)),
                );
            }
            return;
        }

        let since_start = now.saturating_duration_since(self.started_at);
        if since_start < WELCOME_HINT_DURATION {
            let rem = (WELCOME_HINT_DURATION - since_start).as_secs_f32();
            let alpha = ((rem / 0.8).clamp(0.0, 1.0) * 195.0).round() as u8;
            let hint = "Click Select for TV Settings  \u{00B7}  Swipe \u{25C0}\u{25B6} Visualiser  \u{00B7}  \u{25B2}\u{25BC} Colour";
            let font = FontId::new(13.5 * scale, FontFamily::Proportional);
            let galley = painter.layout_no_wrap(hint.to_owned(), font.clone(), Color32::WHITE);
            let pill_size = galley.size() + Vec2::new(26.0 * scale, 14.0 * scale);
            let pill_rect = Rect::from_min_size(
                Pos2::new(canvas.right() - pill_size.x - 36.0 * scale, canvas.bottom() - pill_size.y - 34.0 * scale),
                pill_size,
            );
            painter.rect_filled(
                pill_rect,
                CornerRadius::same((9.0 * scale).round() as u8),
                Color32::from_rgba_unmultiplied(14, 18, 28, alpha),
            );
            painter.text(
                pill_rect.center(),
                Align2::CENTER_CENTER,
                hint,
                font,
                Color32::from_rgba_unmultiplied(232, 238, 250, alpha),
            );
        }
    }
}

fn fresh_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x5053_564C_u64, |d| d.as_nanos() as u64);
    nanos ^ (nanos >> 29).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

#[cfg(test)]
mod tests {
    use super::actions::*;
    use super::*;

    #[test]
    fn siri_remote_flips_scenes_and_menu_closes_osd() {
        let mut ctrl = TvosController::new(None, "", "");
        let first = ctrl.scene;
        assert!(ctrl.on_action(RIGHT));
        assert_ne!(ctrl.scene, first);
        assert!(!ctrl.on_action(MENU)); // exits to tvOS Home when OSD closed
        assert!(ctrl.on_action(SELECT)); // opens OSD
        assert!(ctrl.osd_open);
        assert!(ctrl.on_action(MENU)); // closes OSD without exiting
        assert!(!ctrl.osd_open);
    }
}
