//! Audio input interface, deterministic test signals and the analyser that
//! turns PCM into [`psvl_core::SpectrumFrame`]s.
//!
//! The renderer only ever sees `SpectrumFrame`. Everything platform specific
//! (a Core Audio process tap on macOS, WASAPI loopback on Windows, PipeWire on
//! Linux, a file decoder) lives behind [`AudioSource`] in its own adapter
//! crate, so no OS audio type leaks into scenes (ADR-002).

mod analyzer;

pub use analyzer::{Analyzer, FFT_SIZE};

use std::f64::consts::TAU;

/// A supplier of mono PCM for analysis.
///
/// Two kinds of implementation share this one interface:
/// * **Deterministic sources** (synthetic signals, decoded files) compute the
///   window from `time`, so frame N is reproducible, which is what reference
///   comparisons need.
/// * **Live sources** (system-audio capture, microphone) keep their own ring
///   buffer fed from an OS audio thread and ignore `time`, returning the most
///   recent samples.
///
/// Sources are analysis-only. Playing sound is a separate output path, so a
/// captured system stream is never sent to the speakers a second time.
pub trait AudioSource {
    /// Human-readable name for diagnostics.
    fn name(&self) -> &str;

    /// Sample rate in Hz of the PCM this source produces.
    fn sample_rate(&self) -> u32;

    /// Fill `out` with the `out.len()` mono samples ending at `time` seconds
    /// (the last element is the newest). Samples before the source started
    /// are zero.
    fn fill_window(&mut self, time: f64, out: &mut [f32]);
}

/// Peak level of the test signals, leaving headroom
/// (same as `PEAK` in tools/generate_reference_audio.py).
const PEAK: f64 = 0.32;
/// Length of one pass of the sweep, seconds (`DURATION` in the Python tool).
const SWEEP_SECONDS: f64 = 8.0;
const SWEEP_START_HZ: f64 = 80.0;
const SWEEP_END_HZ: f64 = 8000.0;

/// Test signals. `Pulse75Bpm` and `Sweep` use exactly the maths of
/// tools/generate_reference_audio.py, so the native analyser sees the same
/// stimulus you play into the physical consoles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    Silence,
    /// Constant sine at the given frequency.
    Tone {
        hz: f32,
    },
    /// 110 Hz sine under a 100 ms linear decay, repeating every 0.8 s (75 BPM).
    Pulse75Bpm,
    /// Logarithmic sweep 80 Hz to 8 kHz over 8 s, then repeating.
    Sweep,
}

impl Signal {
    /// Value at `t` seconds, in -1..=1. A pure function of time (no hidden
    /// state), so any frame can be reproduced without replaying earlier ones.
    pub fn sample(self, t: f64) -> f64 {
        if t < 0.0 {
            return 0.0;
        }
        match self {
            Signal::Silence => 0.0,
            Signal::Tone { hz } => PEAK * (TAU * f64::from(hz) * t).sin(),
            Signal::Pulse75Bpm => {
                let beat_phase = t % 0.8;
                let envelope = (1.0 - beat_phase / 0.10).max(0.0);
                PEAK * envelope * (TAU * 110.0 * t).sin()
            }
            Signal::Sweep => {
                let t = t % SWEEP_SECONDS;
                let k = (SWEEP_END_HZ / SWEEP_START_HZ).ln() / SWEEP_SECONDS;
                // Analytically integrated phase of an exponential chirp.
                let phase = TAU * SWEEP_START_HZ * (((k * t).exp() - 1.0) / k);
                // Half-second fades at both ends avoid clicks at the loop seam.
                let fade = 1.0_f64.min(t / 0.5).min((SWEEP_SECONDS - t).max(0.0) / 0.5);
                PEAK * fade * phase.sin()
            }
        }
    }
}

/// An [`AudioSource`] that synthesises a [`Signal`] on demand.
pub struct SyntheticSource {
    signal: Signal,
    sample_rate: u32,
    name: String,
}

