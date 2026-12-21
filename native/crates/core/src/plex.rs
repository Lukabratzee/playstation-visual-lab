//! Zero-dependency LAN Plex Media Server discovery (GDM UDP :32414) and `/status/sessions`
//! Now Playing music watcher.
//!
//! Allows PlayStation Visual Lab on Android TV (Sony Bravia), macOS, or Windows to display
//! live Track Title, Artist, Album, Audio Codec badge (`FLAC`/`ALAC`/`AAC`/`MP3`), elapsed
//! progress bar, and Album Cover Art whenever Plex music is playing on *any* device on the
//! network (Apple TV, iPhone/Plexamp, Mac, PC, HomePod) — without opening the Plex app on the TV.

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PLEX_GDM_PORT: u16 = 32414;
const PLEX_GDM_MCAST: Ipv4Addr = Ipv4Addr::new(239, 0, 0, 250);
const HTTP_TIMEOUT: Duration = Duration::from_secs(2);

/// A discovered or configured Plex Media Server on the local network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlexServer {
    pub host: String,
    pub port: u16,
    pub name: String,
}

impl PlexServer {
    pub fn parse_host_port(spec: &str) -> Option<Self> {
        let trimmed = spec.trim().trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/');
        if trimmed.is_empty() {
            return None;
        }
        let (host, port) = match trimmed.rsplit_once(':') {
            Some((h, p)) => (h.trim(), p.trim().parse::<u16>().unwrap_or(32400)),
            None => (trimmed, 32400),
        };
        if host.is_empty() {
            return None;
        }
        Some(Self { host: host.to_owned(), port, name: host.to_owned() })
    }

    pub fn addr_string(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Active audio track reported by Plex Media Server `/status/sessions`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlexTrack {
    pub server_name: String,
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub codec: Option<String>,
    pub duration_ms: Option<u64>,
    pub position_ms: Option<u64>,
    pub is_playing: bool,
    pub thumb_path: Option<String>,
    pub metadata_key: Option<String>,
}

/// Broadcast a Plex GDM discovery probe on UDP `:32414` and return all LAN servers that reply.
pub fn discover_lan_servers(timeout: Duration) -> Vec<PlexServer> {
    let Ok(sock) = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)) else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(timeout));

    let probe = b"M-SEARCH * HTTP/1.1\r\n\r\n";
    let _ = sock.send_to(probe, SocketAddrV4::new(PLEX_GDM_MCAST, PLEX_GDM_PORT));
    let _ = sock.send_to(probe, SocketAddrV4::new(Ipv4Addr::BROADCAST, PLEX_GDM_PORT));

    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    let mut buf = [0u8; 4096];
    let deadline = std::time::Instant::now() + timeout;

    while std::time::Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((len, src)) => {
                let text = String::from_utf8_lossy(&buf[..len]);
                let mut port = 32400_u16;
                let mut name = src.ip().to_string();
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("Port") {
                            if let Ok(p) = v.trim().parse::<u16>() {
                                port = p;
                            }
                        } else if k.trim().eq_ignore_ascii_case("Name") && !v.trim().is_empty() {
                            name = v.trim().to_owned();
                        }
                    }
                }
                let host = src.ip().to_string();
                if seen.insert((host.clone(), port)) {
                    servers.push(PlexServer { host, port, name });
                }
            }
            Err(_) => break,
        }
    }
    servers
}

/// Query `GET /status/sessions` on a local LAN Plex Media Server and return the best active music track.
pub fn fetch_active_track(server: &PlexServer, token: &str) -> Option<PlexTrack> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    let path = format!("/status/sessions?X-Plex-Token={}", url_encode(token));
    let body = http_get_lan(&server.host, server.port, &path)?;
    let xml = String::from_utf8_lossy(&body);
    parse_sessions_xml(&xml, &server.name)
}

/// Download a compact `128x128` JPEG album cover from the LAN Plex server's built-in photo transcoder.
pub fn fetch_artwork_bytes(server: &PlexServer, token: &str, thumb_path: &str) -> Option<Vec<u8>> {
    let token = token.trim();
    if token.is_empty() || thumb_path.trim().is_empty() {
        return None;
    }
    let path = format!(
        "/photo/:/transcode?width=128&height=128&minSize=1&upscale=1&url={}&X-Plex-Token={}",
        url_encode(thumb_path.trim()),
        url_encode(token),
    );
    let body = http_get_lan(&server.host, server.port, &path)?;
    if body.len() > 64 { Some(body) } else { None }
}

