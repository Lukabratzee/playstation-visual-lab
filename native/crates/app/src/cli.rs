//! Command-line options. Hand-parsed to keep dependencies minimal.

use std::path::PathBuf;

use psvl_audio_core::Signal;
use psvl_core::{DEFAULT_SEED, FidelityMode, OverlayStyle, ThemeColor};
use psvl_scenes::SceneId;

pub const USAGE: &str = "\
psvl - PlayStation Visual Lab (native visualiser)

USAGE: psvl [OPTIONS]

OPTIONS:
  --scene <id>                               Visualiser scene (e.g. ps3/xmb-waves, ps3/canyon, ps3/gaia,
                                             psp/wave, psp/dot-spectrum, psp/nebula, psp/oscilloscope,
                                             psp/bars, psp/green-curl, psp/paper-ripple)
  --theme <name>                             Theme colour (original, silver, gold, lightgreen, pink,
                                             green, violet, teal, blue, purple, amber, brown, red)
  --camera <0..8>                            Gaia camera angle (0 = auto cycle, 1..8 = lock angle)
  --gaia-style <classic|4k>                  Gaia look (classic = PS3 RSX grading, 4k = true-colour 4K)
  --psp-ghosting <0.0..1.0>                  PSP LCD ghosting & trail strength (default: 0.65, 0 = off)
  --overlay <auto|ps3|psp|off>               Now Playing music overlay (default: auto)
  --source <live|mic|lan|off|silence|tone|pulse|sweep>
                                             Audio source to analyse (default: live)
  --lan-broadcast                            Broadcast live 60 Hz spectrum & Now Playing to TVs on LAN (UDP :5053)
  --lan-relay                                Run headlessly as an always-on LAN audio & Now Playing TV relay daemon
  --mode <authentic|enhanced>                Fidelity profile (default: enhanced)
  --fullscreen                               Start in borderless fullscreen with panel hidden
  --fixed-step                               Deterministic 60 Hz animation clock instead of real time
  --seed <N>                                 Animation seed (default: 0x5053564C)
  --frames <N>                               Exit after presenting N frames (or frame index for --snapshot)
  --snapshot <path.png>                      Render a single offscreen PNG frame and exit
  --debug-lose-device-at <N>                 Destroy the GPU device at frame N to exercise recovery
  --debug-now-playing                        Print detected live Now Playing metadata & audio RMS, then exit
  -h, --help                                 Show this help

ENVIRONMENT:
  WGPU_BACKEND=metal|vulkan|dx12|gl          Force a graphics backend
  WGPU_POWER_PREF=high|low                   Adapter power preference (default: high)

KEYS:
  Left/Right   Previous / Next visualiser    1-9, 0   Jump to visualiser 1-10
  Up/Down      Previous / Next theme colour  C / V    Next / Prev Gaia camera angle
  F            Fullscreen (Esc exits)        H        Show / hide control panel
  M            Authentic / Enhanced mode     P / G    PSP Retro 480x272 / LCD Ghosting toggle
  O            Cycle PS3 / PSP music HUD     Space/R  Pause / Restart animation
  [ / ]        Audio sensitivity -/+";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SourceChoice {
    Off,
    LiveSystem,
    LiveInput,
    LanSync,
    Synthetic(Signal),
}

#[derive(Debug, PartialEq)]
pub struct Cli {
    pub scene: Option<SceneId>,
    pub theme: Option<ThemeColor>,
    pub camera: Option<u8>,
    pub gaia_high_res: Option<bool>,
    pub psp_ghosting: Option<f32>,
    pub overlay: Option<OverlayStyle>,
    pub source: SourceChoice,
    pub mode: Option<FidelityMode>,
    pub fullscreen: bool,
    pub fixed_step: bool,
    pub seed: u64,
    pub seed_explicit: bool,
    pub frames: Option<u64>,
    pub snapshot: Option<PathBuf>,
    pub lose_device_at: Option<u64>,
    pub debug_now_playing: bool,
    pub lan_broadcast: bool,
    pub lan_relay: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            scene: None,
            theme: None,
            camera: None,
            gaia_high_res: None,
            psp_ghosting: None,
            overlay: None,
            source: SourceChoice::LiveSystem,
            mode: None,
            fullscreen: false,
            fixed_step: false,
            seed: DEFAULT_SEED,
            seed_explicit: false,
            frames: None,
            snapshot: None,
            lose_device_at: None,
            debug_now_playing: false,
            lan_broadcast: false,
            lan_relay: false,
        }
    }
}

