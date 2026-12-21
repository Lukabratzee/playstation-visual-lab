//! Living-room TV audio & Now Playing router:
//! 1. Zero-config LAN Sync (`UDP :5053` / multicast `239.80.83.86:5053`),
//! 2. Android PCM ring buffer (`AudioPlaybackCapture` or USB / TV `AudioRecord` microphone),
//! 3. Android `MediaSessionManager` / `NotificationListenerService` metadata + cover art,
//! 4. Musical rhythmic groove fallback when a DRM-protected TV music app is actively playing.

use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use psvl_audio_core::{Analyzer, AudioSource, Signal, SyntheticSource};
use psvl_core::SpectrumFrame;
use psvl_core::lan_packet::{
    ART_CHUNK_BYTES, ART_CHUNK_COUNT, ART_TILE_DIM, LAN_MULTICAST_IPV4, LAN_SYNC_PORT, LanArtChunk, LanDatagram,
    decode_datagram, fnv1a_64,
};
use psvl_core::plex::{self, PlexServer};

pub const TV_SAMPLE_RATE: u32 = 48_000;
const PCM_RING_CAPACITY: usize = 16_384;
const STALE_LAN_TIMEOUT: Duration = Duration::from_millis(750);
const STALE_PCM_TIMEOUT: Duration = Duration::from_millis(550);
/// Ambient noise gate for USB / TV mic in `Auto` mode (~-54 dBFS) so quiet rooms settle cleanly to zero.
const MIC_NOISE_FLOOR_RMS: f32 = 0.0020;

/// Selectable TV audio input mode (switchable via Sony Bravia remote OSD or Red colour key).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TvInputMode {
    /// Priority: LAN Sync (:5053) -> Active PCM (USB/TV Mic) -> TV MediaSession groove -> Idle.
    #[default]
    Auto,
    /// Listen exclusively for desktop / Mac Mini / Raspberry Pi LAN packets on UDP `:5053`.
    LanSync,
    /// Request Android 10+ `AudioPlaybackCapture` (`MediaProjection`) + TV `MediaSession`.
    TvInternal,
    /// Capture room audio from a rear-port USB mini-microphone or built-in Bravia microphone.
    UsbOrTvMic,
    /// Built-in 75 BPM pulse + sweep demo signal for testing visualisers without external audio.
    DemoGroove,
}

impl TvInputMode {
    pub const ALL: [Self; 5] = [Self::Auto, Self::LanSync, Self::TvInternal, Self::UsbOrTvMic, Self::DemoGroove];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (LAN + TV + Mic)",
            Self::LanSync => "LAN Sync (UDP :5053)",
            Self::TvInternal => "TV Internal Audio",
            Self::UsbOrTvMic => "USB / TV Microphone",
            Self::DemoGroove => "Demo Synth Beat",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::LanSync => "lan",
            Self::TvInternal => "tv-internal",
            Self::UsbOrTvMic => "mic",
            Self::DemoGroove => "demo",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "lan" | "lan-sync" => Some(Self::LanSync),
            "tv" | "tv-internal" | "internal" => Some(Self::TvInternal),
            "mic" | "microphone" | "usb-mic" => Some(Self::UsbOrTvMic),
            "demo" => Some(Self::DemoGroove),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// Capture state requested from the Java host:
    /// `0` = stop local Android capture,
    /// `1` = open `AudioRecord` (preferring USB mic, no MediaProjection dialog),
    /// `2` = open Android 10+ `AudioPlaybackCapture` (`MediaProjection`).
    pub fn requested_java_capture_mode(self) -> i32 {
        match self {
            Self::LanSync | Self::DemoGroove => 0,
            Self::Auto | Self::UsbOrTvMic => 1,
            Self::TvInternal => 2,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub struct ArtworkTile {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct TvNowPlayingTrack {
    pub source_app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub track_count: Option<u32>,
    pub codec: Option<String>,
    pub duration_secs: Option<f64>,
    pub position_secs: Option<f64>,
    pub sampled_at: Instant,
    pub is_playing: bool,
    pub track_key: String,
    pub artwork: Option<Arc<ArtworkTile>>,
}

impl TvNowPlayingTrack {
    pub fn live_position_secs(&self, now: Instant) -> Option<f64> {
        let base = self.position_secs?;
        let pos =
            if self.is_playing { base + now.saturating_duration_since(self.sampled_at).as_secs_f64() } else { base };
        Some(match self.duration_secs {
            Some(dur) if dur > 0.5 => pos.clamp(0.0, dur),
            _ => pos.max(0.0),
        })
    }
}

struct SharedPcmInner {
    ring: VecDeque<f32>,
    sample_rate: u32,
    device_label: String,
    last_push: Option<Instant>,
    recent_rms: f32,
}

/// Thread-safe PCM ring buffer written by Android's Java audio capture thread and read at 60 Hz.
#[derive(Clone)]
pub struct SharedPcmBuffer {
    inner: Arc<Mutex<SharedPcmInner>>,
}

impl Default for SharedPcmBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedPcmBuffer {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SharedPcmInner {
                ring: VecDeque::with_capacity(PCM_RING_CAPACITY),
                sample_rate: TV_SAMPLE_RATE,
                device_label: "Standby".to_owned(),
                last_push: None,
                recent_rms: 0.0,
            })),
        }
    }