fn http_get_lan(host: &str, port: u16, path: &str) -> Option<Vec<u8>> {
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, HTTP_TIMEOUT).ok()?;
    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/xml\r\nUser-Agent: PlayStationVisualLab/1.2\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut raw = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    let max_bytes = 512 * 1024;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > max_bytes {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(_) => break,
        }
    }

    let header_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = header_str.lines().next()?;
    if !status_line.contains(" 200 ") {
        return None;
    }
    let is_chunked = header_str.lines().any(|l| {
        l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked")
    });
    let body = &raw[header_end + 4..];
    if is_chunked { decode_chunked(body) } else { Some(body.to_vec()) }
}

fn decode_chunked(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len());
    while !data.is_empty() {
        let crlf = data.windows(2).position(|w| w == b"\r\n")?;
        let size_str = std::str::from_utf8(&data[..crlf]).ok()?.split(';').next()?.trim();
        let size = usize::from_str_radix(size_str, 16).ok()?;
        data = &data[crlf + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            out.extend_from_slice(data);
            break;
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Some(out)
}

/// Parse Plex `/status/sessions` XML and return the highest-priority active audio `<Track>`.
pub fn parse_sessions_xml(xml: &str, server_name: &str) -> Option<PlexTrack> {
    let mut best_paused: Option<PlexTrack> = None;
    let mut rest = xml;

    while let Some(start) = rest.find("<Track ") {
        let from_track = &rest[start..];
        let end_rel = from_track.find("</Track>").map(|i| i + "</Track>".len())?;
        let block = &from_track[..end_rel];
        rest = &from_track[end_rel..];

        let open_end = block.find('>')?;
        let track_tag = &block[..open_end];

        let title = xml_attr(track_tag, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = xml_attr(track_tag, "originalTitle")
            .filter(|s| !s.is_empty())
            .or_else(|| xml_attr(track_tag, "grandparentTitle"))
            .unwrap_or_default();
        let album = xml_attr(track_tag, "parentTitle").unwrap_or_default();
        let track_number = xml_attr(track_tag, "index").and_then(|s| s.parse::<u32>().ok());
        let duration_ms = xml_attr(track_tag, "duration").and_then(|s| s.parse::<u64>().ok());
        let position_ms = xml_attr(track_tag, "viewOffset").and_then(|s| s.parse::<u64>().ok());
        let thumb_path = xml_attr(track_tag, "thumb")
            .filter(|s| !s.is_empty())
            .or_else(|| xml_attr(track_tag, "parentThumb").filter(|s| !s.is_empty()))
            .or_else(|| xml_attr(track_tag, "grandparentThumb").filter(|s| !s.is_empty()));
        let metadata_key = xml_attr(track_tag, "key").filter(|s| !s.is_empty());

        let codec = find_tag(block, "<Media ").and_then(|m| xml_attr(m, "audioCodec")).map(|c| normalize_codec(&c));

        let player_tag = find_tag(block, "<Player ");
        let state = player_tag.and_then(|p| xml_attr(p, "state")).unwrap_or_default();
        let is_playing = state.eq_ignore_ascii_case("playing") || state.eq_ignore_ascii_case("buffering");
        let is_paused = state.eq_ignore_ascii_case("paused");
        if !is_playing && !is_paused {
            continue;
        }

        let product = player_tag.and_then(|p| xml_attr(p, "product")).unwrap_or_default();
        let device = player_tag.and_then(|p| xml_attr(p, "title")).unwrap_or_default();
        let player_name = match (product.is_empty(), device.is_empty()) {
            (false, false) => format!("{product} ({device})"),
            (false, true) => product,
            (true, false) => format!("Plex ({device})"),
            (true, true) => format!("Plex ({server_name})"),
        };

        let track = PlexTrack {
            server_name: server_name.to_owned(),
            player_name,
            title,
            artist,
            album,
            track_number,
            codec,
            duration_ms,
            position_ms,
            is_playing,
            thumb_path,
            metadata_key,
        };

        if is_playing {
            return Some(track);
        }
        if best_paused.is_none() {
            best_paused = Some(track);
        }
    }

    best_paused
}

fn find_tag<'a>(block: &'a str, needle: &str) -> Option<&'a str> {
    let start = block.find(needle)?;
    let tail = &block[start..];
    let end = tail.find('>')?;
    Some(&tail[..end])
}

