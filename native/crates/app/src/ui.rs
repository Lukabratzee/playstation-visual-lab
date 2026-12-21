//! egui control panel and diagnostics.

use egui::{Color32, Frame, Margin, RichText};
use psvl_audio_core::Signal;
use psvl_core::{AnimationClock, ClockMode, FidelityMode, OverlayStyle, SceneSettings, SpectrumFrame, ThemeColor};
use psvl_scenes::{GAIA_CAMERA_NAMES, SceneId, SceneInfo};

use crate::cli::SourceChoice;
use crate::now_playing::NowPlayingTrack;

/// Everything the user can change, plus one-shot requests the host consumes once per frame.
pub struct Controls {
    pub scene: SceneId,
    pub settings: SceneSettings,
    pub source: SourceChoice,
    pub lan_broadcast: bool,
    pub show_panel: bool,
    pub restart: bool,
    pub toggle_pause: bool,
    pub toggle_fullscreen: bool,
    pub simulate_device_loss: bool,
}

/// Read-only facts for the diagnostics section.
pub struct Diagnostics<'a> {
    pub scene: &'static SceneInfo,
    pub adapter: &'a wgpu::AdapterInfo,
    pub surface_format: wgpu::TextureFormat,
    pub present_mode: wgpu::PresentMode,
    pub size_px: [u32; 2],
    pub fps: f64,
    pub frame_ms: f64,
    pub clock: &'a AnimationClock,
    pub source_name: &'a str,
    pub source_error: Option<&'a str>,
    pub spectrum: &'a SpectrumFrame,
    pub now_playing: Option<&'a NowPlayingTrack>,
    pub device_recoveries: u32,
}

const SOURCES: [SourceChoice; 8] = [
    SourceChoice::LiveSystem,
    SourceChoice::LiveInput,
    SourceChoice::LanSync,
    SourceChoice::Off,
    SourceChoice::Synthetic(Signal::Silence),
    SourceChoice::Synthetic(Signal::Tone { hz: 440.0 }),
    SourceChoice::Synthetic(Signal::Pulse75Bpm),
    SourceChoice::Synthetic(Signal::Sweep),
];

pub(crate) fn source_label(source: SourceChoice) -> &'static str {
    match source {
        SourceChoice::LiveSystem => "Live: System Audio (Music / Desktop)",
        SourceChoice::LiveInput => "Live: Microphone / Line-in",
        SourceChoice::LanSync => "Live: Network / TV LAN Sync (UDP :5053)",
        SourceChoice::Off => "Off (audio disabled)",
        SourceChoice::Synthetic(Signal::Silence) => "Test: Silence",
        SourceChoice::Synthetic(Signal::Tone { .. }) => "Test: 440 Hz tone",
        SourceChoice::Synthetic(Signal::Pulse75Bpm) => "Test: 75 BPM pulse",
        SourceChoice::Synthetic(Signal::Sweep) => "Test: 80 Hz - 8 kHz sweep",
    }
}

const AMBER: Color32 = Color32::from_rgb(255, 190, 80);
const CYAN: Color32 = Color32::from_rgb(120, 220, 255);