    pub fn push_samples(&self, samples: &[f32], sample_rate: u32, label: Option<&str>) {
        if samples.is_empty() {
            return;
        }
        let mut sum_sq = 0.0_f64;
        for &s in samples {
            let v = f64::from(s);
            sum_sq += v * v;
        }
        let chunk_rms = (sum_sq / samples.len() as f64).sqrt() as f32;

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if sample_rate >= 8_000 {
            guard.sample_rate = sample_rate;
        }
        if let Some(l) = label.filter(|s| !s.trim().is_empty())
            && guard.device_label != l
        {
            guard.device_label = l.to_owned();
        }
        let drop_count = (guard.ring.len() + samples.len()).saturating_sub(PCM_RING_CAPACITY);
        if drop_count > 0 {
            guard.ring.drain(..drop_count);
        }
        guard.ring.extend(samples.iter().copied());
        guard.recent_rms = 0.65 * guard.recent_rms + 0.35 * chunk_rms;
        guard.last_push = Some(Instant::now());
    }

    pub fn set_device_label(&self, label: &str) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.device_label = label.to_owned();
    }

    pub fn status_snapshot(&self) -> (bool, f32, u32, String) {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = guard.last_push.is_some_and(|t| t.elapsed() <= STALE_PCM_TIMEOUT);
        (fresh, if fresh { guard.recent_rms } else { 0.0 }, guard.sample_rate, guard.device_label.clone())
    }
}

struct PcmAudioSource {
    shared: SharedPcmBuffer,
    gain: f32,
    sample_rate: u32,
}

