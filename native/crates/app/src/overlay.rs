//! Authentic PS3 XMB and PSP 6.61 Visual Player "Now Playing" HUD overlays.
//!
//! Layout, typography, colours, and iconography are measured directly from:
//! - PS3 XMB Music Player: `20261112_rpcs3-0.0.43-20574_ps3-vis-gaia_music-underworld-dark-and-long_acc1_still05.png`
//! - PSP 6.61 Visual Player: `psp_mode7_avi_sheet.png` (official PSP 6.61 firmware on PPSSPP)

use std::time::Instant;

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Order, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};
use psvl_core::OverlayStyle;
use psvl_scenes::SceneId;

use crate::now_playing::NowPlayingTrack;

/// Inputs for drawing one frame of the console Now Playing overlay.
pub struct OverlayParams<'a> {
    pub canvas: Rect,
    pub style: OverlayStyle,
    pub scene: SceneId,
    pub live_track: Option<&'a NowPlayingTrack>,
    pub only_when_playing: bool,
    pub fallback_source_label: &'a str,
    pub clock_time_secs: f64,
    pub clock_paused: bool,
}
/// Resolved display fields drawn by either console overlay.
pub struct ResolvedOverlayInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub track_count: Option<u32>,
    pub codec: String,
    pub elapsed_secs: Option<f64>,
    pub duration_secs: Option<f64>,
    pub is_playing: bool,
}

/// Persistent GPU texture cache for the PS3 satin-silver music icon and live album covers.
#[derive(Default)]
pub struct OverlayRenderer {
    ps3_default_icon: Option<TextureHandle>,
    cached_artwork: Option<(String, TextureHandle)>,
}

impl OverlayRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear GPU-backed textures when wgpu recreates the device after a simulated/real device loss.
    pub fn reset_textures(&mut self) {
        self.ps3_default_icon = None;
        self.cached_artwork = None;
    }

    pub fn draw(&mut self, ctx: &egui::Context, params: &OverlayParams<'_>) {
        let resolved_style = match params.style {
            OverlayStyle::Off => return,
            OverlayStyle::Ps3 => OverlayStyle::Ps3,
            OverlayStyle::Psp => OverlayStyle::Psp,
            OverlayStyle::Auto => {
                if params.scene.info().system == "PSP" {
                    OverlayStyle::Psp
                } else {
                    OverlayStyle::Ps3
                }
            }
        };

        if params.live_track.is_none() && params.only_when_playing {
            return;
        }

        let now = Instant::now();
        let info = match params.live_track {
            Some(t) => ResolvedOverlayInfo {
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                track_number: t.track_number,
                track_count: t.track_count,
                codec: t.codec.clone().unwrap_or_else(|| "AAC".to_owned()),
                elapsed_secs: t.live_position_secs(now),
                duration_secs: t.duration_secs,
                is_playing: t.is_playing,
            },
            None => ResolvedOverlayInfo {
                title: params.fallback_source_label.to_owned(),
                artist: "Play in Spotify, Apple Music, WMP, or VLC".to_owned(),
                album: "PlayStation Visual Lab".to_owned(),
                track_number: Some(1),
                track_count: Some(1),
                codec: "PCM".to_owned(),
                elapsed_secs: Some(params.clock_time_secs.max(0.0)),
                duration_secs: None,
                is_playing: !params.clock_paused,
            },
        };

        let art_tex = self.resolve_artwork_texture(ctx, params.live_track);
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("psvl_music_overlay")));

        match resolved_style {
            OverlayStyle::Ps3 => {
                let fallback_tex = self.ps3_icon_texture(ctx).clone();
                let icon = art_tex.unwrap_or(fallback_tex);
                draw_ps3_xmb(&painter, params.canvas, &info, &icon);
            }
            OverlayStyle::Psp => {
                draw_psp_661(&painter, params.canvas, &info, art_tex.as_ref());
            }
            OverlayStyle::Auto | OverlayStyle::Off => {}
        }
    }

    fn ps3_icon_texture(&mut self, ctx: &egui::Context) -> &TextureHandle {
        self.ps3_default_icon.get_or_insert_with(|| {
            let img = generate_ps3_music_tile(128);
            ctx.load_texture("ps3_xmb_music_tile", img, TextureOptions::LINEAR)
        })
    }

    fn resolve_artwork_texture(
        &mut self,
        ctx: &egui::Context,
        live_track: Option<&NowPlayingTrack>,
    ) -> Option<TextureHandle> {
        let track = live_track?;
        let art = track.artwork.as_ref()?;
        if let Some((ref key, ref handle)) = self.cached_artwork
            && key == &track.track_key
        {
            return Some(handle.clone());
        }
        let image = ColorImage::from_rgba_unmultiplied([art.width as usize, art.height as usize], &art.rgba);
        let handle = ctx.load_texture("psvl_live_album_art", image, TextureOptions::LINEAR);
        self.cached_artwork = Some((track.track_key.clone(), handle.clone()));
        Some(handle)
    }
}