impl SyntheticSource {
    pub fn new(signal: Signal, sample_rate: u32) -> Self {
        assert!(sample_rate > 0, "sample rate must be non-zero");
        let name = match signal {
            Signal::Silence => "Silence".to_owned(),
            Signal::Tone { hz } => format!("{hz} Hz tone"),
            Signal::Pulse75Bpm => "75 BPM pulse".to_owned(),
            Signal::Sweep => "80 Hz - 8 kHz sweep".to_owned(),
        };
        Self { signal, sample_rate, name }
    }
}

impl AudioSource for SyntheticSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn fill_window(&mut self, time: f64, out: &mut [f32]) {
        let step = 1.0 / f64::from(self.sample_rate);
        let last = out.len().saturating_sub(1);
        for (i, sample) in out.iter_mut().enumerate() {
            *sample = self.signal.sample(time - (last - i) as f64 * step) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden values produced by the real tools/generate_reference_audio.py
    // (runpy of pulse()/sweep(), before its 16-bit quantisation), so the
    // native signals stay identical to the stimuli played into the consoles.
    #[test]
    fn pulse_matches_python_generator() {
        for (t, expected) in [
            (0.02, 0.24347046817155943),
            (0.0612, -0.1233667803141642),
            (0.83, 0.213036659650114),
            (1.63, 0.21303665965011978), // exactly one beat later: 88 whole cycles of 110 Hz
            (0.40, 0.0),                 // decay finished: silent until the next beat
        ] {
            let got = Signal::Pulse75Bpm.sample(t);
            assert!((got - expected).abs() < 1e-9, "pulse({t}) = {got}, python = {expected}");
        }
    }

    #[test]
    fn sweep_matches_python_generator() {
        for (t, expected) in [
            (0.25, -0.010756527054119414),
            (1.0, 0.2710273726341204),
            (4.0, -0.3179310668306924),
            (7.9, 0.015720801627348978),
        ] {
            let got = Signal::Sweep.sample(t);
            assert!((got - expected).abs() < 1e-9, "sweep({t}) = {got}, python = {expected}");
        }
    }

    #[test]
    fn sweep_loops_seamlessly() {
        // Fades make both ends of one pass exactly zero, so the loop has no click.
        assert_eq!(Signal::Sweep.sample(0.0), 0.0);
        assert!(Signal::Sweep.sample(SWEEP_SECONDS - 1e-9).abs() < 1e-6);
        assert_eq!(Signal::Sweep.sample(SWEEP_SECONDS + 1.0), Signal::Sweep.sample(1.0));
    }

    #[test]
    fn window_ends_at_requested_time_and_is_zero_before_start() {
        let mut source = SyntheticSource::new(Signal::Tone { hz: 440.0 }, 48_000);
        let mut out = [1.0_f32; 4];
        // Window ends at t = 2 samples, so it starts 1 sample *before* t = 0.
        source.fill_window(2.0 / 48_000.0, &mut out);
        assert_eq!(out[0], 0.0, "samples before the source started must be zero");
        assert_eq!(out[1], 0.0, "t = 0 is a sine zero crossing");
        assert!(out[3] > out[2] && out[2] > 0.0, "newest sample is last and the sine is rising");
    }

    #[test]
    fn tone_is_deterministic_regardless_of_call_order() {
        let mut a = SyntheticSource::new(Signal::Tone { hz: 1000.0 }, 48_000);
        let mut b = SyntheticSource::new(Signal::Tone { hz: 1000.0 }, 48_000);
        let (mut first, mut second) = ([0.0_f32; 256], [0.0_f32; 256]);
        a.fill_window(5.0, &mut first);
        b.fill_window(1.0, &mut second); // different history...
        b.fill_window(5.0, &mut second); // ...same final window
        assert_eq!(first, second);
    }
}