impl AudioSource for PcmAudioSource {
    fn name(&self) -> &str {
        "Android PCM Capture"
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn fill_window(&mut self, _time: f64, out: &mut [f32]) {
        let guard = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = guard.last_push.is_some_and(|t| t.elapsed() <= STALE_PCM_TIMEOUT);
        if !fresh || guard.ring.is_empty() {
            out.fill(0.0);
            return;
        }
        let avail = guard.ring.len();
        let want = out.len();
        let gain = self.gain;
        if avail >= want {
            let start = avail - want;
            for (dst, &src) in out.iter_mut().zip(guard.ring.iter().skip(start)) {
                *dst = (src * gain).clamp(-1.0, 1.0);
            }
        } else {
            let pad = want - avail;
            out[..pad].fill(0.0);
            for (dst, &src) in out[pad..].iter_mut().zip(guard.ring.iter()) {
                *dst = (src * gain).clamp(-1.0, 1.0);
            }
        }
    }
}

struct PartialArt {
    art_hash: u64,
    received_mask: u16,
    rgba: Vec<u8>,
}

struct TvLanReceiver {
    socket: UdpSocket,
    last_seq: u64,
    last_received: Option<Instant>,
    sender_ip: String,
    latest_spectrum: SpectrumFrame,
    latest_track: Option<TvNowPlayingTrack>,
    assembled_art: Option<(u64, Arc<ArtworkTile>)>,
    partial_art: Option<PartialArt>,
}

impl TvLanReceiver {
    fn bind(port: u16) -> Option<Self> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).ok()?;
        let _ = socket.set_nonblocking(true);
        let mcast_ip =
            Ipv4Addr::new(LAN_MULTICAST_IPV4[0], LAN_MULTICAST_IPV4[1], LAN_MULTICAST_IPV4[2], LAN_MULTICAST_IPV4[3]);
        let _ = socket.join_multicast_v4(&mcast_ip, &Ipv4Addr::UNSPECIFIED);
        Some(Self {
            socket,
            last_seq: 0,
            last_received: None,
            sender_ip: String::new(),
            latest_spectrum: SpectrumFrame::silent(0.0),
            latest_track: None,
            assembled_art: None,
            partial_art: None,
        })
    }

    fn poll(&mut self, clock_time: f64) -> Option<(SpectrumFrame, Option<TvNowPlayingTrack>, String)> {
        let mut buf = [0u8; 1500];
        while let Ok((len, src_addr)) = self.socket.recv_from(&mut buf) {
            let Some(dgram) = decode_datagram(&buf[..len]) else { continue };
            match dgram {
                LanDatagram::Art(chunk) => self.ingest_art_chunk(&chunk),
                LanDatagram::Frame(pkt) => {
                    if self.last_received.is_none()
                        || pkt.seq > self.last_seq
                        || self.last_seq.saturating_sub(pkt.seq) > 120
                    {
                        self.last_seq = pkt.seq;
                        let now = Instant::now();
                        self.last_received = Some(now);
                        self.sender_ip = src_addr.ip().to_string();
                        self.latest_spectrum = pkt.spectrum;
                        self.latest_track = pkt.track.map(|tr| {
                            let art = if tr.art_hash != 0 {
                                self.assembled_art
                                    .as_ref()
                                    .filter(|(h, _)| *h == tr.art_hash)
                                    .map(|(_, img)| Arc::clone(img))
                            } else {
                                None
                            };
                            let track_key = format!("lan|{}|{}|{}|{}", tr.source_app, tr.title, tr.artist, tr.album);
                            TvNowPlayingTrack {
                                source_app: tr.source_app,
                                title: tr.title,
                                artist: tr.artist,
                                album: tr.album,
                                track_number: tr.track_number,
                                track_count: tr.track_count,
                                codec: Some(tr.codec),
                                duration_secs: tr.duration_secs,
                                position_secs: tr.position_secs,
                                sampled_at: now,
                                is_playing: tr.is_playing,
                                track_key,
                                artwork: art,
                            }
                        });
                    }
                }
            }
        }

        let last = self.last_received?;
        if last.elapsed() > STALE_LAN_TIMEOUT {
            return None;
        }
        let mut spec = self.latest_spectrum.clone();
        spec.timestamp = clock_time;
        Some((spec, self.latest_track.clone(), format!("LAN Sync ({})", self.sender_ip)))
    }

    fn ingest_art_chunk(&mut self, chunk: &LanArtChunk) {
        if chunk.art_hash == 0 || usize::from(chunk.chunk_index) >= ART_CHUNK_COUNT {
            return;
        }
        if self.assembled_art.as_ref().is_some_and(|(h, _)| *h == chunk.art_hash) {
            return;
        }
        let partial = match &mut self.partial_art {
            Some(p) if p.art_hash == chunk.art_hash => p,
            _ => {
                self.partial_art = Some(PartialArt {
                    art_hash: chunk.art_hash,
                    received_mask: 0,
                    rgba: vec![0u8; ART_CHUNK_COUNT * ART_CHUNK_BYTES],
                });
                self.partial_art.as_mut().expect("just initialised")
            }
        };
        let idx = usize::from(chunk.chunk_index);
        let offset = idx * ART_CHUNK_BYTES;
        partial.rgba[offset..offset + ART_CHUNK_BYTES].copy_from_slice(&chunk.rgba_slice);
        partial.received_mask |= 1u16 << idx;
        if partial.received_mask == u16::MAX {
            let art = Arc::new(ArtworkTile {
                width: ART_TILE_DIM,
                height: ART_TILE_DIM,
                rgba: std::mem::take(&mut partial.rgba),
            });
            self.assembled_art = Some((chunk.art_hash, Arc::clone(&art)));
            self.partial_art = None;
            if let Some(ref mut tr) = self.latest_track {
                tr.artwork = Some(art);
            }
        }
    }
}