// ============================================================================
// PS3 XMB Music Overlay (`dark-and-long_acc1_still05.png`)
// ============================================================================

fn draw_ps3_xmb(painter: &egui::Painter, canvas: Rect, info: &ResolvedOverlayInfo, icon: &TextureHandle) {
    let scale = (canvas.height() / 720.0).clamp(0.65, 2.6);

    let margin_x = (canvas.width() * 0.060).max(28.0 * scale);
    let margin_bottom = (canvas.height() * 0.083).max(28.0 * scale);
    let tile_size = 68.0 * scale;

    let tile_min = Pos2::new(canvas.left() + margin_x, canvas.bottom() - margin_bottom - tile_size);
    let tile_rect = Rect::from_min_size(tile_min, Vec2::splat(tile_size));

    // Soft ambient shadow under the square XMB album/icon tile.
    let shadow_rect = tile_rect.translate(Vec2::new(2.0 * scale, 2.5 * scale)).expand(1.0 * scale);
    painter.rect_filled(shadow_rect, CornerRadius::ZERO, Color32::from_black_alpha(135));

    // Crisp square tile (album art when available, or Sony's satin-silver PS3 music-note tile).
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(icon.id(), tile_rect, uv, Color32::WHITE);
    painter.rect_stroke(
        tile_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_white_alpha(36)),
        StrokeKind::Inside,
    );

    // PS3 XMB typography: Track Title on line 1, `Artist / Album` on line 2.
    let text_x = tile_rect.right() + 16.0 * scale;
    let max_text_w = (canvas.right() - text_x - 24.0 * scale).max(80.0);
    let title_font = FontId::new(21.5 * scale, FontFamily::Proportional);
    let sub_font = FontId::new(14.2 * scale, FontFamily::Proportional);

    let title_str = truncate_to_fit(painter, &info.title, &title_font, max_text_w);
    let subtitle_raw = match (info.artist.trim().is_empty(), info.album.trim().is_empty()) {
        (false, false) => format!("{} / {}", info.artist.trim(), info.album.trim()),
        (false, true) => info.artist.trim().to_owned(),
        (true, false) => info.album.trim().to_owned(),
        (true, true) => String::new(),
    };
    let sub_str = truncate_to_fit(painter, &subtitle_raw, &sub_font, max_text_w);

    let title_pos = Pos2::new(text_x, tile_rect.top() + tile_size * 0.20);
    let sub_pos = Pos2::new(text_x, tile_rect.top() + tile_size * 0.62);

    draw_shadowed_text(
        painter,
        title_pos,
        Align2::LEFT_TOP,
        &title_str,
        title_font,
        Color32::from_rgb(246, 248, 252),
        scale,
    );
    if !sub_str.is_empty() {
        draw_shadowed_text(
            painter,
            sub_pos,
            Align2::LEFT_TOP,
            &sub_str,
            sub_font,
            Color32::from_rgb(224, 229, 236),
            scale,
        );
    }
}

