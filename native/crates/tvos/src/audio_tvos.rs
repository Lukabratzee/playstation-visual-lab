//! Apple TV (tvOS) audio & Now Playing router:
//! 1. Zero-config 60 Hz LAN Sync (`UDP :5053` / multicast `239.80.83.86:5053`),
//! 2. Background LAN Plex Media Server `/status/sessions` watcher (GDM auto-discovery + cover art),
//! 3. Rhythmic Beat Sync when Plex music is actively playing (since tvOS sandboxes audio loopback),
//! 4. Built-in 75 BPM + Sweep Demo mode.

use std::f64::consts::TAU;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use psvl_audio_core::{Analyzer, Signal, SyntheticSource};
use psvl_core::SpectrumFrame;
use psvl_core::lan_packet::{
    ART_CHUNK_BYTES, ART_CHUNK_COUNT, ART_TILE_DIM, LAN_MULTICAST_IPV4, LAN_SYNC_PORT, LanArtChunk, LanDatagram,
    decode_datagram, fnv1a_64,
};
use psvl_core::plex::{self, PlexServer};

const TVOS_SAMPLE_RATE: u32 = 48_000;
const STALE_LAN_TIMEOUT: Duration = Duration::from_millis(750);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TvosInputMode {
    /// Priority: 60 Hz LAN Sync (:5053) -> LAN Plex Hook (Beat Sync + Cover Art) -> Idle.
    #[default]
    Auto,
    /// Listen exclusively for desktop / Mac Mini / PC 60 Hz LAN packets on UDP `:5053`.
    LanSync,
    /// Poll local Plex Media Servers (`plex-music` / `plex-frank` via GDM) + Beat Sync.
    PlexHook,
    /// Built-in 75 BPM pulse + sweep demo signal.
    DemoGroove,
}

impl TvosInputMode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::LanSync, Self::PlexHook, Self::DemoGroove];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (LAN :5053 + Plex)",
            Self::LanSync => "LAN Sync (UDP :5053)",
            Self::PlexHook => "Plex LAN Hook (Beat Sync)",
            Self::DemoGroove => "Demo Synth Beat",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::LanSync => "lan",
            Self::PlexHook => "plex",
            Self::DemoGroove => "demo",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "lan" | "lan-sync" => Some(Self::LanSync),
            "plex" | "plex-hook" => Some(Self::PlexHook),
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
pub struct TvosNowPlayingTrack {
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

impl TvosNowPlayingTrack {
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

struct PartialArt {
    art_hash: u64,
    received_mask: u16,
    rgba: Vec<u8>,
}

struct LanReceiver {
    socket: UdpSocket,
    last_seq: u64,
    last_received: Option<Instant>,
    sender_ip: String,
    latest_spectrum: SpectrumFrame,
    latest_track: Option<TvosNowPlayingTrack>,
    assembled_art: Option<(u64, Arc<ArtworkTile>)>,
    partial_art: Option<PartialArt>,
}

impl LanReceiver {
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