/// Background Plex LAN `/status/sessions` config shared with the polling worker thread.
#[derive(Clone, Default)]
struct PlexConfigSlot {
    token: String,
    servers_csv: String,
}

/// Unified audio + Now Playing coordinator for the TV runtime.
pub struct TvAudioRouter {
    pub shared_pcm: SharedPcmBuffer,
    pub tv_media_track: Arc<Mutex<Option<TvNowPlayingTrack>>>,
    pub plex_track: Arc<Mutex<Option<TvNowPlayingTrack>>>,
    plex_config: Arc<Mutex<PlexConfigSlot>>,
    plex_thread_started: bool,
    lan: Option<TvLanReceiver>,
    pcm_analyzer: Analyzer,
    pcm_rate: u32,
    demo_analyzer: Analyzer,
    demo_pulse: SyntheticSource,
    demo_sweep: SyntheticSource,
}

impl Default for TvAudioRouter {
    fn default() -> Self {
        Self::new(true)
    }
}

impl TvAudioRouter {
    pub fn new(bind_lan_udp: bool) -> Self {
        Self {
            shared_pcm: SharedPcmBuffer::new(),
            tv_media_track: Arc::new(Mutex::new(None)),
            plex_track: Arc::new(Mutex::new(None)),
            plex_config: Arc::new(Mutex::new(PlexConfigSlot::default())),
            plex_thread_started: false,
            lan: if bind_lan_udp { TvLanReceiver::bind(LAN_SYNC_PORT) } else { None },
            pcm_analyzer: Analyzer::new(TV_SAMPLE_RATE),
            pcm_rate: TV_SAMPLE_RATE,
            demo_analyzer: Analyzer::new(TV_SAMPLE_RATE),
            demo_pulse: SyntheticSource::new(Signal::Pulse75Bpm, TV_SAMPLE_RATE),
            demo_sweep: SyntheticSource::new(Signal::Sweep, TV_SAMPLE_RATE),
        }
    }

    /// Configure and start the background LAN Plex `/status/sessions` watcher thread.
    pub fn configure_plex(&mut self, token: &str, servers_csv: &str) {
        let token = token.trim().to_owned();
        let servers_csv = servers_csv.trim().to_owned();
        {
            let mut cfg = self.plex_config.lock().unwrap_or_else(|e| e.into_inner());
            cfg.token = token.clone();
            cfg.servers_csv = servers_csv;
        }
        if token.is_empty() {
            *self.plex_track.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return;
        }
        if self.plex_thread_started {
            return;
        }
        self.plex_thread_started = true;
        let cfg_arc = Arc::clone(&self.plex_config);
        let track_arc = Arc::clone(&self.plex_track);
        let _ = std::thread::Builder::new().name("psvl-tv-plex".into()).spawn(move || {
            run_plex_watcher(cfg_arc, track_arc);
        });
    }