/// Procedurally renders the satin-silver 3D music-note square tile from PS3 VSH (`still05.png`).
fn generate_ps3_music_tile(size: usize) -> ColorImage {
    let mut rgba = vec![0u8; size * size * 4];
    let inv = 1.0 / (size as f32);

    // Note-head oval tilts up-right (-33 deg in top-down Y coords: lower-left -> upper-right) + wide right stem!
    let angle = -0.58_f32;
    let (ca, sa) = (angle.cos(), angle.sin());

    for y in 0..size {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;

            // Subtle dark graphite-charcoal tile background gradient (`#2F3236` -> `#141618`).
            let bg_t = (u * 0.35 + v * 0.65).clamp(0.0, 1.0);
            let mut r = lerp(47.0, 21.0, bg_t);
            let mut g = lerp(50.0, 23.0, bg_t);
            let mut b = lerp(54.0, 26.0, bg_t);

            // Evaluate signed distance to note-head ellipse + vertical right stem (`still05.png`).
            let dx = u - 0.48;
            let dy = v - 0.58;
            let rx = (dx * ca + dy * sa) / 0.37;
            let ry = (-dx * sa + dy * ca) / 0.25;
            let d_oval = (rx * rx + ry * ry).sqrt() - 1.0;

            // Wide vertical stem rising smoothly from the upper-right of the oval (`u` in `0.68..0.88`, `v` in `0.0..0.46`).
            let stem_dx = ((u - 0.78).abs() - 0.10).max(0.0);
            let stem_dy = (v - 0.46).max(0.0);
            let d_stem = (stem_dx * stem_dx + stem_dy * stem_dy).sqrt()
                - if (0.68..=0.88).contains(&u) && v <= 0.46 { 0.02 } else { 0.0 };

            // Smooth min union between note-head and stem.
            let k = 0.09_f32;
            let h = (0.5 + 0.5 * (d_stem - d_oval) / k).clamp(0.0, 1.0);
            let sdf = lerp(d_stem, d_oval, h) - k * h * (1.0 - h);

            // Soft drop shadow cast down-right onto charcoal background.
            let s_dx = (u - 0.035) - 0.48;
            let s_dy = (v - 0.045) - 0.58;
            let s_rx = (s_dx * ca + s_dy * sa) / 0.37;
            let s_ry = (-s_dx * sa + s_dy * ca) / 0.25;
            let shadow_oval = (s_rx * s_rx + s_ry * s_ry).sqrt() - 1.0;
            let shadow_alpha = smoothstep(0.14, -0.06, shadow_oval) * 0.45;
            r *= 1.0 - shadow_alpha;
            g *= 1.0 - shadow_alpha;
            b *= 1.0 - shadow_alpha;

            // Anti-aliased satin-silver 3D note shading (pearlescent white-silver top-left -> cool pewter bottom-right).
            let cov = smoothstep(0.018, -0.018, sdf);
            if cov > 0.0 {
                let dome = ((1.0 - (rx * rx + ry * ry) * 0.55).max(0.0)).sqrt();
                let light = ((0.64 - (u - 0.32) * 0.85 - (v - 0.28) * 0.75) + dome * 0.30).clamp(0.0, 1.0);
                let nr = lerp(108.0, 242.0, light);
                let ng = lerp(112.0, 245.0, light);
                let nb = lerp(118.0, 248.0, light);
                r = lerp(r, nr, cov);
                g = lerp(g, ng, cov);
                b = lerp(b, nb, cov);
            }

            let idx = (y * size + x) * 4;
            rgba[idx] = r.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    ColorImage::from_rgba_unmultiplied([size, size], &rgba)
}

// ============================================================================
// PSP 6.61 Visual Player Overlay (`psp_mode7_avi_sheet.png`)
// ============================================================================

fn draw_psp_661(painter: &egui::Painter, canvas: Rect, info: &ResolvedOverlayInfo, artwork: Option<&TextureHandle>) {
    let scale = (canvas.height() / 720.0).clamp(0.65, 2.6);

    // 1. Full-width translucent top header strip (`♫ Album Title` ... `(3/7)`).
    let top_h = 34.0 * scale;
    let top_rect = Rect::from_min_max(canvas.min, Pos2::new(canvas.right(), canvas.top() + top_h));
    painter.rect_filled(top_rect, CornerRadius::ZERO, Color32::from_black_alpha(78));
    painter.line_segment(
        [Pos2::new(top_rect.left(), top_rect.bottom()), Pos2::new(top_rect.right(), top_rect.bottom())],
        Stroke::new(1.0, Color32::from_white_alpha(28)),
    );

    let header_font = FontId::new(16.0 * scale, FontFamily::Proportional);
    let album_title = if info.album.trim().is_empty() { "Music" } else { info.album.trim() };
    let right_count = match (info.track_number, info.track_count) {
        (Some(n), Some(total)) => format!("({n}/{total})"),
        (Some(n), None) => format!("({n})"),
        _ => String::new(),
    };

    // Crisp vector-drawn PSP beamed eighth-note icon (`♫`) so no platform font ever renders a tofu box.
    draw_beamed_note_icon(painter, Pos2::new(canvas.left() + 19.0 * scale, top_rect.center().y), scale);

    let header_max_w = (canvas.width() - 135.0 * scale).max(80.0);
    let left_header_fit = truncate_to_fit(painter, album_title, &header_font, header_max_w);
    draw_shadowed_text(
        painter,
        Pos2::new(canvas.left() + 33.0 * scale, top_rect.center().y),
        Align2::LEFT_CENTER,
        &left_header_fit,
        header_font.clone(),
        Color32::from_rgb(245, 246, 250),
        scale,
    );
    if !right_count.is_empty() {
        draw_shadowed_text(
            painter,
            Pos2::new(canvas.right() - 14.0 * scale, top_rect.center().y),
            Align2::RIGHT_CENTER,
            &right_count,
            header_font,
            Color32::from_rgb(245, 246, 250),
            scale,
        );
    }

    // 2. Left square thumbnail (live Album Cover when present on track, or PSP `[Track #]` badge when absent)
    //    + Track Title + full-width rule + Artist + Codec pill.
    let badge_size = if artwork.is_some() { 50.0 * scale } else { 44.0 * scale };
    let badge_rect = Rect::from_min_size(
        Pos2::new(canvas.left() + 20.0 * scale, top_rect.bottom() + 14.0 * scale),
        Vec2::splat(badge_size),
    );

    if let Some(art_tex) = artwork {
        // Real PSP 6.61 replaces the `[Track #]` placeholder box with the square embedded album cover!
        painter.rect_filled(
            badge_rect.translate(Vec2::new(1.6 * scale, 2.0 * scale)).expand(0.6 * scale),
            CornerRadius::ZERO,
            Color32::from_black_alpha(135),
        );
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(art_tex.id(), badge_rect, uv, Color32::WHITE);
        painter.rect_stroke(
            badge_rect,
            CornerRadius::ZERO,
            Stroke::new(1.1 * scale, Color32::from_white_alpha(95)),
            StrokeKind::Inside,
        );
    } else {
        let badge_radius = CornerRadius::same((6.0 * scale).round() as u8);
        painter.rect_filled(
            badge_rect.translate(Vec2::splat(1.4 * scale)),
            badge_radius,
            Color32::from_black_alpha(95),
        );
        painter.rect_filled(badge_rect, badge_radius, Color32::from_white_alpha(20));
        painter.rect_stroke(
            badge_rect,
            badge_radius,
            Stroke::new(1.6 * scale, Color32::from_rgb(242, 244, 248)),
            StrokeKind::Inside,
        );

        if let Some(n) = info.track_number {
            draw_shadowed_text(
                painter,
                badge_rect.center(),
                Align2::CENTER_CENTER,
                &n.to_string(),
                FontId::new(17.0 * scale, FontFamily::Proportional),
                Color32::WHITE,
                scale,
            );
        } else {
            draw_beamed_note_icon(painter, badge_rect.center(), scale * 1.05);
        }
    }

    let line_x0 = badge_rect.right() + 16.0 * scale;
    let line_x1 = canvas.right() - 22.0 * scale;
    let line_y = badge_rect.center().y + 1.0 * scale;

    if line_x1 > line_x0 + 40.0 {
        painter.line_segment(
            [
                Pos2::new(line_x0 + 1.0 * scale, line_y + 1.2 * scale),
                Pos2::new(line_x1 + 1.0 * scale, line_y + 1.2 * scale),
            ],
            Stroke::new(1.3 * scale, Color32::from_black_alpha(120)),
        );
        painter.line_segment(
            [Pos2::new(line_x0, line_y), Pos2::new(line_x1, line_y)],
            Stroke::new(1.3 * scale, Color32::from_white_alpha(228)),
        );

        let max_line_w = (line_x1 - line_x0 - 80.0 * scale).max(60.0);
        let title_font = FontId::new(18.0 * scale, FontFamily::Proportional);
        let artist_font = FontId::new(14.0 * scale, FontFamily::Proportional);
        let title_fit = truncate_to_fit(painter, &info.title, &title_font, line_x1 - line_x0);
        let artist_fit = truncate_to_fit(painter, &info.artist, &artist_font, max_line_w);

        draw_shadowed_text(
            painter,
            Pos2::new(line_x0, line_y - 4.0 * scale),
            Align2::LEFT_BOTTOM,
            &title_fit,
            title_font,
            Color32::from_rgb(248, 249, 252),
            scale,
        );
        if !artist_fit.is_empty() {
            draw_shadowed_text(
                painter,
                Pos2::new(line_x0, line_y + 4.5 * scale),
                Align2::LEFT_TOP,
                &artist_fit,
                artist_font,
                Color32::from_rgb(235, 238, 244),
                scale,
            );
        }

        // Opaque white PSP codec pill badge (`[ AAC )) ]`) tucked beneath right end of divider rule.
        let pill_w = 56.0 * scale;
        let pill_h = 15.5 * scale;
        let pill_rect =
            Rect::from_min_size(Pos2::new(line_x1 - pill_w, line_y + 5.5 * scale), Vec2::new(pill_w, pill_h));
        let pill_radius = CornerRadius::same((3.0 * scale).round() as u8);
        painter.rect_filled(pill_rect.translate(Vec2::splat(1.2 * scale)), pill_radius, Color32::from_black_alpha(110));
        painter.rect_filled(pill_rect, pill_radius, Color32::from_rgb(245, 245, 247));
        painter.text(
            Pos2::new(pill_rect.center().x - 4.0 * scale, pill_rect.center().y),
            Align2::CENTER_CENTER,
            info.codec.to_ascii_uppercase(),
            FontId::new(10.5 * scale, FontFamily::Proportional),
            Color32::from_rgb(55, 48, 42),
        );
        // Tiny acoustic wave arcs on the right side of the PSP codec badge.
        let wave_c = Pos2::new(pill_rect.right() - 8.5 * scale, pill_rect.center().y);
        for r_mul in [2.6_f32, 4.6_f32] {
            let rr = r_mul * scale;
            painter.line_segment(
                [Pos2::new(wave_c.x + rr * 0.45, wave_c.y - rr * 0.72), Pos2::new(wave_c.x + rr * 0.75, wave_c.y)],
                Stroke::new(1.0 * scale, Color32::from_rgb(90, 82, 74)),
            );
            painter.line_segment(
                [Pos2::new(wave_c.x + rr * 0.75, wave_c.y), Pos2::new(wave_c.x + rr * 0.45, wave_c.y + rr * 0.72)],
                Stroke::new(1.0 * scale, Color32::from_rgb(90, 82, 74)),
            );
        }
    }

    // 3. Bottom Play / Pause glyph (left) + split blue/white time readout + progress bar (right).
    let play_center = Pos2::new(canvas.left() + 24.0 * scale, canvas.bottom() - 18.0 * scale);
    if info.is_playing {
        let h_tri = 9.5 * scale;
        let w_tri = 15.0 * scale;
        let pts_shadow = vec![
            Pos2::new(play_center.x - w_tri * 0.45 + 1.2 * scale, play_center.y - h_tri + 1.4 * scale),
            Pos2::new(play_center.x + w_tri * 0.65 + 1.2 * scale, play_center.y + 1.4 * scale),
            Pos2::new(play_center.x - w_tri * 0.45 + 1.2 * scale, play_center.y + h_tri + 1.4 * scale),
        ];
        let pts = vec![
            Pos2::new(play_center.x - w_tri * 0.45, play_center.y - h_tri),
            Pos2::new(play_center.x + w_tri * 0.65, play_center.y),
            Pos2::new(play_center.x - w_tri * 0.45, play_center.y + h_tri),
        ];
        painter.add(Shape::convex_polygon(pts_shadow, Color32::from_black_alpha(150), Stroke::NONE));
        painter.add(Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE));
    } else {
        let bar_w = 4.2 * scale;
        let bar_h = 16.0 * scale;
        for dx in [-4.5 * scale, 4.5 * scale] {
            let r = Rect::from_center_size(Pos2::new(play_center.x + dx, play_center.y), Vec2::new(bar_w, bar_h));
            painter.rect_filled(
                r.translate(Vec2::splat(1.2 * scale)),
                CornerRadius::ZERO,
                Color32::from_black_alpha(150),
            );
            painter.rect_filled(r, CornerRadius::ZERO, Color32::WHITE);
        }
    }

    let bar_x0 = canvas.center().x + 10.0 * scale;
    let bar_x1 = canvas.right() - 16.0 * scale;
    if bar_x1 > bar_x0 + 50.0 {
        let bar_h = 6.2 * scale;
        let bar_rect = Rect::from_min_max(
            Pos2::new(bar_x0, canvas.bottom() - 11.0 * scale - bar_h),
            Pos2::new(bar_x1, canvas.bottom() - 11.0 * scale),
        );
        let bar_radius = CornerRadius::same((2.5 * scale).round() as u8);
        painter.rect_filled(
            bar_rect.translate(Vec2::new(1.0 * scale, 1.4 * scale)),
            bar_radius,
            Color32::from_black_alpha(160),
        );
        painter.rect_filled(bar_rect, bar_radius, Color32::from_rgb(238, 240, 244));

        let progress = match (info.elapsed_secs, info.duration_secs) {
            (Some(e), Some(d)) if d > 0.5 => (e / d).clamp(0.0, 1.0) as f32,
            (Some(e), None) => ((e % 180.0) / 180.0) as f32,
            _ => 0.0,
        };
        if progress > 0.002 {
            let fill_w = (bar_rect.width() * progress).max(bar_h);
            let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w.min(bar_rect.width()), bar_h));
            painter.rect_filled(fill_rect, bar_radius, Color32::from_rgb(38, 88, 230));
        }

        // Split-colour time counter (`00:45` in PSP cobalt-blue, ` / 04:09` in crisp white).
        let elapsed_str = format_mm_ss(info.elapsed_secs.unwrap_or(0.0));
        let total_part = match info.duration_secs {
            Some(d) if d > 0.5 => format!(" / {}", format_mm_ss(d)),
            _ => " / LIVE".to_owned(),
        };
        let time_font = FontId::new(16.5 * scale, FontFamily::Proportional);
        let time_y = bar_rect.top() - 4.0 * scale;

        let total_galley = painter.layout_no_wrap(total_part.clone(), time_font.clone(), Color32::WHITE);
        let total_w = total_galley.size().x;

        draw_shadowed_text(
            painter,
            Pos2::new(bar_x1, time_y),
            Align2::RIGHT_BOTTOM,
            &total_part,
            time_font.clone(),
            Color32::from_rgb(246, 248, 252),
            scale,
        );
        draw_shadowed_text(
            painter,
            Pos2::new(bar_x1 - total_w, time_y),
            Align2::RIGHT_BOTTOM,
            &elapsed_str,
            time_font,
            Color32::from_rgb(56, 108, 248),
            scale,
        );
    }
}