/// Parse arguments (without the program name). `Ok(None)` means help was requested.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Option<Cli>, String> {
    let mut cli = Cli::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--fixed-step" => cli.fixed_step = true,
            "--fullscreen" => cli.fullscreen = true,
            "--scene" => {
                let raw = value("--scene")?;
                cli.scene = Some(SceneId::from_id(&raw).ok_or_else(|| format!("unknown --scene `{raw}`"))?);
            }
            "--theme" => {
                let raw = value("--theme")?;
                let found = ThemeColor::ALL
                    .into_iter()
                    .find(|t| format!("{t:?}").eq_ignore_ascii_case(&raw))
                    .ok_or_else(|| format!("unknown --theme `{raw}`"))?;
                cli.theme = Some(found);
            }
            "--camera" => {
                let cam = number("--camera", &value("--camera")?)?;
                if cam > 8 {
                    return Err(format!("--camera expects 0..=8, got `{cam}`"));
                }
                cli.camera = Some(cam as u8);
            }
            "--gaia-style" => {
                cli.gaia_high_res = Some(match value("--gaia-style")?.as_str() {
                    "classic" | "ps3" => false,
                    "4k" | "high-res" => true,
                    other => return Err(format!("unknown --gaia-style `{other}` (expected classic or 4k)")),
                });
            }
            "--psp-ghosting" => {
                let raw = value("--psp-ghosting")?;
                let g: f32 = raw.parse().map_err(|_| format!("--psp-ghosting expects 0.0..=1.0, got `{raw}`"))?;
                if !g.is_finite() || !(0.0..=1.0).contains(&g) {
                    return Err(format!("--psp-ghosting expects 0.0..=1.0, got `{raw}`"));
                }
                cli.psp_ghosting = Some(g);
            }
            "--overlay" => {
                let raw = value("--overlay")?;
                cli.overlay = Some(
                    OverlayStyle::from_slug(&raw)
                        .ok_or_else(|| format!("unknown --overlay `{raw}` (expected auto, ps3, psp, or off)"))?,
                );
            }
            "--source" => {
                cli.source = match value("--source")?.as_str() {
                    "live" => SourceChoice::LiveSystem,
                    "mic" => SourceChoice::LiveInput,
                    "lan" | "tv" => SourceChoice::LanSync,
                    "off" => SourceChoice::Off,
                    "silence" => SourceChoice::Synthetic(Signal::Silence),
                    "tone" => SourceChoice::Synthetic(Signal::Tone { hz: 440.0 }),
                    "pulse" => SourceChoice::Synthetic(Signal::Pulse75Bpm),
                    "sweep" => SourceChoice::Synthetic(Signal::Sweep),
                    other => return Err(format!("unknown --source `{other}`")),
                }
            }
            "--mode" => {
                cli.mode = Some(match value("--mode")?.as_str() {
                    "authentic" => FidelityMode::Authentic,
                    "enhanced" => FidelityMode::Enhanced,
                    other => return Err(format!("unknown --mode `{other}`")),
                });
            }
            "--seed" => {
                cli.seed = number("--seed", &value("--seed")?)?;
                cli.seed_explicit = true;
            }
            "--frames" => cli.frames = Some(number("--frames", &value("--frames")?)?),
            "--snapshot" => cli.snapshot = Some(PathBuf::from(value("--snapshot")?)),
            "--debug-lose-device-at" => {
                cli.lose_device_at = Some(number("--debug-lose-device-at", &value("--debug-lose-device-at")?)?)
            }
            "--debug-now-playing" => cli.debug_now_playing = true,
            "--lan-broadcast" => cli.lan_broadcast = true,
            "--lan-relay" => cli.lan_relay = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    Ok(Some(cli))
}

fn number(name: &str, text: &str) -> Result<u64, String> {
    let parsed = match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse(),
    };
    parsed.map_err(|_| format!("{name} expects a whole number, got `{text}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Option<Cli>, String> {
        parse(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn no_arguments_gives_defaults() {
        assert_eq!(run(&[]), Ok(Some(Cli::default())));
    }

    #[test]
    fn every_option_is_parsed() {
        let cli = run(&[
            "--scene",
            "ps3/gaia",
            "--theme",
            "blue",
            "--gaia-style",
            "classic",
            "--psp-ghosting",
            "0.8",
            "--overlay",
            "psp",
            "--source",
            "pulse",
            "--mode",
            "authentic",
            "--fullscreen",
            "--fixed-step",
            "--seed",
            "0x10",
            "--frames",
            "300",
            "--snapshot",
            "out.png",
            "--debug-lose-device-at",
            "120",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(cli.scene, Some(SceneId::Ps3Gaia));
        assert_eq!(cli.theme, Some(ThemeColor::Blue));
        assert_eq!(cli.gaia_high_res, Some(false));
        assert_eq!(cli.psp_ghosting, Some(0.8));
        assert_eq!(cli.overlay, Some(OverlayStyle::Psp));
        assert_eq!(cli.source, SourceChoice::Synthetic(Signal::Pulse75Bpm));
        assert_eq!(cli.mode, Some(FidelityMode::Authentic));
        assert!(cli.fullscreen);
        assert!(cli.fixed_step);
        assert_eq!(cli.snapshot, Some(PathBuf::from("out.png")));
        assert_eq!((cli.seed, cli.frames, cli.lose_device_at), (16, Some(300), Some(120)));
    }

    #[test]
    fn help_is_reported_not_an_error() {
        assert_eq!(run(&["--help"]), Ok(None));
    }

    #[test]
    fn bad_input_is_rejected_with_a_reason() {
        assert!(run(&["--bogus"]).unwrap_err().contains("unknown option"));
        assert!(run(&["--source", "radio"]).unwrap_err().contains("unknown --source"));
        assert!(run(&["--scene", "ps2/towers"]).unwrap_err().contains("unknown --scene"));
        assert!(run(&["--frames"]).unwrap_err().contains("needs a value"));
        assert!(run(&["--frames", "many"]).unwrap_err().contains("whole number"));
    }
}