    pub fn rebind_lan_if_needed(&mut self) {
        if self.lan.is_none() {
            self.lan = TvLanReceiver::bind(LAN_SYNC_PORT);
        }
    }

    pub fn reset_analyzers(&mut self) {
        self.pcm_analyzer.reset();
        self.demo_analyzer.reset();
    }

    /// Sample the active spectrum, Now Playing track, and human-readable status badge for this frame.
    pub fn poll(
        &mut self,
        mode: TvInputMode,
        clock_time: f64,
        sensitivity: f32,
    ) -> (SpectrumFrame, Option<TvNowPlayingTrack>, String) {
        let local_tv_track = self.tv_media_track.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let plex_lan_track = self.plex_track.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let merged_track = match (local_tv_track, plex_lan_track) {
            (Some(local), _) if local.is_playing => Some(local),
            (_, Some(plex)) if plex.is_playing => Some(plex),
            (Some(local), _) => Some(local),
            (None, plex) => plex,
        };
        let lan_sample = self.lan.as_mut().and_then(|l| l.poll(clock_time));

        match mode {
            TvInputMode::LanSync => {
                if let Some((spec, lan_tr, label)) = lan_sample {
                    (spec, lan_tr.or(merged_track), label)
                } else {
                    (SpectrumFrame::silent(clock_time), merged_track, "LAN Sync (:5053 · waiting for sender)".into())
                }
            }
            TvInputMode::DemoGroove => {
                let spec = self.sample_demo(clock_time);
                (spec, merged_track, "Demo Synth Beat (75 BPM + Sweep)".into())
            }
            TvInputMode::UsbOrTvMic => {
                let (spec, active, dev_label) = self.sample_pcm(clock_time, sensitivity);
                let status = if active { format!("Mic: {dev_label}") } else { format!("Mic ({dev_label} · quiet)") };
                (spec, merged_track, status)
            }
            TvInputMode::TvInternal => {
                let (spec, active, dev_label) = self.sample_pcm(clock_time, sensitivity);
                if active {
                    return (spec, merged_track, format!("TV Internal ({dev_label})"));
                }
                if let Some(ref tr) = merged_track
                    && tr.is_playing
                {
                    let groove = synth_groove_spectrum(clock_time, fnv1a_64(tr.track_key.as_bytes()));
                    let status = format!("{} · Beat Sync", tr.source_app);
                    return (groove, merged_track, status);
                }
                (SpectrumFrame::silent(clock_time), merged_track, format!("TV Internal ({dev_label})"))
            }
            TvInputMode::Auto => {
                // 1. Live 60 Hz LAN broadcast from Mac Mini / MacBook / Windows PC / Raspberry Pi.
                if let Some((spec, lan_tr, label)) = lan_sample {
                    return (spec, lan_tr.or(merged_track), label);
                }
                // 2. Active USB or TV microphone pickup above ambient room floor (paired with Plex LAN or TV track!).
                let (pcm_spec, pcm_fresh, dev_label) = self.sample_pcm(clock_time, sensitivity);
                if pcm_fresh && pcm_spec.rms >= MIC_NOISE_FLOOR_RMS {
                    let status = match merged_track.as_ref().filter(|t| t.is_playing) {
                        Some(tr) => format!("{} · {dev_label}", tr.source_app),
                        None => format!("Auto · {dev_label}"),
                    };
                    return (pcm_spec, merged_track, status);
                }
                // 3. Active Network Plex or TV MediaSession (Beat Sync fallback when room is quiet / DRM).
                if let Some(ref tr) = merged_track
                    && tr.is_playing
                {
                    let groove = synth_groove_spectrum(clock_time, fnv1a_64(tr.track_key.as_bytes()));
                    let status = format!("Auto · {} (Beat Sync)", tr.source_app);
                    return (groove, merged_track, status);
                }
                // 4. Serene idle state (zero noise floor).
                let status = if self.lan.is_some() {
                    format!("Auto (LAN :5053 / {dev_label})")
                } else {
                    format!("Auto ({dev_label})")
                };
                (SpectrumFrame::silent(clock_time), merged_track, status)
            }
        }
    }