pub fn draw(ctx: &egui::Context, controls: &mut Controls, diag: &Diagnostics<'_>) {
    if !controls.show_panel {
        return;
    }

    let frame = Frame::new().fill(Color32::from_black_alpha(210)).inner_margin(Margin::same(14));
    egui::SidePanel::left("controls").resizable(false).exact_width(330.0).frame(frame).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("PlayStation Visual Lab");
            ui.label(RichText::new("v1.2 \u{b7} PS3 & PSP Audio Visualiser").weak());
            ui.separator();

            scene_picker(ui, controls, diag);
            ui.separator();
            theme_picker(ui, &mut controls.settings);
            ui.separator();
            fidelity(ui, &mut controls.settings);
            ui.separator();
            audio(ui, controls, diag);
            ui.separator();
            music_overlay(ui, &mut controls.settings, diag);
            ui.separator();

            let cam_count = GAIA_CAMERA_NAMES.len() as u8;
            ui.horizontal_wrapped(|ui| {
                controls.toggle_pause |= ui.button("Pause (Space)").clicked();
                controls.restart |= ui.button("Restart (R)").clicked();
                controls.toggle_fullscreen |= ui.button("Fullscreen (F)").clicked();
                if ui.button("Hide (H)").clicked() {
                    controls.show_panel = false;
                }
                if ui.button("Prev Angle (V)").clicked() {
                    controls.settings.gaia_camera =
                        (controls.settings.gaia_camera + cam_count - 1) % cam_count;
                }
                if ui.button("Next Angle (C)").clicked() {
                    controls.settings.gaia_camera = (controls.settings.gaia_camera + 1) % cam_count;
                }
                if ui.button("Overlay (O)").clicked() {
                    controls.settings.overlay_style = controls.settings.overlay_style.next();
                }
                if ui
                    .button("Reset Defaults")
                    .on_hover_text("Reset theme, hue shift, gain, intensity & visualiser settings (Backspace)")
                    .clicked()
                {
                    controls.settings.reset_visual_defaults();
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Keys: \u{2190}/\u{2192} scene \u{b7} \u{2191}/\u{2193} colour \u{b7} C/V angle \u{b7} O overlay \u{b7} [/] gain",
                )
                .small()
                .weak(),
            );
            ui.separator();
            diagnostics(ui, controls, diag);
        });
    });
}

fn scene_picker(ui: &mut egui::Ui, controls: &mut Controls, diag: &Diagnostics<'_>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Visualiser").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("\u{25b6}").on_hover_text("Next (Right arrow)").clicked() {
                controls.scene = controls.scene.next();
            }
            if ui.small_button("\u{25c0}").on_hover_text("Previous (Left arrow)").clicked() {
                controls.scene = controls.scene.prev();
            }
        });
    });

    let current_label = format!("{} \u{b7} {}", diag.scene.system, diag.scene.title);
    egui::ComboBox::from_id_salt("scene_combo").width(295.0).selected_text(current_label).show_ui(ui, |ui| {
        ui.label(RichText::new("PlayStation 3").small().strong().color(CYAN));
        for id in SceneId::ALL.into_iter().filter(|id| id.info().system == "PS3") {
            let info = id.info();
            ui.selectable_value(&mut controls.scene, id, format!("PS3 \u{b7} {}", info.title));
        }
        ui.separator();
        ui.label(RichText::new("PlayStation Portable").small().strong().color(CYAN));
        for id in SceneId::ALL.into_iter().filter(|id| id.info().system == "PSP") {
            let info = id.info();
            ui.selectable_value(&mut controls.scene, id, format!("PSP \u{b7} {}", info.title));
        }
    });

    ui.label(RichText::new(diag.scene.description).small().weak());

    if controls.scene == SceneId::Ps3Gaia {
        ui.add_space(6.0);
        let cam_count = GAIA_CAMERA_NAMES.len() as u8;
        let cur = controls.settings.gaia_camera.min(cam_count - 1);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Gaia Camera (C)").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("\u{25b6}").on_hover_text("Next angle (C)").clicked() {
                    controls.settings.gaia_camera = (cur + 1) % cam_count;
                }
                if ui.small_button("\u{25c0}").on_hover_text("Previous angle (V)").clicked() {
                    controls.settings.gaia_camera = (cur + cam_count - 1) % cam_count;
                }
            });
        });
        egui::ComboBox::from_id_salt("gaia_cam_combo")
            .width(295.0)
            .selected_text(GAIA_CAMERA_NAMES[cur as usize])
            .show_ui(ui, |ui| {
                for (idx, &label) in GAIA_CAMERA_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut controls.settings.gaia_camera, idx as u8, label);
                }
            });
        ui.horizontal(|ui| {
            ui.label("Gaia style:");
            ui.radio_value(&mut controls.settings.gaia_high_res, false, "PS3 Classic");
            ui.radio_value(&mut controls.settings.gaia_high_res, true, "High-Res (4K)");
        });
    }
}

