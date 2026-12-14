//! Live OS audio capture behind [`psvl_audio_core::AudioSource`].
//!
//! Strictly separates **System Audio** (desktop music playback) from **Microphone**:
//! * `LiveKind::SystemAudio` captures **only** what the computer is playing:
//!   - **macOS 14.2+**: Native Core Audio Global Process Tap (`CATapDescription` +
//!     `AudioHardwareCreateProcessTap` in `macos_tap.m`) — zero drivers required,
//!     unmuted pure digital speaker mixdown, **never** falls back to a microphone.
//!     (On older macOS, checks only for named virtual loopback cables like BlackHole.)
//!   - **Windows**: Default WASAPI output device opened in loopback mode — **never**
//!     falls back to a microphone.
//! * `LiveKind::Microphone` explicitly opens the default input device (mic / line-in).

#[cfg(target_os = "macos")]
use std::ffi::{CStr, c_char, c_void};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use psvl_audio_core::AudioSource;

const RING_CAPACITY: usize = 16_384;
/// When an OS loopback stream stops firing callbacks because no audio is playing,
/// treat the window as silent after 90 ms instead of replaying stale ring samples.
const STALE_CALLBACK_TIMEOUT: Duration = Duration::from_millis(90);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveKind {
    /// System / desktop music playback ONLY (never opens a physical microphone).
    SystemAudio,
    /// Explicit microphone / line-in input device.
    Microphone,
}

struct RingBuffer {
    data: Vec<f32>,
    write_pos: usize,
    last_push: Option<Instant>,
}

impl RingBuffer {
    fn new(capacity: usize) -> Self {
        Self { data: vec![0.0; capacity], write_pos: 0, last_push: None }
    }

    #[cfg(target_os = "macos")]
    fn push_slice(&mut self, samples: &[f32]) {
        let len = self.data.len();
        for &s in samples {
            self.data[self.write_pos] = if s.is_finite() { s } else { 0.0 };
            self.write_pos = (self.write_pos + 1) % len;
        }
        if !samples.is_empty() {
            self.last_push = Some(Instant::now());
        }
    }

    fn push_mono(&mut self, sample: f32) {
        let len = self.data.len();
        self.data[self.write_pos] = if sample.is_finite() { sample } else { 0.0 };
        self.write_pos = (self.write_pos + 1) % len;
        self.last_push = Some(Instant::now());
    }

