//! Command-line options. Hand-parsed: six flags do not justify a dependency.

use psvl_audio_core::Signal;
use psvl_core::{DEFAULT_SEED, FidelityMode};

pub const USAGE: &str = "\
psvl - PlayStation Visual Lab (native, experimental)

USAGE: psvl [OPTIONS]

OPTIONS:
  --source <off|silence|tone|pulse|sweep>  Built-in test signal to analyse (default: off)
  --mode <authentic|enhanced>              Fidelity profile (default: enhanced)
  --fixed-step                             Deterministic 60 Hz animation clock instead of real time
  --seed <N>                               Animation seed (default: 0x5053564C)
  --frames <N>                             Exit after presenting N frames (smoke tests, benchmarking)
  --debug-lose-device-at <N>               Destroy the GPU device at frame N to exercise recovery
  -h, --help                               Show this help

ENVIRONMENT:
  WGPU_BACKEND=metal|vulkan|dx12|gl        Force a graphics backend (default: Metal on macOS,
                                           Vulkan+DX12 on Windows, Vulkan elsewhere)
  WGPU_POWER_PREF=high|low                 Adapter power preference (default: high)

KEYS:  F fullscreen   Space pause   R restart   H hide panel";

#[derive(Debug, PartialEq)]
pub struct Cli {
    pub source: Option<Signal>,
    pub mode: FidelityMode,
    pub fixed_step: bool,
    pub seed: u64,
    pub frames: Option<u64>,
    pub lose_device_at: Option<u64>,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            source: None,
            // Nothing is verified against firmware yet, so "authentic" would claim
            // more than we know; start in enhanced so audio visibly drives the
            // scene. Pass `--mode authentic` for the no-reaction reference profile.
            mode: FidelityMode::Enhanced,
            fixed_step: false,
            seed: DEFAULT_SEED,
            frames: None,
            lose_device_at: None,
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
            "--source" => {
                cli.source = match value("--source")?.as_str() {
                    "off" => None,
                    "silence" => Some(Signal::Silence),
                    "tone" => Some(Signal::Tone { hz: 440.0 }),
                    "pulse" => Some(Signal::Pulse75Bpm),
                    "sweep" => Some(Signal::Sweep),
                    other => return Err(format!("unknown --source `{other}`")),
                }
            }
            "--mode" => {
                cli.mode = match value("--mode")?.as_str() {
                    "authentic" => FidelityMode::Authentic,
                    "enhanced" => FidelityMode::Enhanced,
                    other => return Err(format!("unknown --mode `{other}`")),
                }
            }
            "--seed" => cli.seed = number("--seed", &value("--seed")?)?,
            "--frames" => cli.frames = Some(number("--frames", &value("--frames")?)?),
            "--debug-lose-device-at" => {
                cli.lose_device_at = Some(number("--debug-lose-device-at", &value("--debug-lose-device-at")?)?)
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    Ok(Some(cli))
}

/// Decimal or `0x` hexadecimal.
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
            "--source",
            "pulse",
            "--mode",
            "authentic",
            "--fixed-step",
            "--seed",
            "0x10",
            "--frames",
            "300",
            "--debug-lose-device-at",
            "120",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(cli.source, Some(Signal::Pulse75Bpm));
        assert_eq!(cli.mode, FidelityMode::Authentic);
        assert!(cli.fixed_step);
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
        assert!(run(&["--frames"]).unwrap_err().contains("needs a value"));
        assert!(run(&["--frames", "many"]).unwrap_err().contains("whole number"));
    }
}