    fn poll(&mut self, clock_time: f64) -> Option<(SpectrumFrame, Option<TvosNowPlayingTrack>, String)> {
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
                            TvosNowPlayingTrack {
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

#[derive(Clone, Default)]
struct PlexConfigSlot {
    token: String,
    servers_csv: String,
}

pub struct TvosAudioRouter {
    plex_track: Arc<Mutex<Option<TvosNowPlayingTrack>>>,
    plex_config: Arc<Mutex<PlexConfigSlot>>,
    plex_thread_started: bool,
    lan: Option<LanReceiver>,
    demo_analyzer: Analyzer,
    demo_pulse: SyntheticSource,
    demo_sweep: SyntheticSource,
}

impl TvosAudioRouter {
    pub fn new(bind_lan_udp: bool) -> Self {
        Self {
            plex_track: Arc::new(Mutex::new(None)),
            plex_config: Arc::new(Mutex::new(PlexConfigSlot::default())),
            plex_thread_started: false,
            lan: if bind_lan_udp { LanReceiver::bind(LAN_SYNC_PORT) } else { None },
            demo_analyzer: Analyzer::new(TVOS_SAMPLE_RATE),
            demo_pulse: SyntheticSource::new(Signal::Pulse75Bpm, TVOS_SAMPLE_RATE),
            demo_sweep: SyntheticSource::new(Signal::Sweep, TVOS_SAMPLE_RATE),
        }
    }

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
        let _ = std::thread::Builder::new().name("psvl-tvos-plex".into()).spawn(move || {
            run_plex_watcher(cfg_arc, track_arc);
        });
    }

    pub fn reset_analyzers(&mut self) {
        self.demo_analyzer.reset();
    }

    pub fn poll(
        &mut self,
        mode: TvosInputMode,
        clock_time: f64,
    ) -> (SpectrumFrame, Option<TvosNowPlayingTrack>, String) {
        let plex_tr = self.plex_track.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let lan_sample = self.lan.as_mut().and_then(|l| l.poll(clock_time));

        match mode {
            TvosInputMode::LanSync => {
                if let Some((spec, lan_tr, label)) = lan_sample {
                    (spec, lan_tr.or(plex_tr), label)
                } else {
                    (SpectrumFrame::silent(clock_time), plex_tr, "LAN Sync (:5053 · waiting for sender)".into())
                }
            }
            TvosInputMode::DemoGroove => {
                let spec = self.sample_demo(clock_time);
                (spec, plex_tr, "Demo Synth Beat (75 BPM + Sweep)".into())
            }
            TvosInputMode::PlexHook => {
                if let Some(ref tr) = plex_tr
                    && tr.is_playing
                {
                    let groove = synth_groove_spectrum(clock_time, fnv1a_64(tr.track_key.as_bytes()));
                    let status = format!("{} · Beat Sync", tr.source_app);
                    return (groove, plex_tr, status);
                }
                (SpectrumFrame::silent(clock_time), plex_tr, "Plex LAN Hook (watching servers...)".into())
            }
            TvosInputMode::Auto => {
                if let Some((spec, lan_tr, label)) = lan_sample {
                    return (spec, lan_tr.or(plex_tr), label);
                }
                if let Some(ref tr) = plex_tr
                    && tr.is_playing
                {
                    let groove = synth_groove_spectrum(clock_time, fnv1a_64(tr.track_key.as_bytes()));
                    let status = format!("{} · Beat Sync", tr.source_app);
                    return (groove, plex_tr, status);
                }
                (SpectrumFrame::silent(clock_time), plex_tr, "Auto (LAN :5053 + Plex Hook)".into())
            }
        }
    }

    fn sample_demo(&mut self, clock_time: f64) -> SpectrumFrame {
        if (clock_time as u64 / 16).is_multiple_of(2) {
            self.demo_analyzer.analyse_source(&mut self.demo_pulse, clock_time).clone()
        } else {
            self.demo_analyzer.analyse_source(&mut self.demo_sweep, clock_time).clone()
        }
    }
}

fn run_plex_watcher(cfg_arc: Arc<Mutex<PlexConfigSlot>>, track_arc: Arc<Mutex<Option<TvosNowPlayingTrack>>>) {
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
            TvosNowPlayingTrack {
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

pub fn synth_groove_spectrum(time: f64, track_seed: u64) -> SpectrumFrame {
    // Derive a deterministic, relaxed 92..114 BPM tempo from the track hash and shape every
    // envelope with smooth attack/decay + slow multi-bar swells so there is never a harsh
    // 0.5s sawtooth step-jitter on waves, ribbons, terrain, or spectrum bars.
    let t = time.max(0.0);
    let bpm = 92.0 + ((track_seed % 23) as f64);
    let beat = t * (bpm / 60.0);
    let seed_phase = (track_seed % 997) as f64 * 0.013;

    // Smooth musical envelopes (zero instant 0->1 jumps) modulated by slow non-repeating swells.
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