fn theme_picker(ui: &mut egui::Ui, settings: &mut SceneSettings) {
    let prev_theme = settings.theme;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Theme Colour").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("\u{25b6}").on_hover_text("Next colour (Up arrow)").clicked() {
                settings.theme = settings.theme.next();
            }
            if ui.small_button("\u{25c0}").on_hover_text("Previous colour (Down arrow)").clicked() {
                settings.theme = settings.theme.prev();
            }
        });
    });

    egui::ComboBox::from_id_salt("theme_combo").width(295.0).selected_text(settings.theme.label()).show_ui(ui, |ui| {
        for t in ThemeColor::ALL {
            ui.selectable_value(&mut settings.theme, t, t.label());
        }
    });

    if settings.theme != prev_theme {
        // Switching to a new Theme Colour immediately overrides any ad-hoc Hue Shift tweak.
        settings.hue_radians = 0.0;
    }

    if settings.theme == ThemeColor::Original {
        let mut custom_time = settings.month_override.is_some() || settings.hour_override.is_some();
        if ui.checkbox(&mut custom_time, "Preview custom month / hour").changed() {
            if custom_time {
                let (m, h) = psvl_core::current_month_and_hour();
                settings.month_override = Some(m);
                settings.hour_override = Some(h);
            } else {
                settings.month_override = None;
                settings.hour_override = None;
            }
        }
        if custom_time {
            let mut m = settings.month_override.unwrap_or(11);
            if ui.add(egui::Slider::new(&mut m, 1..=12).text("Month")).changed() {
                settings.month_override = Some(m);
            }
            let mut h = settings.hour_override.unwrap_or(12.0);
            if ui.add(egui::Slider::new(&mut h, 0.0..=23.9).text("Hour").fixed_decimals(1)).changed() {
                settings.hour_override = Some(h);
            }
        }
    }
}

fn fidelity(ui: &mut egui::Ui, settings: &mut SceneSettings) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Visual Settings").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("Reset to Defaults")
                .on_hover_text("Restore default theme, hue shift (0°), gain, reactivity & intensity")
                .clicked()
            {
                settings.reset_visual_defaults();
            }
        });
    });
    ui.horizontal(|ui| {
        ui.radio_value(&mut settings.fidelity_mode, FidelityMode::Authentic, "Authentic");
        ui.radio_value(&mut settings.fidelity_mode, FidelityMode::Enhanced, "Enhanced");
    });
    ui.add(egui::Slider::new(&mut settings.sensitivity, 0.2..=3.0).text("Audio gain"));
    ui.add_enabled(
        settings.fidelity_mode == FidelityMode::Enhanced,
        egui::Slider::new(&mut settings.reactivity, 0.0..=1.0).text("Reactivity"),
    );
    ui.add(egui::Slider::new(&mut settings.intensity, 0.1..=1.0).text("Intensity"));
    ui.horizontal(|ui| {
        let mut degrees = settings.hue_radians.to_degrees();
        if ui.add(egui::Slider::new(&mut degrees, -180.0..=180.0).text("Hue shift").suffix("\u{b0}")).changed() {
            settings.hue_radians = degrees.to_radians();
        }
        if settings.hue_radians.abs() > 1e-3 && ui.small_button("0\u{b0}").on_hover_text("Reset hue shift").clicked() {
            settings.hue_radians = 0.0;
        }
    });
    ui.add(egui::Slider::new(&mut settings.psp_lcd_ghosting, 0.0..=1.0).text("PSP LCD ghosting (G)").fixed_decimals(2))
        .on_hover_text("Authentic PSP-1000/2000 LCD pixel relaxation & temporal trail on PSP visualisers (0 = off)");
    ui.checkbox(&mut settings.retro_pixel_mode, "PSP 480x272 / 16-bit retro mode (P)");
}

