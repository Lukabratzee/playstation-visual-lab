//! Zero-dependency LAN Plex Media Server discovery (GDM UDP :32414) and `/status/sessions`
//! Now Playing music watcher.
//!
//! Allows PlayStation Visual Lab on Android TV (Sony Bravia), macOS, or Windows to display
//! live Track Title, Artist, Album, Audio Codec badge (`FLAC`/`ALAC`/`AAC`/`MP3`), elapsed
//! progress bar, and Album Cover Art whenever Plex music is playing on *any* device on the
//! network (Apple TV, iPhone/Plexamp, Mac, PC, HomePod) — without opening the Plex app on the TV.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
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
