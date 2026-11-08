//! egui control panel and diagnostics. Pure UI: it edits [`Controls`] and
//! reads [`Diagnostics`]; the host decides what to do with the requests.

use egui::{Color32, Frame, Margin, RichText};
use psvl_audio_core::Signal;
use psvl_core::{AnimationClock, ClockMode, FidelityMode, SpectrumFrame};
use psvl_scenes::SceneInfo;

/// Everything the user can change, plus one-shot requests the host consumes
/// (and clears) once per frame.
pub struct Controls {
    pub settings: psvl_core::SceneSettings,
    /// `None` = audio disabled.
    pub source: Option<Signal>,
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
    pub spectrum: &'a SpectrumFrame,
    pub device_recoveries: u32,
}

const SOURCES: [Option<Signal>; 5] =
    [None, Some(Signal::Silence), Some(Signal::Tone { hz: 440.0 }), Some(Signal::Pulse75Bpm), Some(Signal::Sweep)];

fn source_label(source: Option<Signal>) -> &'static str {
    match source {
        None => "Off (audio disabled)",
        Some(Signal::Silence) => "Silence",
        Some(Signal::Tone { .. }) => "440 Hz tone",
        Some(Signal::Pulse75Bpm) => "75 BPM pulse",
        Some(Signal::Sweep) => "80 Hz - 8 kHz sweep",
    }
}

const AMBER: Color32 = Color32::from_rgb(255, 190, 80);

pub fn draw(ctx: &egui::Context, controls: &mut Controls, diag: &Diagnostics<'_>) {
    if !controls.show_panel {
        return;
    }
    let frame = Frame::new().fill(Color32::from_black_alpha(205)).inner_margin(Margin::same(14));
    egui::SidePanel::left("controls").resizable(false).exact_width(320.0).frame(frame).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("PlayStation Visual Lab");
            ui.label(RichText::new("native \u{b7} wgpu \u{b7} experimental").weak());
            ui.separator();

            ui.label(RichText::new(diag.scene.title).strong());
            if diag.scene.experimental {
                ui.label(RichText::new("EXPERIMENTAL: not matched against firmware captures").color(AMBER));
            }
            ui.label(RichText::new(diag.scene.description).weak());
            ui.separator();

            fidelity(ui, &mut controls.settings);
            ui.separator();
            audio(ui, controls, diag);
            ui.separator();

            ui.horizontal_wrapped(|ui| {
                controls.toggle_pause |= ui.button("Pause / resume (Space)").clicked();
                controls.restart |= ui.button("Restart (R)").clicked();
                controls.toggle_fullscreen |= ui.button("Fullscreen (F)").clicked();
                if ui.button("Hide panel (H)").clicked() {
                    controls.show_panel = false;
                }
            });
            ui.separator();
            diagnostics(ui, controls, diag);
        });
    });
}

fn fidelity(ui: &mut egui::Ui, settings: &mut psvl_core::SceneSettings) {
    ui.label("Fidelity profile");
    ui.horizontal(|ui| {
        ui.radio_value(&mut settings.fidelity_mode, FidelityMode::Authentic, "Authentic");
        ui.radio_value(&mut settings.fidelity_mode, FidelityMode::Enhanced, "Enhanced");
    });
    ui.label(
        RichText::new(match settings.fidelity_mode {
            FidelityMode::Authentic => "Audio does not move the picture.",
            FidelityMode::Enhanced => "Audio may drive the effect.",
        })
        .weak(),
    );
    ui.add_enabled(
        settings.fidelity_mode == FidelityMode::Enhanced,
        egui::Slider::new(&mut settings.reactivity, 0.0..=1.0).text("Reactivity"),
    );
    ui.add(egui::Slider::new(&mut settings.intensity, 0.1..=1.0).text("Intensity"));
    let mut degrees = settings.hue_radians.to_degrees();
    ui.add(egui::Slider::new(&mut degrees, -180.0..=180.0).text("Hue").suffix("\u{b0}"));
    settings.hue_radians = degrees.to_radians();
}

fn audio(ui: &mut egui::Ui, controls: &mut Controls, diag: &Diagnostics<'_>) {
    egui::ComboBox::from_label("Audio source").selected_text(source_label(controls.source)).show_ui(ui, |ui| {
        for choice in SOURCES {
            ui.selectable_value(&mut controls.source, choice, source_label(choice));
        }
    });
    ui.label(RichText::new("Analysis only. Nothing is played aloud.").weak());
    let spectrum = diag.spectrum;
    for (name, value) in
        [("Bass", spectrum.bass), ("Mid", spectrum.mid), ("High", spectrum.high), ("Level", spectrum.rms)]
    {
        ui.add(egui::ProgressBar::new(value.clamp(0.0, 1.0)).text(format!("{name} {value:.2}")));
    }
    if controls.source.is_some() && spectrum.silent {
        ui.label(RichText::new("signal is silent").color(AMBER));
    }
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
            ("Device type", format!("{:?}", adapter.device_type)),
            ("Driver", format!("{} {}", adapter.driver, adapter.driver_info).trim().to_owned()),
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
            ("Audio", diag.source_name.to_owned()),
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