    fn copy_latest(&self, out: &mut [f32]) {
        out.fill(0.0);
        let Some(last) = self.last_push else { return };
        if last.elapsed() > STALE_CALLBACK_TIMEOUT {
            return;
        }
        let len = self.data.len();
        let n = out.len().min(len);
        let start = (self.write_pos + len - n) % len;
        let dst_offset = out.len() - n;
        for i in 0..n {
            out[dst_offset + i] = self.data[(start + i) % len];
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_tap_ffi {
    use super::*;

    #[repr(C)]
    pub struct PsvlMacTap {
        _private: [u8; 0],
    }

    pub type TapSamplesCb = unsafe extern "C" fn(user_ctx: *mut c_void, mono: *const f32, count: u32);

    unsafe extern "C" {
        pub fn psvl_macos_tap_start(
            callback: TapSamplesCb,
            user_ctx: *mut c_void,
            out_sample_rate: *mut u32,
            out_name: *mut c_char,
            out_name_cap: u32,
            err_buf: *mut c_char,
            err_cap: u32,
        ) -> *mut PsvlMacTap;

        pub fn psvl_macos_tap_stop(tap: *mut PsvlMacTap);
    }

    pub struct MacSystemTap {
        raw: *mut PsvlMacTap,
        // Kept alive for the C callback for the exact lifetime of `raw`.
        _ctx_ptr: *const Mutex<RingBuffer>,
    }

    // `PsvlMacTap` owns its own serial dispatch queue and is only stopped once in `Drop`.
    unsafe impl Send for MacSystemTap {}

    unsafe extern "C" fn on_tap_samples(user_ctx: *mut c_void, mono: *const f32, count: u32) {
        if user_ctx.is_null() || mono.is_null() || count == 0 {
            return;
        }
        let mutex = unsafe { &*(user_ctx as *const Mutex<RingBuffer>) };
        let slice = unsafe { std::slice::from_raw_parts(mono, count as usize) };
        if let Ok(mut rb) = mutex.try_lock() {
            rb.push_slice(slice);
        }
    }

    impl MacSystemTap {
        pub fn start(ring: Arc<Mutex<RingBuffer>>) -> Result<(Self, u32, String), String> {
            let mut sample_rate: u32 = 48_000;
            let mut name_buf = [0 as c_char; 256];
            let mut err_buf = [0 as c_char; 384];

            let ctx_ptr: *const Mutex<RingBuffer> = Arc::into_raw(ring);
            let raw = unsafe {
                psvl_macos_tap_start(
                    on_tap_samples,
                    ctx_ptr as *mut c_void,
                    &mut sample_rate,
                    name_buf.as_mut_ptr(),
                    name_buf.len() as u32,
                    err_buf.as_mut_ptr(),
                    err_buf.len() as u32,
                )
            };

            if raw.is_null() {
                // Reclaim the Arc reference immediately on failure.
                unsafe {
                    let _ = Arc::from_raw(ctx_ptr);
                }
                let msg = unsafe { CStr::from_ptr(err_buf.as_ptr()) }.to_string_lossy().into_owned();
                return Err(if msg.is_empty() {
                    "failed to create macOS Core Audio system tap".to_owned()
                } else {
                    msg
                });
            }

            let dev_name = unsafe { CStr::from_ptr(name_buf.as_ptr()) }.to_string_lossy().into_owned();
            let label = if dev_name.is_empty() {
                "System Audio (Core Audio Tap)".to_owned()
            } else {
                format!("System Audio: {dev_name}")
            };
            Ok((Self { raw, _ctx_ptr: ctx_ptr }, sample_rate.max(8_000), label))
        }
    }

    impl Drop for MacSystemTap {
        fn drop(&mut self) {
            if !self.raw.is_null() {
                unsafe {
                    psvl_macos_tap_stop(self.raw);
                }
                self.raw = std::ptr::null_mut();
            }
            if !self._ctx_ptr.is_null() {
                unsafe {
                    let _ = Arc::from_raw(self._ctx_ptr);
                }
                self._ctx_ptr = std::ptr::null();
            }
        }
    }
}

/// RAII guard keeping the active OS audio stream alive until `LiveAudioSource` drops.
#[allow(dead_code)]
enum ActiveStream {
    Cpal(cpal::Stream),
    #[cfg(target_os = "macos")]
    MacTap(macos_tap_ffi::MacSystemTap),
}

pub struct LiveAudioSource {
    _stream: ActiveStream,
    ring: Arc<Mutex<RingBuffer>>,
    sample_rate: u32,
    name: String,
}

#[cfg(not(target_os = "windows"))]
fn find_virtual_loopback_device(host: &cpal::Host) -> Option<cpal::Device> {
    let devices = host.input_devices().ok()?;
    for dev in devices {
        let Ok(name) = dev.name() else { continue };
        let lower = name.to_ascii_lowercase();
        if lower.contains("blackhole")
            || lower.contains("loopback")
            || lower.contains("soundflower")
            || lower.contains("vb-cable")
            || lower.contains("monitor of")
        {
            return Some(dev);
        }
    }
    None
}

impl LiveAudioSource {
    pub fn start(kind: LiveKind) -> Result<Self, String> {
        let ring = Arc::new(Mutex::new(RingBuffer::new(RING_CAPACITY)));

        // macOS System Audio: use Core Audio Global Process Tap first; fall back ONLY to a virtual
        // loopback driver (BlackHole / Loopback), NEVER to a physical microphone!
        #[cfg(target_os = "macos")]
        if kind == LiveKind::SystemAudio {
            match macos_tap_ffi::MacSystemTap::start(Arc::clone(&ring)) {
                Ok((tap, sample_rate, name)) => {
                    return Ok(Self { _stream: ActiveStream::MacTap(tap), ring, sample_rate, name });
                }
                Err(tap_err) => {
                    let host = cpal::default_host();
                    if let Some(vdev) = find_virtual_loopback_device(&host) {
                        return Self::start_cpal_device(vdev, false, "System Audio (Loopback)", ring);
                    }
                    return Err(tap_err);
                }
            }
        }

        let host = cpal::default_host();

        #[cfg(target_os = "windows")]
        match kind {
            LiveKind::SystemAudio => {
                // Strictly WASAPI output loopback only — never open a microphone under SystemAudio!
                let dev = host
                    .default_output_device()
                    .ok_or_else(|| "no Windows speaker/output device found for WASAPI loopback".to_owned())?;
                Self::start_cpal_device(dev, true, "System Audio (WASAPI)", ring)
            }
            LiveKind::Microphone => {
                let dev = host.default_input_device().ok_or_else(|| "no microphone / input device found".to_owned())?;
                Self::start_cpal_device(dev, false, "Microphone", ring)
            }
        }

        #[cfg(not(target_os = "windows"))]
        match kind {
            LiveKind::SystemAudio => {
                // Linux / non-macOS Unix: accept only a monitor/loopback source, never a physical mic.
                if let Some(vdev) = find_virtual_loopback_device(&host) {
                    Self::start_cpal_device(vdev, false, "System Audio (Monitor)", ring)
                } else {
                    Err("no system audio monitor device found (select Microphone if you want mic input)".to_owned())
                }
            }
            LiveKind::Microphone => {
                let dev = host.default_input_device().ok_or_else(|| "no microphone / input device found".to_owned())?;
                Self::start_cpal_device(dev, false, "Microphone", ring)
            }
        }
    }

    fn start_cpal_device(
        device: cpal::Device,
        use_output_config: bool,
        label_prefix: &str,
        ring: Arc<Mutex<RingBuffer>>,
    ) -> Result<Self, String> {
        let dev_name = device.name().unwrap_or_else(|_| "unknown".to_owned());
        let supported = if use_output_config {
            device.default_output_config().map_err(|e| format!("failed to query output loopback config: {e}"))?
        } else {
            device.default_input_config().map_err(|e| format!("failed to query microphone config: {e}"))?
        };

        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let ring_cb = Arc::clone(&ring);
        let err_fn = |err| eprintln!("psvl: live audio stream error: {err}");

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            rb.push_mono(mix_channels_f32(frame));
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::F64 => device.build_input_stream(
                &config,
                move |data: &[f64], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            rb.push_mono(mix_channels_iter(frame.iter().map(|&s| s as f32), frame.len()));
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I32 => device.build_input_stream(
                &config,
                move |data: &[i32], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        const INV_I32: f32 = 1.0 / 2_147_483_648.0;
                        for frame in data.chunks(channels.max(1)) {
                            rb.push_mono(mix_channels_iter(frame.iter().map(|&s| s as f32 * INV_I32), frame.len()));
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
                            rb.push_mono(mix_channels_iter(frame.iter().map(|&s| f32::from(s) / 32768.0), frame.len()));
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
                            rb.push_mono(mix_channels_iter(
                                frame.iter().map(|&s| (f32::from(s) - 32768.0) / 32768.0),
                                frame.len(),
                            ));
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I8 => device.build_input_stream(
                &config,
                move |data: &[i8], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            rb.push_mono(mix_channels_iter(frame.iter().map(|&s| f32::from(s) / 128.0), frame.len()));
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U8 => device.build_input_stream(
                &config,
                move |data: &[u8], _| {
                    if let Ok(mut rb) = ring_cb.try_lock() {
                        for frame in data.chunks(channels.max(1)) {
                            rb.push_mono(mix_channels_iter(
                                frame.iter().map(|&s| (f32::from(s) - 128.0) / 128.0),
                                frame.len(),
                            ));
                        }
                    }
                },
                err_fn,
                None,
            ),
            other => return Err(format!("unsupported audio sample format: {other:?}")),
        }
        .map_err(|e| format!("failed to open audio stream: {e}"))?;

        stream.play().map_err(|e| format!("failed to start audio stream: {e}"))?;
        Ok(Self { _stream: ActiveStream::Cpal(stream), ring, sample_rate, name: format!("{label_prefix}: {dev_name}") })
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

/// Mix a multi-channel frame to mono without attenuating 2-channel stereo playback (e.g. MusicBee
/// or VLC) by 4x on 5.1 / 7.1 surround output devices.
#[inline]
fn mix_channels_f32(frame: &[f32]) -> f32 {
    match frame {
        [] => 0.0,
        [m] => *m,
        [l, r] => (*l + *r) * 0.5,
        [l, r, rest @ ..] => {
            let front = (*l + *r) * 0.5;
            let sur = rest.iter().copied().sum::<f32>() / rest.len() as f32;
            (front + sur * 0.707).clamp(-1.0, 1.0)
        }
    }
}

#[inline]
fn mix_channels_iter<I: Iterator<Item = f32>>(mut it: I, len: usize) -> f32 {
    match len {
        0 => 0.0,
        1 => it.next().unwrap_or(0.0),
        2 => (it.next().unwrap_or(0.0) + it.next().unwrap_or(0.0)) * 0.5,
        n => {
            let front = (it.next().unwrap_or(0.0) + it.next().unwrap_or(0.0)) * 0.5;
            let sur = it.sum::<f32>() / (n - 2) as f32;
            (front + sur * 0.707).clamp(-1.0, 1.0)
        }
    }
}
