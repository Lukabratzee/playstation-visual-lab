//! Live OS audio capture behind [`psvl_audio_core::AudioSource`].
//!
//! * On **Windows**, `LiveKind::SystemLoopback` opens the default WASAPI output
//!   device as an input loopback stream (captures Spotify/YouTube/desktop audio
//!   with zero virtual drivers).
//! * On **macOS**, `LiveKind::DefaultInput` captures the default Core Audio
//!   input device (microphone, line-in, or virtual loopback such as BlackHole).
//!   (Zero-driver macOS system-audio process tap lives in `spikes/macos-audio-tap/`
//!   and can be wired in once macOS System Audio Recording consent is verified.)
//!
//! Capture is strictly analysis-only: samples are written into a bounded ring
//! buffer and never played back to speakers.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use psvl_audio_core::AudioSource;

const RING_CAPACITY: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveKind {
    /// Windows WASAPI loopback; falls back to default input on macOS/Linux.
    SystemOrDefault,
    /// Explicit default input device (mic / line-in / virtual cable).
    DefaultInput,
}

struct RingBuffer {
    data: Vec<f32>,
    write_pos: usize,
}

impl RingBuffer {
    fn new(capacity: usize) -> Self {
        Self { data: vec![0.0; capacity], write_pos: 0 }
    }

    fn push_mono(&mut self, sample: f32) {
        let len = self.data.len();
        self.data[self.write_pos] = if sample.is_finite() { sample } else { 0.0 };
        self.write_pos = (self.write_pos + 1) % len;
    }

    fn copy_latest(&self, out: &mut [f32]) {
        let len = self.data.len();
        let n = out.len().min(len);
        out.fill(0.0);
        let start = (self.write_pos + len - n) % len;
        let dst_offset = out.len() - n;
        for i in 0..n {
            out[dst_offset + i] = self.data[(start + i) % len];
        }
    }
}

pub struct LiveAudioSource {
    _stream: cpal::Stream,
    ring: Arc<Mutex<RingBuffer>>,
    sample_rate: u32,
    name: String,
}

impl LiveAudioSource {
    pub fn start(kind: LiveKind) -> Result<Self, String> {
        let host = cpal::default_host();

        #[cfg(target_os = "windows")]
        let (device, label_prefix) = match kind {
            LiveKind::SystemOrDefault => match host.default_output_device() {
                Some(dev) => (dev, "System audio (WASAPI)"),
                None => {
                    let dev = host.default_input_device().ok_or_else(|| "no audio capture device found".to_owned())?;
                    (dev, "Audio input")
                }
            },
            LiveKind::DefaultInput => {
                let dev = host.default_input_device().ok_or_else(|| "no audio input device found".to_owned())?;
                (dev, "Audio input")
            }
        };

        #[cfg(not(target_os = "windows"))]
        let (device, label_prefix) = {
            let _ = kind;
            let dev = host.default_input_device().ok_or_else(|| "no audio input device found".to_owned())?;
            (dev, "Audio input")
        };

        let dev_name = device.name().unwrap_or_else(|_| "unknown".to_owned());

        #[cfg(target_os = "windows")]
        let supported = if kind == LiveKind::SystemOrDefault {
            device
                .default_output_config()
                .or_else(|_| device.default_input_config())
                .map_err(|e| format!("failed to query audio config: {e}"))?
        } else {
            device.default_input_config().map_err(|e| format!("failed to query input config: {e}"))?
        };

        #[cfg(not(target_os = "windows"))]
        let supported = device.default_input_config().map_err(|e| format!("failed to query input config: {e}"))?;

        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();

        let ring = Arc::new(Mutex::new(RingBuffer::new(RING_CAPACITY)));
        let ring_cb = Arc::clone(&ring);

        let err_fn = |err| eprintln!("psvl: live audio stream error: {err}");

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            let mono = frame.iter().copied().sum::<f32>() / channels.max(1) as f32;
                            rb.push_mono(mono);
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            let mono =
                                frame.iter().map(|&s| f32::from(s) / 32768.0).sum::<f32>() / channels.max(1) as f32;
                            rb.push_mono(mono);
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            let mono = frame.iter().map(|&s| (f32::from(s) - 32768.0) / 32768.0).sum::<f32>()
                                / channels.max(1) as f32;
                            rb.push_mono(mono);
                        }
                    }
                },
                err_fn,
                None,
            ),
            other => return Err(format!("unsupported audio sample format: {other:?}")),
        }
        .map_err(|e| format!("failed to open audio capture stream: {e}"))?;

        stream.play().map_err(|e| format!("failed to start audio capture stream: {e}"))?;

        Ok(Self { _stream: stream, ring, sample_rate, name: format!("{label_prefix}: {dev_name}") })
    }
}

impl AudioSource for LiveAudioSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn fill_window(&mut self, _time: f64, out: &mut [f32]) {
        if let Ok(rb) = self.ring.lock() {
            rb.copy_latest(out);
        } else {
            out.fill(0.0);
        }
    }
}