// ============================================================================
// Helpers
// ============================================================================

/// Vector-painted PSP beamed eighth-note (`♫`) icon with subtle drop shadow.
fn draw_beamed_note_icon(painter: &egui::Painter, center: Pos2, scale: f32) {
    for (offset, col) in [
        (Vec2::new(1.1 * scale, 1.3 * scale), Color32::from_black_alpha(175)),
        (Vec2::ZERO, Color32::from_rgb(246, 248, 252)),
    ] {
        let c = center + offset;
        let head_l = Pos2::new(c.x - 4.0 * scale, c.y + 4.2 * scale);
        let head_r = Pos2::new(c.x + 2.8 * scale, c.y + 3.0 * scale);
        let top_l = Pos2::new(head_l.x + 1.8 * scale, c.y - 5.2 * scale);
        let top_r = Pos2::new(head_r.x + 1.8 * scale, c.y - 6.4 * scale);

        painter.circle_filled(head_l, 2.3 * scale, col);
        painter.circle_filled(head_r, 2.3 * scale, col);
        painter.line_segment([Pos2::new(head_l.x + 1.8 * scale, head_l.y), top_l], Stroke::new(1.5 * scale, col));
        painter.line_segment([Pos2::new(head_r.x + 1.8 * scale, head_r.y), top_r], Stroke::new(1.5 * scale, col));
        painter.line_segment([top_l, top_r], Stroke::new(2.4 * scale, col));
    }
}

fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let mins = total / 60;
    let rem = total % 60;
    if mins >= 100 { format!("{}:{:02}:{:02}", mins / 60, mins % 60, rem) } else { format!("{mins:02}:{rem:02}") }
}

fn truncate_to_fit(painter: &egui::Painter, text: &str, font: &FontId, max_w: f32) -> String {
    if text.is_empty() || max_w <= 20.0 {
        return String::new();
    }
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    if full.size().x <= max_w {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate: String = chars.iter().collect::<String>() + "\u{2026}";
        let g = painter.layout_no_wrap(candidate.clone(), font.clone(), Color32::WHITE);
        if g.size().x <= max_w {
            return candidate;
        }
    }
    String::new()
}

fn draw_shadowed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    scale: f32,
) {
    let shadow_pos = pos + Vec2::new(1.3 * scale, 1.5 * scale);
    painter.text(shadow_pos, align, text, font.clone(), Color32::from_black_alpha(190));
    painter.text(pos, align, text, font, color);
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