    fn sample_pcm(&mut self, clock_time: f64, sensitivity: f32) -> (SpectrumFrame, bool, String) {
        let (fresh, raw_rms, rate, label) = self.shared_pcm.status_snapshot();
        if rate != self.pcm_rate && rate >= 8_000 {
            self.pcm_rate = rate;
            self.pcm_analyzer = Analyzer::new(rate);
        }
        if !fresh || raw_rms < 1.0e-5 {
            return (SpectrumFrame::silent(clock_time), false, label);
        }
        let mut src = PcmAudioSource {
            shared: self.shared_pcm.clone(),
            gain: sensitivity.clamp(0.2, 3.0),
            sample_rate: self.pcm_rate,
        };
        let frame = self.pcm_analyzer.analyse_source(&mut src, clock_time).clone();
        let active = !frame.silent;
        (frame, active, label)
    }

    fn sample_demo(&mut self, clock_time: f64) -> SpectrumFrame {
        // Alternate smoothly between 75 BPM pulse and sweep characteristics so both bars and oscilloscope shine.
        if (clock_time as u64 / 16).is_multiple_of(2) {
            self.demo_analyzer.analyse_source(&mut self.demo_pulse, clock_time).clone()
        } else {
            self.demo_analyzer.analyse_source(&mut self.demo_sweep, clock_time).clone()
        }
    }
}

