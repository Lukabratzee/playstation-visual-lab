use std::f64::consts::TAU;

use psvl_core::{SILENCE_RMS, SpectrumFrame};

use crate::AudioSource;

/// FFT length in samples (`analyser.fftSize` in web/audio.js).
pub const FFT_SIZE: usize = 2048;
const BIN_COUNT: usize = FFT_SIZE / 2;

// The constants below reproduce the browser prototype's pipeline
// (web/audio.js + web/analysis.js) so native and browser studies receive
// comparable band values. They are *not* validated against console behaviour.

/// Web Audio `AnalyserNode` default dB range mapped onto 0..=1.
const MIN_DB: f32 = -100.0;
const MAX_DB: f32 = -30.0;
/// `analyser.smoothingTimeConstant` in web/audio.js.
const TIME_SMOOTHING: f32 = 0.76;
/// Band edges in Hz: bass, mid, high (`update()` in web/audio.js).
const BANDS_HZ: [(f32, f32); 3] = [(30.0, 180.0), (180.0, 2200.0), (2200.0, 12000.0)];
/// Asymmetric smoothing of band values: fast rise, slow fall (`smooth()` in web/analysis.js).
const BAND_RISE: f32 = 0.42;
const BAND_FALL: f32 = 0.14;

/// Turns windows of mono PCM into [`SpectrumFrame`]s.
///
/// Stateful: the time smoothing means each frame depends on the ones before
/// it, so feed windows in order. The same sequence of windows always yields
/// the same frames (no randomness, no wall-clock reads).
pub struct Analyzer {
    sample_rate: u32,
    blackman: Vec<f32>,
    twiddle_cos: Vec<f32>,
    twiddle_sin: Vec<f32>,
    pcm: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    smoothed_magnitude: Vec<f32>,
    frame: SpectrumFrame,
}

impl Analyzer {
    pub fn new(sample_rate: u32) -> Self {
        assert!(sample_rate > 0, "sample rate must be non-zero");
        // Blackman window, alpha = 0.16, as specified for Web Audio's AnalyserNode.
        let alpha = 0.16_f64;
        let blackman = (0..FFT_SIZE)
            .map(|n| {
                let x = TAU * n as f64 / FFT_SIZE as f64;
                (0.5 * (1.0 - alpha) - 0.5 * x.cos() + 0.5 * alpha * (2.0 * x).cos()) as f32
            })
            .collect();
        let (twiddle_cos, twiddle_sin) = twiddles(FFT_SIZE);
        let mut frame = SpectrumFrame::silent(0.0);
        frame.bins = vec![0.0; BIN_COUNT];
        Self {
            sample_rate,
            blackman,
            twiddle_cos,
            twiddle_sin,
            pcm: vec![0.0; FFT_SIZE],
            re: vec![0.0; FFT_SIZE],
            im: vec![0.0; FFT_SIZE],
            smoothed_magnitude: vec![0.0; BIN_COUNT],
            frame,
        }
    }

    /// Forget all smoothing history (call when the audio source changes).
    pub fn reset(&mut self) {
        self.smoothed_magnitude.fill(0.0);
        self.frame = SpectrumFrame::silent(0.0);
        self.frame.bins = vec![0.0; BIN_COUNT];
    }

    /// Pull the window ending at `time` from `source` and analyse it.
    pub fn analyse_source(&mut self, source: &mut dyn AudioSource, time: f64) -> &SpectrumFrame {
        debug_assert_eq!(source.sample_rate(), self.sample_rate, "build a new Analyzer for a new rate");
        let mut pcm = std::mem::take(&mut self.pcm);
        source.fill_window(time, &mut pcm);
        self.analyse(time, &pcm);
        self.pcm = pcm;
        &self.frame
    }