fn audio(ui: &mut egui::Ui, controls: &mut Controls, diag: &Diagnostics<'_>) {
    ui.label(RichText::new("Audio Input").strong());
    egui::ComboBox::from_id_salt("audio_combo").width(295.0).selected_text(source_label(controls.source)).show_ui(
        ui,
        |ui| {
            for choice in SOURCES {
                ui.selectable_value(&mut controls.source, choice, source_label(choice));
            }
        },
    );
    if let Some(err) = diag.source_error {
        ui.label(RichText::new(err).small().color(AMBER));
    } else {
        ui.label(RichText::new(format!("Active: {}", diag.source_name)).small().weak());
    }
    let spectrum = diag.spectrum;
    for (name, value) in
        [("Bass", spectrum.bass), ("Mid", spectrum.mid), ("High", spectrum.high), ("Level", spectrum.rms)]
    {
        ui.add(
            egui::ProgressBar::new((value * controls.settings.sensitivity).clamp(0.0, 1.0))
                .text(format!("{name} {value:.2}")),
        );
    }
    if controls.source != SourceChoice::Off && spectrum.silent {
        ui.label(RichText::new("waiting for audio signal...").small().color(AMBER));
    }
    if controls.source != SourceChoice::LanSync {
        ui.checkbox(&mut controls.lan_broadcast, "Broadcast to Living Room TV (LAN :5053)").on_hover_text(
            "Stream 60 Hz analysed spectrum & Now Playing metadata over Wi-Fi/Ethernet to Sony Bravia / Apple TV",
        );
    }
}

fn music_overlay(ui: &mut egui::Ui, settings: &mut SceneSettings, diag: &Diagnostics<'_>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Music Overlay (O)").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("\u{25b6}").on_hover_text("Cycle overlay (O)").clicked() {
                settings.overlay_style = settings.overlay_style.next();
            }
        });
    });

    egui::ComboBox::from_id_salt("overlay_combo").width(295.0).selected_text(settings.overlay_style.label()).show_ui(
        ui,
        |ui| {
            for style in OverlayStyle::ALL {
                ui.selectable_value(&mut settings.overlay_style, style, style.label());
            }
        },
    );

    if let Some(track) = diag.now_playing {
        let state_tag = if track.is_playing { "\u{25b6}" } else { "\u{23f8}" };
        let summary = if track.artist.is_empty() {
            format!("{state_tag} {}: {}", track.source_app, track.title)
        } else {
            format!("{state_tag} {}: {} \u{2014} {}", track.source_app, track.title, track.artist)
        };
        ui.label(RichText::new(summary).small().color(CYAN));
    } else {
        ui.label(RichText::new("Auto-detects MusicBee, VLC, Spotify, Apple Music, WMP & web players").small().weak());
    }

    ui.checkbox(&mut settings.overlay_only_when_playing, "Hide overlay when no player is open");
}

fn diagnostics(ui: &mut egui::Ui, controls: &mut Controls, diag: &Diagnostics<'_>) {
    ui.collapsing("Diagnostics", |ui| {
        let adapter = diag.adapter;
        let clock_mode = match diag.clock.mode() {
            ClockMode::RealTime => "real time".to_owned(),
            ClockMode::FixedStep { hz } => format!("fixed {hz} Hz"),
        };
        let rows = [
            ("Backend", format!("{:?}", adapter.backend)),
            ("Adapter", adapter.name.clone()),
            ("Surface", format!("{:?}, {:?}", diag.surface_format, diag.present_mode)),
            ("Size", format!("{} x {} px @ {:.1}x", diag.size_px[0], diag.size_px[1], ui.ctx().pixels_per_point())),
            ("Frame rate", format!("{:.1} FPS ({:.2} ms)", diag.fps, diag.frame_ms)),
            (
                "Clock",
                format!(
                    "{clock_mode}, frame {}, t = {:.2} s{}",
                    diag.clock.frame(),
                    diag.clock.time(),
                    if diag.clock.is_paused() { " (paused)" } else { "" }
                ),
            ),
            ("Seed", format!("{:#x}", diag.clock.seed())),
            ("GPU recoveries", diag.device_recoveries.to_string()),
        ];
        egui::Grid::new("diagnostics").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
            for (label, value) in rows {
                ui.label(RichText::new(label).weak());
                ui.label(value);
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        if ui.button("Simulate GPU device loss (debug)").clicked() {
            controls.simulate_device_loss = true;
        }
    });
}