fn run_plex_watcher(cfg_arc: Arc<Mutex<PlexConfigSlot>>, track_arc: Arc<Mutex<Option<TvNowPlayingTrack>>>) {
    let mut cached_servers: Vec<PlexServer> = Vec::new();
    let mut last_discovery: Option<Instant> = None;
    let mut cached_art: Option<(String, Arc<ArtworkTile>)> = None;

    loop {
        let cfg = cfg_arc.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if cfg.token.is_empty() {
            *track_arc.lock().unwrap_or_else(|e| e.into_inner()) = None;
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }

        // Refresh GDM LAN discovery every 60s (and merge any explicitly configured server IPs).
        if last_discovery.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) || cached_servers.is_empty() {
            let mut list: Vec<PlexServer> =
                cfg.servers_csv.split(',').filter_map(PlexServer::parse_host_port).collect();
            for discovered in plex::discover_lan_servers(Duration::from_millis(900)) {
                if !list.iter().any(|s| s.host == discovered.host && s.port == discovered.port) {
                    list.push(discovered);
                }
            }
            cached_servers = list;
            last_discovery = Some(Instant::now());
        }

        let mut best: Option<(PlexServer, plex::PlexTrack)> = None;
        for srv in &cached_servers {
            if let Some(tr) = plex::fetch_active_track(srv, &cfg.token) {
                let playing = tr.is_playing;
                if playing {
                    best = Some((srv.clone(), tr));
                    break;
                }
                if best.is_none() {
                    best = Some((srv.clone(), tr));
                }
            }
        }

        let resolved = best.map(|(srv, tr)| {
            let art_key = tr.thumb_path.as_deref().map(|p| format!("{}|{}", srv.addr_string(), p));
            let artwork = match art_key {
                Some(ref key) => {
                    if let Some((ref ck, ref img)) = cached_art
                        && ck == key
                    {
                        Some(Arc::clone(img))
                    } else if let Some(ref thumb) = tr.thumb_path
                        && let Some(bytes) = plex::fetch_artwork_bytes(&srv, &cfg.token, thumb)
                        && let Ok(dyn_img) = image::load_from_memory(&bytes)
                    {
                        let rgba_img = dyn_img.into_rgba8();
                        let (w, h) = rgba_img.dimensions();
                        let tile = Arc::new(ArtworkTile { width: w, height: h, rgba: rgba_img.into_raw() });
                        cached_art = Some((key.clone(), Arc::clone(&tile)));
                        Some(tile)
                    } else {
                        None
                    }
                }
                None => None,
            };

            let track_key =
                format!("plex|{}|{}|{}|{}|{}", tr.server_name, tr.title, tr.artist, tr.album, artwork.is_some());
            TvNowPlayingTrack {
                source_app: tr.player_name,
                title: tr.title,
                artist: tr.artist,
                album: tr.album,
                track_number: tr.track_number,
                track_count: None,
                codec: tr.codec.or_else(|| Some("PLEX".into())),
                duration_secs: tr.duration_ms.map(|ms| ms as f64 / 1000.0),
                position_secs: tr.position_ms.map(|ms| ms as f64 / 1000.0),
                sampled_at: Instant::now(),
                is_playing: tr.is_playing,
                track_key,
                artwork,
            }
        });

        *track_arc.lock().unwrap_or_else(|e| e.into_inner()) = resolved;
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Smooth C¹-continuous attack/decay envelope on `phase.fract()` (zero hard step discontinuity!).
fn smooth_pulse(phase: f64, attack: f64, decay: f64) -> f32 {
    let p = phase.rem_euclid(1.0);
    if p < attack {
        let u = p / attack;
        (0.5 - 0.5 * (std::f64::consts::PI * u).cos()) as f32
    } else if p < attack + decay {
        let u = (p - attack) / decay;
        (0.5 + 0.5 * (std::f64::consts::PI * u).cos()) as f32
    } else {
        0.0
    }
}

/// Musical rhythmic groove synthesiser used ONLY when Android `MediaSession` or LAN Plex reports
/// an actively playing track without raw PCM capture.
pub fn synth_groove_spectrum(time: f64, track_seed: u64) -> SpectrumFrame {
    let t = time.max(0.0);
    let bpm = 92.0 + ((track_seed % 23) as f64);
    let beat = t * (bpm / 60.0);
    let seed_phase = (track_seed % 997) as f64 * 0.013;

    let phrase_a = (0.55 + 0.45 * (t * 0.29 + seed_phase).sin()) as f32;
    let phrase_b = (0.50 + 0.50 * (t * 0.19 + seed_phase * 1.7 + 1.2).sin()) as f32;
    let phrase_c = (0.50 + 0.50 * (t * 0.43 + seed_phase * 2.3 + 2.4).sin()) as f32;

    let kick_env = smooth_pulse(beat * 0.5, 0.14, 0.42) * (0.45 + 0.55 * phrase_a);
    let snare_env = smooth_pulse(beat * 0.5 + 0.5, 0.12, 0.34) * (0.35 + 0.65 * phrase_b);
    let hat_env = smooth_pulse(beat + 0.25, 0.16, 0.32) * (0.30 + 0.70 * phrase_c);
    let bar_swell = (0.38 + 0.62 * (0.5 + 0.5 * (TAU * beat / 12.0 + seed_phase).sin())) as f32;

    let mut bands = [0.0_f32; 16];
    for (i, b) in bands.iter_mut().enumerate() {
        let fi = i as f32 / 15.0;
        let low_w = (1.0 - fi * 1.45).max(0.0);
        let mid_w = (1.0 - ((fi - 0.45).abs() * 2.4)).max(0.0);
        let high_w = ((fi - 0.50) * 2.0).max(0.0);
        let drift_1 = (0.5 + 0.5 * (t * (0.85 + i as f64 * 0.19) + seed_phase + i as f64 * 0.7).sin()) as f32;
        let drift_2 = (0.5 + 0.5 * (t * (1.45 + i as f64 * 0.27) - seed_phase * 1.3 + i as f64 * 1.3).sin()) as f32;
        let harmonic = 0.55 * drift_1 + 0.45 * drift_2;
        *b = (low_w * (0.22 + 0.48 * kick_env + 0.18 * bar_swell * drift_1)
            + mid_w * (0.18 + 0.34 * bar_swell * harmonic + 0.24 * snare_env * drift_2)
            + high_w * (0.10 + 0.36 * hat_env * harmonic + 0.18 * phrase_c * drift_1))
            .clamp(0.0, 1.0);
    }

    let mut waveform = [0.0_f32; 64];
    for (i, s) in waveform.iter_mut().enumerate() {
        let p = i as f64 / 64.0;
        let bass_wave = (TAU * (2.0 * p + t * 1.15)).sin() as f32 * (0.24 + 0.32 * kick_env + 0.14 * bar_swell);
        let mid_wave = (TAU * (4.0 * p - t * 1.75 + seed_phase)).sin() as f32 * (0.16 * bar_swell + 0.12 * snare_env);
        let overtone = (TAU * (7.0 * p + t * 2.35)).sin() as f32 * (0.10 * hat_env + 0.08 * phrase_c);
        *s = (bass_wave + mid_wave + overtone).clamp(-1.0, 1.0);
    }

    let bass = ((bands[0] + bands[1] + bands[2]) / 3.0).clamp(0.0, 1.0);
    let mid = ((bands[4] + bands[6] + bands[8] + bands[10]) / 4.0).clamp(0.0, 1.0);
    let high = ((bands[12] + bands[13] + bands[14] + bands[15]) / 4.0).clamp(0.0, 1.0);
    let rms = (0.14 + 0.26 * bass + 0.18 * mid + 0.10 * high).clamp(0.0, 1.0);

    SpectrumFrame { timestamp: time, bins: Vec::new(), bands, waveform, bass, mid, high, rms, silent: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_mode_roundtrips_and_cycles() {
        let mut m = TvInputMode::Auto;
        for _ in 0..TvInputMode::ALL.len() {
            assert_eq!(TvInputMode::from_slug(m.slug()), Some(m));
            m = m.next();
        }
        assert_eq!(m, TvInputMode::Auto);
        assert_eq!(m.prev().next(), TvInputMode::Auto);
    }

    #[test]
    fn pcm_ring_analyses_non_silent_sine_wave() {
        let mut router = TvAudioRouter::new(false);
        let samples: Vec<f32> = (0..4096).map(|i| 0.45 * (TAU * 220.0 * (i as f64 / 48_000.0)).sin() as f32).collect();
        router.shared_pcm.push_samples(&samples, 48_000, Some("USB Mini Mic"));

        let (spec, _, label) = router.poll(TvInputMode::UsbOrTvMic, 1.0, 1.0);
        assert!(!spec.silent);
        assert!(spec.rms > 0.05);
        assert!(label.contains("USB Mini Mic"));
    }

    #[test]
    fn auto_mode_uses_beat_sync_when_drm_tv_app_is_playing() {
        let mut router = TvAudioRouter::new(false);
        *router.tv_media_track.lock().expect("lock") = Some(TvNowPlayingTrack {
            source_app: "Spotify".into(),
            title: "Dark & Long".into(),
            artist: "Underworld".into(),
            album: "dubnobasswithmyheadman".into(),
            track_number: Some(1),
            track_count: Some(9),
            codec: Some("VORBIS".into()),
            duration_secs: Some(455.0),
            position_secs: Some(42.0),
            sampled_at: Instant::now(),
            is_playing: true,
            track_key: "spotify|dark".into(),
            artwork: None,
        });

        let (spec, tr, status) = router.poll(TvInputMode::Auto, 2.25, 1.0);
        assert!(!spec.silent);
        assert!(spec.bass > 0.05);
        assert_eq!(tr.expect("track").title, "Dark & Long");
        assert!(status.contains("Spotify"));
    }
}