fn xml_attr(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{name}={quote}");
        let mut search_from = 0;
        while let Some(rel) = tag[search_from..].find(&pat) {
            let idx = search_from + rel;
            // Require whitespace before the attribute name so `parentTitle` never matches `grandparentTitle`.
            let boundary_ok = idx == 0 || tag.as_bytes()[idx - 1].is_ascii_whitespace();
            if boundary_ok {
                let rest = &tag[idx + pat.len()..];
                let end = rest.find(quote)?;
                return Some(unescape_xml(&rest[..end]));
            }
            search_from = idx + pat.len();
        }
    }
    None
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn normalize_codec(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "flac" => "FLAC".into(),
        "alac" => "ALAC".into(),
        "aac" => "AAC".into(),
        "mp3" => "MP3".into(),
        "opus" => "OPUS".into(),
        "vorbis" => "OGG".into(),
        "pcm" | "wav" => "PCM".into(),
        c if c.starts_with("dsd") => "DSD".into(),
        other => other.to_ascii_uppercase(),
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

/// Progressive mono PCM audio buffer decoded on the fly from a LAN Plex Media Server stream.
///
/// Allows Apple TV (`tvOS`) and Android TV visualisers to feed the *real* audio samples of the
/// currently playing Plex track into `psvl_audio_core::Analyzer` in lockstep with `viewOffset`.
pub struct PlexAudioBuffer {
    pub metadata_key: String,
    pub start_offset_secs: f64,
    sample_rate: AtomicU32,
    samples: Mutex<Vec<f32>>,
    finished: AtomicBool,
}

impl PlexAudioBuffer {
    pub fn new(metadata_key: String, start_offset_secs: f64) -> Self {
        Self {
            metadata_key,
            start_offset_secs,
            sample_rate: AtomicU32::new(0),
            samples: Mutex::new(Vec::new()),
            finished: AtomicBool::new(false),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Acquire)
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    pub fn buffered_end_secs(&self) -> f64 {
        let sr = self.sample_rate();
        if sr == 0 {
            return self.start_offset_secs;
        }
        let len = self.samples.lock().unwrap_or_else(|e| e.into_inner()).len();
        self.start_offset_secs + (len as f64 / sr as f64)
    }

    /// Copy the exact `out.len()` real mono PCM samples ending at `position_secs`.
    ///
    /// Returns `Some(sample_rate)` when real audio is available at that timestamp, or `None`
    /// while still buffering or when `position_secs` lies outside the decoded buffer.
    pub fn sample_window(&self, position_secs: f64, out: &mut [f32]) -> Option<u32> {
        let sr = self.sample_rate();
        if sr < 8_000 || out.is_empty() {
            return None;
        }
        let rel_secs = position_secs - self.start_offset_secs;
        if rel_secs < -0.25 {
            return None;
        }
        let end_idx = (rel_secs.max(0.0) * sr as f64).round() as usize;
        let samples = self.samples.lock().unwrap_or_else(|e| e.into_inner());
        if samples.len() < out.len().min(512) {
            return None;
        }
        if end_idx > samples.len() {
            // Still buffering ahead of the playback cursor (or track ended).
            return None;
        }
        let start_idx = end_idx.saturating_sub(out.len());
        let avail = end_idx - start_idx;
        let pad = out.len() - avail;
        out[..pad].fill(0.0);
        out[pad..].copy_from_slice(&samples[start_idx..end_idx]);
        Some(sr)
    }
}

/// Start streaming and decoding a Plex track's real audio over LAN into a progressive [`PlexAudioBuffer`].
pub fn start_plex_audio_stream(
    server: PlexServer,
    token: String,
    metadata_key: String,
    start_offset_secs: f64,
    cancel: Arc<AtomicBool>,
) -> Arc<PlexAudioBuffer> {
    let offset_int = start_offset_secs.floor().max(0.0) as u64;
    let buf = Arc::new(PlexAudioBuffer::new(metadata_key.clone(), offset_int as f64));
    let buf_bg = Arc::clone(&buf);
    let _ = std::thread::Builder::new().name("psvl-plex-audio".into()).spawn(move || {
        let _ = run_plex_mp3_stream(&server, &token, &metadata_key, offset_int, &buf_bg, cancel);
        buf_bg.finished.store(true, Ordering::Release);
    });
    buf
}

fn run_plex_mp3_stream(
    server: &PlexServer,
    token: &str,
    metadata_key: &str,
    offset_secs: u64,
    buf: &PlexAudioBuffer,
    cancel: Arc<AtomicBool>,
) -> Option<()> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error as SymError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::{MediaSourceStream, ReadOnlySource};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let addr: SocketAddr = format!("{}:{}", server.host, server.port).parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));

    let session_id = format!(
        "psvl-{:x}",
        metadata_key.bytes().fold(0x811c9dc5_u32, |h, b| h.wrapping_mul(0x01000193) ^ u32::from(b))
    );
    let path = format!(
        "/music/:/transcode/universal/start.mp3?hasMDE=1&path={}&mediaIndex=0&partIndex=0&protocol=http&fastSeek=1&directPlay=0&directStream=0&maxAudioBitrate=128&offset={}&session={}",
        url_encode(metadata_key),
        offset_secs,
        session_id,
    );
    let req = format!(
        "GET {path} HTTP/1.1\r\n\
         Host: {}:{}\r\n\
         X-Plex-Token: {token}\r\n\
         X-Plex-Client-Identifier: psvl-audio-sync\r\n\
         X-Plex-Product: Plex Web\r\n\
         X-Plex-Version: 4.100.0\r\n\
         X-Plex-Platform: Chrome\r\n\
         Connection: close\r\n\r\n",
        server.host, server.port
    );
    stream.write_all(req.as_bytes()).ok()?;

    // Read HTTP response headers cleanly without over-discarding initial body bytes.
    let mut header_buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    let header_end = loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            return None;
        }
        header_buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = header_buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if header_buf.len() > 16 * 1024 {
            return None;
        }
    };

    let header_str = String::from_utf8_lossy(&header_buf[..header_end]);
    let status_line = header_str.lines().next()?;
    if !status_line.contains(" 200 ") {
        return None;
    }
    let is_chunked = header_str.lines().any(|l| {
        let lower = l.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });
    let leftover = header_buf[header_end + 4..].to_vec();

    let body_reader: Box<dyn Read + Send + Sync> = if is_chunked {
        Box::new(ChunkedHttpReader::new(stream, leftover, Arc::clone(&cancel)))
    } else {
        Box::new(CancellableReader::new(stream, leftover, Arc::clone(&cancel)))
    };

    let mss = MediaSourceStream::new(Box::new(ReadOnlySource::new(body_reader)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .ok()?;
    let mut format = probed.format;
    let track = format.default_track()?.clone();
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;
    let track_id = track.id;

    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut mono_batch: Vec<f32> = Vec::with_capacity(4096);
    // Cap decoded buffer at ~20 minutes of 48 kHz mono (~230 MB worst-case, ~44 MB typical).
    const MAX_SAMPLES: usize = 48_000 * 60 * 20;

    while !cancel.load(Ordering::Relaxed) {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(ref e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(_) => break,
        };

        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        if buf.sample_rate() == 0 {
            buf.sample_rate.store(spec.rate, Ordering::Release);
        }

        let sbuf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        if sbuf.capacity() < decoded.frames() * channels {
            *sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        sbuf.copy_interleaved_ref(decoded);
        let interleaved = sbuf.samples();

        mono_batch.clear();
        if channels == 1 {
            mono_batch.extend_from_slice(interleaved);
        } else {
            let inv_ch = 1.0 / channels as f32;
            for frame in interleaved.chunks_exact(channels) {
                let sum: f32 = frame.iter().copied().sum();
                mono_batch.push(sum * inv_ch);
            }
        }

        let mut dst = buf.samples.lock().unwrap_or_else(|e| e.into_inner());
        if dst.len() + mono_batch.len() > MAX_SAMPLES {
            break;
        }
        dst.extend_from_slice(&mono_batch);
    }

    Some(())
}

struct CancellableReader {
    stream: TcpStream,
    leftover: Vec<u8>,
    pos: usize,
    cancel: Arc<AtomicBool>,
}

impl CancellableReader {
    fn new(stream: TcpStream, leftover: Vec<u8>, cancel: Arc<AtomicBool>) -> Self {
        Self { stream, leftover, pos: 0, cancel }
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl Read for CancellableReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.is_cancelled() {
            return Ok(0);
        }
        if self.pos < self.leftover.len() {
            let avail = self.leftover.len() - self.pos;
            let n = avail.min(out.len());
            out[..n].copy_from_slice(&self.leftover[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(n);
        }
        self.stream.read(out)
    }
}

struct ChunkedHttpReader {
    inner: CancellableReader,
    chunk_remaining: usize,
    eof: bool,
}

impl ChunkedHttpReader {
    fn new(stream: TcpStream, leftover: Vec<u8>, cancel: Arc<AtomicBool>) -> Self {
        Self { inner: CancellableReader::new(stream, leftover, cancel), chunk_remaining: 0, eof: false }
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = Vec::with_capacity(32);
        let mut b = [0u8; 1];
        loop {
            let n = self.inner.read(&mut b)?;
            if n == 0 {
                return Ok(None);
            }
            line.push(b[0]);
            if line.ends_with(b"\r\n") {
                line.truncate(line.len() - 2);
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if line.len() > 128 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "chunk header too long"));
            }
        }
    }
}

impl Read for ChunkedHttpReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.eof || self.inner.is_cancelled() {
            return Ok(0);
        }
        while self.chunk_remaining == 0 {
            let Some(line) = self.read_line()? else {
                self.eof = true;
                return Ok(0);
            };
            let trimmed = line.split(';').next().unwrap_or("").trim();
            if trimmed.is_empty() {
                continue;
            }
            let size = usize::from_str_radix(trimmed, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid chunk size"))?;
            if size == 0 {
                self.eof = true;
                return Ok(0);
            }
            self.chunk_remaining = size;
        }
        let to_read = out.len().min(self.chunk_remaining);
        let n = self.inner.read(&mut out[..to_read])?;
        if n == 0 {
            self.eof = true;
            return Ok(0);
        }
        self.chunk_remaining -= n;
        if self.chunk_remaining == 0 {
            let mut crlf = [0u8; 2];
            let _ = self.inner.read_exact(&mut crlf);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plex_sessions_xml_and_prefers_playing_over_paused() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<MediaContainer size="2">
  <Track title="Paused Song" grandparentTitle="Old Artist" parentTitle="Old Album" duration="180000" viewOffset="10000">
    <Media audioCodec="mp3" />
    <Player state="paused" product="Plex Web" title="Chrome" />
  </Track>
  <Track title="Dark &amp; Long" grandparentTitle="Underworld" parentTitle="dubnobasswithmyheadman" index="1" duration="455000" viewOffset="42000" thumb="/library/metadata/10/thumb/1">
    <Media audioCodec="flac" />
    <Player state="playing" product="Plexamp" title="Luke&#39;s iPhone" />
  </Track>
</MediaContainer>"#;

        let track = parse_sessions_xml(xml, "plex-music").expect("parsed playing track");
        assert_eq!(track.title, "Dark & Long");
        assert_eq!(track.artist, "Underworld");
        assert_eq!(track.album, "dubnobasswithmyheadman");
        assert_eq!(track.track_number, Some(1));
        assert_eq!(track.codec.as_deref(), Some("FLAC"));
        assert_eq!(track.duration_ms, Some(455_000));
        assert_eq!(track.position_ms, Some(42_000));
        assert!(track.is_playing);
        assert_eq!(track.player_name, "Plexamp (Luke's iPhone)");
        assert_eq!(track.thumb_path.as_deref(), Some("/library/metadata/10/thumb/1"));
    }

    #[test]
    fn decodes_http_chunked_body() {
        let chunked = b"5\r\nHello\r\n6\r\n World\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(chunked).as_deref(), Some(&b"Hello World"[..]));
    }
}