    /// Analyse exactly [`FFT_SIZE`] mono samples. Non-finite samples (a faulty
    /// capture device) are treated as zero so one bad buffer cannot poison the
    /// smoothing state forever.
    pub fn analyse(&mut self, timestamp: f64, samples: &[f32]) -> &SpectrumFrame {
        assert_eq!(samples.len(), FFT_SIZE, "analyser needs exactly {FFT_SIZE} samples");

        let mut energy = 0.0_f64;
        for (i, &raw) in samples.iter().enumerate() {
            let x = if raw.is_finite() { raw } else { 0.0 };
            energy += f64::from(x) * f64::from(x);
            self.re[i] = x * self.blackman[i];
            self.im[i] = 0.0;
        }
        let rms = (energy / FFT_SIZE as f64).sqrt() as f32;

        fft(&mut self.re, &mut self.im, &self.twiddle_cos, &self.twiddle_sin);

        let is_silent = rms < SILENCE_RMS;
        let scale = 1.0 / FFT_SIZE as f32;
        for k in 0..BIN_COUNT {
            let magnitude = if is_silent { 0.0 } else { self.re[k].hypot(self.im[k]) * scale };
            let smooth_k = if is_silent { 0.55 } else { TIME_SMOOTHING };
            let mut smoothed = smooth_k * self.smoothed_magnitude[k] + (1.0 - smooth_k) * magnitude;
            if is_silent && smoothed < 1.0e-6 {
                smoothed = 0.0;
            }
            self.smoothed_magnitude[k] = smoothed;
            let db = 20.0 * smoothed.max(1.0e-12).log10();
            self.frame.bins[k] = ((db - MIN_DB) / (MAX_DB - MIN_DB)).clamp(0.0, 1.0);
        }

        let fall_rate = if is_silent { 0.24 } else { BAND_FALL };
        let mut bands = [self.frame.bass, self.frame.mid, self.frame.high];
        for (band, &(low_hz, high_hz)) in bands.iter_mut().zip(&BANDS_HZ) {
            let target = if is_silent {
                0.0
            } else {
                let raw = average_band(&self.frame.bins, self.sample_rate, low_hz, high_hz);
                // Gently boost quiet material without hard clipping (web/audio.js).
                (raw * 1.6).powf(0.85).min(1.0)
            };
            let alpha = if target > *band { BAND_RISE } else { fall_rate };
            *band += (target - *band) * alpha;
            if is_silent && *band < 1.5e-3 {
                *band = 0.0;
            }
        }

        // 16 log-spaced bands from 35 Hz to 14 kHz for multi-column visualisers.
        const MIN_HZ: f32 = 35.0;
        const MAX_HZ: f32 = 14_000.0;
        let ratio = (MAX_HZ / MIN_HZ).powf(1.0 / 16.0);
        for i in 0..16 {
            let lo = MIN_HZ * ratio.powi(i as i32);
            let hi = lo * ratio;
            let target = if is_silent {
                0.0
            } else {
                let raw = average_band(&self.frame.bins, self.sample_rate, lo, hi);
                (raw * 1.65).powf(0.85).min(1.0)
            };
            let cur = &mut self.frame.bands[i];
            let alpha = if target > *cur { BAND_RISE } else { fall_rate };
            *cur += (target - *cur) * alpha;
            if is_silent && *cur < 1.5e-3 {
                *cur = 0.0;
            }
        }

        // 64-sample phase-triggered & temporally smoothed waveform slice (~10.7 ms @ 48 kHz)
        // so oscilloscope visualisers lock smoothly onto musical pitch instead of jumping randomly in phase.
        let search_start = FFT_SIZE.saturating_sub(1536);
        let search_end = FFT_SIZE.saturating_sub(513);
        let mut trigger = search_end;
        let mut best_slope = 0.0_f32;
        for idx in search_start..search_end {
            let a = samples[idx];
            let b = samples[idx + 1];
            if a.is_finite() && b.is_finite() && a <= 0.0 && b > 0.0 {
                let slope = b - a;
                if slope > best_slope {
                    best_slope = slope;
                    trigger = idx;
                }
            }
        }
        for (i, dst) in self.frame.waveform.iter_mut().enumerate() {
            let raw = samples[trigger + i * 8];
            let clean = if raw.is_finite() { raw.clamp(-1.0, 1.0) } else { 0.0 };
            *dst = *dst * 0.42 + clean * 0.58;
        }

        self.frame.timestamp = timestamp;
        self.frame.bass = bands[0];
        self.frame.mid = bands[1];
        self.frame.high = bands[2];
        self.frame.rms = rms;
        self.frame.silent = rms < SILENCE_RMS;
        &self.frame
    }
}

/// Mean level over the bins covering `low_hz..=high_hz`; a port of
/// `averageBand()` in web/analysis.js, including its out-of-range handling.
fn average_band(bins: &[f32], sample_rate: u32, low_hz: f32, high_hz: f32) -> f32 {
    if bins.is_empty() {
        return 0.0;
    }
    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    let first = (low_hz / bin_hz).floor().max(0.0) as usize;
    let last = ((high_hz / bin_hz).ceil() as usize).min(bins.len() - 1);
    if first > last {
        return 0.0;
    }
    bins[first..=last].iter().sum::<f32>() / (last - first + 1) as f32
}

/// cos/sin of `2*pi*k/n` for `k` in `0..n/2`, computed in f64 then rounded.
fn twiddles(n: usize) -> (Vec<f32>, Vec<f32>) {
    (0..n / 2)
        .map(|k| {
            let angle = TAU * k as f64 / n as f64;
            (angle.cos() as f32, angle.sin() as f32)
        })
        .unzip()
}

/// In-place iterative radix-2 decimation-in-time FFT. `re.len()` must be a
/// power of two (at least 2) and the twiddle tables must come from [`twiddles`].
fn fft(re: &mut [f32], im: &mut [f32], twiddle_cos: &[f32], twiddle_sin: &[f32]) {
    let n = re.len();
    assert!(n >= 2 && n.is_power_of_two() && im.len() == n && twiddle_cos.len() == n / 2);

    // Bit-reversal permutation.
    let shift = usize::BITS - n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> shift;
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let stride = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..half {
                // w = e^(-2*pi*i*k/len)
                let (wr, wi) = (twiddle_cos[k * stride], -twiddle_sin[k * stride]);
                let (a, b) = (start + k, start + k + half);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Signal, SyntheticSource};

    const RATE: u32 = 48_000;

    /// Run `frames` consecutive 60 Hz analysis frames of `signal`; return the last.
    fn settle(signal: Signal, frames: u32) -> SpectrumFrame {
        let mut source = SyntheticSource::new(signal, RATE);
        let mut analyzer = Analyzer::new(RATE);
        let mut last = SpectrumFrame::default();
        for i in 0..frames {
            last = analyzer.analyse_source(&mut source, 1.0 + f64::from(i) / 60.0).clone();
        }
        last
    }

    #[test]
    fn fft_matches_naive_dft() {
        let n = 64;
        let (cos, sin) = twiddles(n);
        let mut seed = 12345_u32;
        let input: Vec<f32> = (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
            })
            .collect();
        let (mut re, mut im) = (input.clone(), vec![0.0; n]);
        fft(&mut re, &mut im, &cos, &sin);
        for k in 0..n {
            let (mut sum_re, mut sum_im) = (0.0_f64, 0.0_f64);
            for (t, &x) in input.iter().enumerate() {
                let angle = -TAU * (k * t) as f64 / n as f64;
                sum_re += f64::from(x) * angle.cos();
                sum_im += f64::from(x) * angle.sin();
            }
            assert!((f64::from(re[k]) - sum_re).abs() < 1e-4, "re[{k}]");
            assert!((f64::from(im[k]) - sum_im).abs() < 1e-4, "im[{k}]");
        }
    }

    #[test]
    fn exact_bin_tone_peaks_in_that_bin() {
        let bin = 100;
        let mut analyzer = Analyzer::new(RATE);
        let hz = bin as f32 * RATE as f32 / FFT_SIZE as f32;
        let samples: Vec<f32> =
            (0..FFT_SIZE).map(|i| (0.5 * (TAU * f64::from(hz) * i as f64 / f64::from(RATE)).sin()) as f32).collect();
        let frame = analyzer.analyse(0.0, &samples);
        let peak = frame.bins.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(peak, bin);
    }

    #[test]
    fn silence_is_flagged_and_all_zero() {
        let frame = settle(Signal::Silence, 10);
        assert!(frame.silent);
        assert_eq!((frame.rms, frame.bass, frame.mid, frame.high), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(frame.bins.len(), BIN_COUNT);
    }

    #[test]
    fn each_tone_lights_its_own_band_most() {
        for (hz, expected) in [(100.0, 0), (1000.0, 1), (5000.0, 2)] {
            let frame = settle(Signal::Tone { hz }, 30);
            let bands = [frame.bass, frame.mid, frame.high];
            let loudest = (0..3).max_by(|&a, &b| bands[a].total_cmp(&bands[b])).unwrap();
            assert_eq!(loudest, expected, "{hz} Hz tone gave bands {bands:?}");
            // Band values are *averages over every bin in the band* (as in the
            // browser prototype), so one narrow tone only moves a wide band a
            // little: assert visibility and dominance, not an absolute level.
            assert!(bands[expected] > 0.03, "{hz} Hz tone should be visible: {bands:?}");
            for (i, &other) in bands.iter().enumerate().filter(|&(i, _)| i != expected) {
                assert!(other < 0.25 * bands[expected], "{hz} Hz tone leaks into band {i}: {bands:?}");
            }
            assert!(!frame.silent);
            // A sine of amplitude 0.32 has RMS 0.32 / sqrt(2).
            assert!((frame.rms - 0.32 / 2.0_f32.sqrt()).abs() < 0.005, "rms = {}", frame.rms);
        }
    }

    #[test]
    fn pulse_alternates_between_sound_and_silence_at_75_bpm() {
        let mut source = SyntheticSource::new(Signal::Pulse75Bpm, RATE);
        let mut analyzer = Analyzer::new(RATE);
        let (mut silent_frames, mut loud_frames, mut peak_bass) = (0, 0, 0.0_f32);
        for i in 0..120 {
            // 2 seconds at 60 fps covers 2.5 beats.
            let frame = analyzer.analyse_source(&mut source, f64::from(i) / 60.0);
            if frame.silent {
                silent_frames += 1;
            } else {
                loud_frames += 1;
            }
            peak_bass = peak_bass.max(frame.bass);
        }
        assert!(silent_frames > 40, "gaps between beats are digital silence: {silent_frames}");
        assert!(loud_frames > 5, "each beat must be audible: {loud_frames}");
        assert!(peak_bass > 0.3, "a 110 Hz pulse must show in the bass band: {peak_bass}");
    }

    #[test]
    fn identical_input_gives_identical_frames() {
        assert_eq!(settle(Signal::Sweep, 50), settle(Signal::Sweep, 50));
    }

    #[test]
    fn non_finite_samples_do_not_poison_later_frames() {
        let mut analyzer = Analyzer::new(RATE);
        let mut bad = vec![0.1_f32; FFT_SIZE];
        bad[10] = f32::NAN;
        bad[20] = f32::INFINITY;
        analyzer.analyse(0.0, &bad);
        let good = vec![0.0_f32; FFT_SIZE];
        let frame = analyzer.analyse(0.1, &good);
        assert!(frame.bass.is_finite() && frame.mid.is_finite() && frame.high.is_finite());
        assert!(frame.bins.iter().all(|b| b.is_finite()));
        assert!(frame.rms.is_finite());
    }

    #[test]
    fn values_stay_in_unit_range_at_full_scale() {
        let mut analyzer = Analyzer::new(RATE);
        let loud: Vec<f32> = (0..FFT_SIZE).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        for _ in 0..20 {
            let frame = analyzer.analyse(0.0, &loud);
            for v in [frame.bass, frame.mid, frame.high, frame.rms].into_iter().chain(frame.bins.iter().copied()) {
                assert!((0.0..=1.0).contains(&v), "{v} out of range");
            }
        }
    }

    #[test]
    fn band_averaging_matches_the_javascript_test_cases() {
        // test/analysis.test.mjs: 800 Hz / 8-point FFT => 100 Hz bins; 100..200 Hz covers bins 1..=2.
        // Our FFT_SIZE differs, so reproduce the same arithmetic with explicit bin spacing.
        let mut bins = vec![0.0_f32; BIN_COUNT];
        bins[1] = 1.0;
        bins[2] = 1.0;
        let sample_rate = (100 * FFT_SIZE) as u32; // 100 Hz per bin
        assert_eq!(average_band(&bins, sample_rate, 100.0, 200.0), 1.0);
        assert_eq!(average_band(&[], RATE, 30.0, 200.0), 0.0);
        assert_eq!(average_band(&[1.0], RATE, 30_000.0, 40_000.0), 0.0);
    }
}
