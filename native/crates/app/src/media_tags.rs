//! Zero-dependency local audio metadata, cover-art, and desktop player title parser.
//!
//! Enables full PS3 XMB & PSP 6.61 "Now Playing" metadata (Title, Artist, Album,
//! Track X/Y, Duration, Codec badge, and Embedded / Folder Album Cover Art) for
//! standalone desktop players like **MusicBee** and **VLC** without external crates
//! or API keys.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::now_playing::{ArtworkImage, decode_artwork_bytes};

const MAX_TAG_READ_BYTES: usize = 12 * 1024 * 1024;

#[derive(Default, Debug, Clone)]
pub(crate) struct LocalFileMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub track_count: Option<u32>,
    pub duration_secs: Option<f64>,
    pub codec: Option<&'static str>,
    pub artwork: Option<Arc<ArtworkImage>>,
}

/// Convert a `file://` MRL (from VLC `pathOfCurrentItem` or `vlc-qt-interface.ini`) or plain path
/// into a native filesystem [`PathBuf`], decoding `%XX` percent-escapes.
#[allow(dead_code)]
pub(crate) fn file_url_to_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let decoded = percent_decode(rest);
        // Windows `file:///C:/Music/...` -> `C:/Music/...`
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            return Some(PathBuf::from(&decoded[1..]));
        }
        return Some(PathBuf::from(decoded));
    }
    if trimmed.contains("://") {
        // Network stream (`http://`, `rtsp://`, etc.) — not a local file.
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn codec_from_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "flac" => Some("FLAC"),
        "alac" => Some("ALAC"),
        "m4a" | "aac" | "mp4" => Some("AAC"),
        "mp3" | "mp2" => Some("MP3"),
        "ogg" | "oga" => Some("OGG"),
        "opus" => Some("OPUS"),
        "wav" | "aif" | "aiff" | "pcm" => Some("PCM"),
        "dsf" | "dff" => Some("DSD"),
        "wma" => Some("WMA"),
        "ape" | "wv" => Some("FLAC"),
        _ => None,
    }
}

/// Strip a known audio extension from a filename-style title and return `(clean_stem, Option<codec>)`.
#[allow(dead_code)]
pub(crate) fn strip_audio_extension(title: &str) -> (String, Option<&'static str>) {
    let trimmed = title.trim();
    if let Some((stem, ext)) = trimmed.rsplit_once('.')
        && !stem.is_empty()
        && let Some(codec) = codec_from_extension(ext)
    {
        return (stem.trim().to_owned(), Some(codec));
    }
    (trimmed.to_owned(), None)
}

/// Split `"Artist - Title"` (or `"02. Artist - Title"` / `"02 Dark & Long"`) cleanly.
#[allow(dead_code)]
pub(crate) fn split_artist_and_title(raw: &str) -> (String, String, Option<u32>) {
    let (cleaned, _) = strip_audio_extension(raw);
    let mut s = cleaned.trim();
    let mut leading_track = None;

    // Handle optional leading track number like `"02 - "` or `"02. "` or `"02 "` before title/artist.
    let digits_len = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if (1..=3).contains(&digits_len) {
        let num = s[..digits_len].parse::<u32>().ok().filter(|&n| n > 0);
        let after = &s[digits_len..];
        if let Some(rest) = after.strip_prefix(" - ").or_else(|| after.strip_prefix(". ")) {
            leading_track = num;
            s = rest.trim();
        } else if let Some(rest) = after.strip_prefix(' ')
            && !rest.starts_with('-')
            && !rest.is_empty()
            && !s.contains(" - ")
        {
            leading_track = num;
            s = rest.trim();
        }
    }

    if let Some((artist, title)) = s.split_once(" - ") {
        let a = artist.trim();
        let t = title.trim();
        if !a.is_empty() && !t.is_empty() {
            return (a.to_owned(), t.to_owned(), leading_track);
        }
    }
    (String::new(), s.to_owned(), leading_track)
}

#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ParsedWindowTrack {
    pub app: &'static str,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub codec: &'static str,
}

/// Parse a Win32 desktop media player's main window title (`MusicBee`, `VLC`, `foobar2000`, `AIMP`, `Winamp`).
/// Strictly rejects idle player windows (`"MusicBee"`, `"VLC media player"`) and secondary dialogs
/// (`"Confirmation"`, `"Preferences"`, `"VLC ghk 3.0.24"`, `"Default IME"`).
#[allow(dead_code)]
pub(crate) fn parse_player_window_title(exe_lower: &str, window_title: &str) -> Option<ParsedWindowTrack> {
    let wt = window_title.trim();
    if wt.is_empty() {
        return None;
    }

    if exe_lower == "musicbee.exe" || exe_lower == "musicbee" {
        let body = wt
            .strip_suffix(" - MusicBee")
            .or_else(|| wt.strip_suffix(" - MusicBee "))
            .or_else(|| wt.strip_prefix("MusicBee - "))?;
        let body = body.trim();
        if body.is_empty() {
            return None;
        }
        let (_, ext_codec) = strip_audio_extension(body);
        let (artist, title, track_number) = split_artist_and_title(body);
        if title.is_empty() {
            return None;
        }
        return Some(ParsedWindowTrack {
            app: "MusicBee",
            title,
            artist,
            album: String::new(),
            track_number,
            codec: ext_codec.unwrap_or("MP3"),
        });
    }

    if exe_lower == "vlc.exe" || exe_lower == "vlc" {
        let body = wt.strip_suffix(" - VLC media player").or_else(|| wt.strip_suffix(" - VLC"))?;
        let body = body.trim();
        if body.is_empty() {
            return None;
        }
        let (_, ext_codec) = strip_audio_extension(body);
        let (artist, title, track_number) = split_artist_and_title(body);
        if title.is_empty() {
            return None;
        }
        return Some(ParsedWindowTrack {
            app: "VLC",
            title,
            artist,
            album: String::new(),
            track_number,
            codec: ext_codec.unwrap_or("MP3"),
        });
    }

    if exe_lower == "foobar2000.exe" || exe_lower == "foobar2000" {
        let body = wt.strip_suffix("[foobar2000]")?.trim();
        if body.is_empty() {
            return None;
        }
        // Default foobar2000 format: `"Artist - [Album #02] Title"` or `"Artist - Title"`
        if let Some((artist_part, rest)) = body.split_once(" - [")
            && let Some((bracket, title_part)) = rest.split_once(']')
        {
            let title = title_part.trim();
            if !title.is_empty() {
                let (album, track_number) = match bracket.rsplit_once('#') {
                    Some((alb, num)) => (alb.trim().to_owned(), num.trim().parse::<u32>().ok().filter(|&n| n > 0)),
                    None => (bracket.trim().to_owned(), None),
                };
                return Some(ParsedWindowTrack {
                    app: "foobar2000",
                    title: title.to_owned(),
                    artist: artist_part.trim().to_owned(),
                    album,
                    track_number,
                    codec: "FLAC",
                });
            }
        }
        let (artist, title, track_number) = split_artist_and_title(body);
        if title.is_empty() {
            return None;
        }
        return Some(ParsedWindowTrack {
            app: "foobar2000",
            title,
            artist,
            album: String::new(),
            track_number,
            codec: "FLAC",
        });
    }

    if exe_lower == "winamp.exe" || exe_lower == "winamp" {
        let body = wt.strip_suffix(" - Winamp")?.trim();
        let body = body.strip_suffix(" [Paused]").or_else(|| body.strip_suffix(" [Stopped]")).unwrap_or(body).trim();
        if body.is_empty() {
            return None;
        }
        let (artist, title, track_number) = split_artist_and_title(body);
        if title.is_empty() {
            return None;
        }
        return Some(ParsedWindowTrack {
            app: "Winamp",
            title,
            artist,
            album: String::new(),
            track_number,
            codec: "MP3",
        });
    }

    if exe_lower == "aimp.exe" || exe_lower == "aimp" {
        if wt.eq_ignore_ascii_case("AIMP") || !wt.contains(" - ") {
            return None;
        }
        let body = wt.strip_suffix(" - AIMP").unwrap_or(wt).trim();
        let (artist, title, track_number) = split_artist_and_title(body);
        if title.is_empty() {
            return None;
        }
        return Some(ParsedWindowTrack {
            app: "AIMP",
            title,
            artist,
            album: String::new(),
            track_number,
            codec: "FLAC",
        });
    }

    None
}

/// Probe a local audio file on disk for embedded tags, duration, codec, and embedded/folder cover art.
#[allow(dead_code)]
pub(crate) fn probe_local_audio_file(path: &Path) -> LocalFileMetadata {
    let mut meta = LocalFileMetadata::default();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        meta.codec = codec_from_extension(ext);
    }

    if let Ok(mut file) = File::open(path) {
        let mut magic = [0u8; 12];
        if file.read(&mut magic).unwrap_or(0) >= 4 {
            let _ = file.seek(SeekFrom::Start(0));
            if &magic[..4] == b"fLaC" {
                meta.codec = Some("FLAC");
                read_flac_file(&mut file, &mut meta);
            } else if &magic[..3] == b"ID3" {
                read_id3_at(&mut file, 0, &mut meta);
            } else if &magic[..4] == b"DSD " {
                meta.codec = Some("DSD");
                read_dsf_id3(&mut file, &mut meta);
            } else if &magic[4..8] == b"ftyp" {
                read_mp4_file(&mut file, &mut meta);
            }
        }
    }

    // Fallback to folder cover art (`cover.jpg`, `folder.jpg`, `front.jpg`, etc.) if not embedded.
    if meta.artwork.is_none() {
        meta.artwork = find_folder_artwork(path);
    }

    // Fallback album name from parent directory if tags lacked an album field.
    if meta.album.as_deref().unwrap_or("").is_empty()
        && let Some(parent_name) = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str())
        && !parent_name.eq_ignore_ascii_case("music")
        && !parent_name.eq_ignore_ascii_case("downloads")
    {
        meta.album = Some(parent_name.to_owned());
    }

    meta
}

fn find_folder_artwork(audio_path: &Path) -> Option<Arc<ArtworkImage>> {
    const CANDIDATES: &[&str] = &[
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.jpeg",
        "folder.png",
        "front.jpg",
        "front.png",
        "album.jpg",
        "album.png",
        "albumartlarge.jpg",
        "artwork.jpg",
        "artwork.png",
    ];
    let mut dirs = Vec::with_capacity(2);
    if let Some(p) = audio_path.parent() {
        dirs.push(p);
        if let Some(gp) = p.parent()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().starts_with("cd") || n.to_ascii_lowercase().starts_with("disc"))
        {
            dirs.push(gp);
        }
    }

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut best_path: Option<(usize, PathBuf)> = None;
        for entry in entries.flatten().take(128) {
            let fname = entry.file_name();
            let Some(lower) = fname.to_str().map(str::to_ascii_lowercase) else { continue };
            if let Some(rank) = CANDIDATES.iter().position(|&c| c == lower)
                && best_path.as_ref().is_none_or(|(prev_rank, _)| rank < *prev_rank)
            {
                best_path = Some((rank, entry.path()));
            }
        }
        if let Some((_, img_path)) = best_path
            && let Ok(bytes) = std::fs::read(&img_path)
            && bytes.len() <= MAX_TAG_READ_BYTES
            && let Some(art) = decode_artwork_bytes(&bytes)
        {
            return Some(art);
        }
    }
    None
}

// ============================================================================
// FLAC (`fLaC`) Parser
// ============================================================================

fn read_flac_file(file: &mut File, meta: &mut LocalFileMetadata) {
    let mut hdr = [0u8; 4];
    if file.read_exact(&mut hdr).is_err() || &hdr != b"fLaC" {
        return;
    }
    for _ in 0..32 {
        if file.read_exact(&mut hdr).is_err() {
            break;
        }
        let is_last = (hdr[0] & 0x80) != 0;
        let block_type = hdr[0] & 0x7F;
        let len = ((u32::from(hdr[1]) << 16) | (u32::from(hdr[2]) << 8) | u32::from(hdr[3])) as usize;
        if len > MAX_TAG_READ_BYTES {
            if file.seek(SeekFrom::Current(len as i64)).is_err() {
                break;
            }
        } else {
            match block_type {
                0 if len >= 18 => {
                    let mut buf = vec![0u8; len];
                    if file.read_exact(&mut buf).is_ok() {
                        // Bytes 10..18: 20-bit sample rate, 3-bit channels, 5-bit bps, 36-bit total samples.
                        let sr = (u32::from(buf[10]) << 12) | (u32::from(buf[11]) << 4) | (u32::from(buf[12]) >> 4);
                        let total_samples = ((u64::from(buf[13] & 0x0F)) << 32)
                            | (u64::from(buf[14]) << 24)
                            | (u64::from(buf[15]) << 16)
                            | (u64::from(buf[16]) << 8)
                            | u64::from(buf[17]);
                        if sr > 0 && total_samples > 0 {
                            meta.duration_secs = Some(total_samples as f64 / f64::from(sr));
                        }
                    }
                }
                4 => {
                    let mut buf = vec![0u8; len];
                    if file.read_exact(&mut buf).is_ok() {
                        parse_vorbis_comments(&buf, meta);
                    }
                }
                6 if meta.artwork.is_none() => {
                    let mut buf = vec![0u8; len];
                    if file.read_exact(&mut buf).is_ok()
                        && let Some(img_bytes) = parse_flac_picture(&buf)
                    {
                        meta.artwork = decode_artwork_bytes(img_bytes);
                    }
                }
                _ => {
                    if file.seek(SeekFrom::Current(len as i64)).is_err() {
                        break;
                    }
                }
            }
        }
        if is_last {
            break;
        }
    }
}

pub(crate) fn parse_vorbis_comments(buf: &[u8], meta: &mut LocalFileMetadata) {
    if buf.len() < 8 {
        return;
    }
    let vendor_len = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    let mut pos = 4usize.saturating_add(vendor_len);
    if pos + 4 > buf.len() {
        return;
    }
    let count = u32::from_le_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
    pos += 4;
    for _ in 0..count.min(256) {
        if pos + 4 > buf.len() {
            break;
        }
        let clen = u32::from_le_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        pos += 4;
        if pos + clen > buf.len() {
            break;
        }
        if let Ok(s) = std::str::from_utf8(&buf[pos..pos + clen])
            && let Some((k, v)) = s.split_once('=')
        {
            let v = v.trim();
            if !v.is_empty() {
                match k.trim().to_ascii_uppercase().as_str() {
                    "TITLE" => meta.title = Some(v.to_owned()),
                    "ARTIST" => meta.artist = Some(v.to_owned()),
                    "ALBUMARTIST" if meta.artist.is_none() => meta.artist = Some(v.to_owned()),
                    "ALBUM" => meta.album = Some(v.to_owned()),
                    "TRACKNUMBER" => {
                        let (tn, tc) = parse_slash_pair(v);
                        if tn.is_some() {
                            meta.track_number = tn;
                        }
                        if tc.is_some() && meta.track_count.is_none() {
                            meta.track_count = tc;
                        }
                    }
                    "TRACKTOTAL" | "TOTALTRACKS" => {
                        meta.track_count = v.parse::<u32>().ok().filter(|&n| n > 0);
                    }
                    _ => {}
                }
            }
        }
        pos += clen;
    }
}

fn parse_flac_picture(buf: &[u8]) -> Option<&[u8]> {
    if buf.len() < 32 {
        return None;
    }
    let mime_len = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    let mut pos = 8usize.checked_add(mime_len)?;
    if pos + 4 > buf.len() {
        return None;
    }
    let desc_len = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
    pos = pos.checked_add(4)?.checked_add(desc_len)?.checked_add(16)?; // width, height, depth, colors
    if pos + 4 > buf.len() {
        return None;
    }
    let data_len = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
    pos += 4;
    buf.get(pos..pos.checked_add(data_len)?)
}

// ============================================================================
// ID3v2.3 / ID3v2.4 & DSF (`DSD `) Parser
// ============================================================================

fn read_dsf_id3(file: &mut File, meta: &mut LocalFileMetadata) {
    let mut hdr = [0u8; 28];
    if file.read_exact(&mut hdr).is_err() || &hdr[..4] != b"DSD " {
        return;
    }
    let id3_offset = u64::from_le_bytes([hdr[20], hdr[21], hdr[22], hdr[23], hdr[24], hdr[25], hdr[26], hdr[27]]);
    if id3_offset > 0 {
        read_id3_at(file, id3_offset, meta);
    }
}

fn read_id3_at(file: &mut File, offset: u64, meta: &mut LocalFileMetadata) {
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return;
    }
    let mut hdr = [0u8; 10];
    if file.read_exact(&mut hdr).is_err() || &hdr[..3] != b"ID3" {
        return;
    }
    let version = hdr[3];
    if !(3..=4).contains(&version) {
        return;
    }
    let flags = hdr[5];
    let tag_size = synchsafe_u32([hdr[6], hdr[7], hdr[8], hdr[9]]) as usize;
    let read_len = tag_size.min(MAX_TAG_READ_BYTES);
    let mut buf = vec![0u8; read_len];
    let n = file.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    parse_id3_frames(&buf, version, flags, meta);
}

fn synchsafe_u32(b: [u8; 4]) -> u32 {
    ((u32::from(b[0] & 0x7F)) << 21)
        | ((u32::from(b[1] & 0x7F)) << 14)
        | ((u32::from(b[2] & 0x7F)) << 7)
        | u32::from(b[3] & 0x7F)
}

pub(crate) fn parse_id3_frames(buf: &[u8], version: u8, tag_flags: u8, meta: &mut LocalFileMetadata) {
    let mut pos = 0usize;
    // Skip optional ID3 extended header if present.
    if (tag_flags & 0x40) != 0 && buf.len() >= 4 {
        let ext_len = if version == 4 {
            synchsafe_u32([buf[0], buf[1], buf[2], buf[3]]) as usize
        } else {
            u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize + 4
        };
        pos = pos.saturating_add(ext_len);
    }

    while pos + 10 <= buf.len() {
        let id = &buf[pos..pos + 4];
        if id[0] == 0 {
            break;
        }
        let raw_sz = [buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]];
        let frame_size = if version == 4 && raw_sz.iter().all(|&b| b < 0x80) {
            synchsafe_u32(raw_sz) as usize
        } else {
            u32::from_be_bytes(raw_sz) as usize
        };
        let frame_flags = buf[pos + 9];
        pos += 10;
        if frame_size == 0 || pos + frame_size > buf.len() {
            break;
        }
        let mut payload = &buf[pos..pos + frame_size];
        pos += frame_size;

        // Skip compressed/encrypted frames; strip 4-byte data-length indicator if set.
        if (frame_flags & 0x0C) != 0 {
            continue;
        }
        if (frame_flags & 0x01) != 0 && payload.len() >= 4 {
            payload = &payload[4..];
        }

        match id {
            b"TIT2" => {
                if let Some(s) = decode_id3_text(payload) {
                    meta.title = Some(s);
                }
            }
            b"TPE1" => {
                if let Some(s) = decode_id3_text(payload) {
                    meta.artist = Some(s);
                }
            }
            b"TPE2" if meta.artist.is_none() => {
                if let Some(s) = decode_id3_text(payload) {
                    meta.artist = Some(s);
                }
            }
            b"TALB" => {
                if let Some(s) = decode_id3_text(payload) {
                    meta.album = Some(s);
                }
            }
            b"TRCK" => {
                if let Some(s) = decode_id3_text(payload) {
                    let (tn, tc) = parse_slash_pair(&s);
                    meta.track_number = tn;
                    meta.track_count = tc;
                }
            }
            b"APIC" if meta.artwork.is_none() => {
                if let Some(img) = extract_apic_image(payload) {
                    meta.artwork = decode_artwork_bytes(img);
                }
            }
            _ => {}
        }
    }
}

fn decode_id3_text(payload: &[u8]) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    let enc = payload[0];
    let body = &payload[1..];
    let text = match enc {
        0 => body.iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).collect::<String>(),
        1 => {
            let (be, slice) = if body.starts_with(&[0xFE, 0xFF]) {
                (true, &body[2..])
            } else if body.starts_with(&[0xFF, 0xFE]) {
                (false, &body[2..])
            } else {
                (false, body)
            };
            let units: Vec<u16> = slice
                .chunks_exact(2)
                .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
                .take_while(|&u| u != 0)
                .collect();
            String::from_utf16_lossy(&units)
        }
        2 => {
            let units: Vec<u16> =
                body.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
            String::from_utf16_lossy(&units)
        }
        _ => {
            let end = body.iter().position(|&b| b == 0).unwrap_or(body.len());
            String::from_utf8_lossy(&body[..end]).into_owned()
        }
    };
    let clean = text.trim().to_owned();
    (!clean.is_empty()).then_some(clean)
}

fn extract_apic_image(payload: &[u8]) -> Option<&[u8]> {
    if payload.len() < 16 {
        return None;
    }
    let enc = payload[0];
    let rest = &payload[1..];
    let mime_end = rest.iter().position(|&b| b == 0)?;
    let after_mime = rest.get(mime_end + 2..)?; // +1 NUL +1 picture_type
    let img = if enc == 1 || enc == 2 {
        // UTF-16 NUL-terminated description (2 zero bytes aligned on u16).
        let mut idx = 0;
        while idx + 1 < after_mime.len() {
            if after_mime[idx] == 0 && after_mime[idx + 1] == 0 {
                idx += 2;
                break;
            }
            idx += 2;
        }
        after_mime.get(idx..)?
    } else {
        let desc_end = after_mime.iter().position(|&b| b == 0)?;
        after_mime.get(desc_end + 1..)?
    };
    (!img.is_empty()).then_some(img)
}

// ============================================================================
// MP4 / M4A (`ftyp` / `moov` / `ilst`) Parser
// ============================================================================

fn read_mp4_file(file: &mut File, meta: &mut LocalFileMetadata) {
    let Ok(file_len) = file.metadata().map(|m| m.len()) else { return };
    let mut offset = 0u64;
    let mut hdr = [0u8; 16];
    for _ in 0..64 {
        if offset + 8 > file_len || file.seek(SeekFrom::Start(offset)).is_err() {
            break;
        }
        if file.read_exact(&mut hdr[..8]).is_err() {
            break;
        }
        let sz32 = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
        let kind = [hdr[4], hdr[5], hdr[6], hdr[7]];
        let (box_size, hdr_size) = if sz32 == 1 {
            if file.read_exact(&mut hdr[8..16]).is_err() {
                break;
            }
            (u64::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11], hdr[12], hdr[13], hdr[14], hdr[15]]), 16u64)
        } else if sz32 == 0 {
            (file_len - offset, 8u64)
        } else {
            (sz32, 8u64)
        };
        if box_size < hdr_size {
            break;
        }
        let body_len = box_size - hdr_size;
        if &kind == b"moov" && body_len <= MAX_TAG_READ_BYTES as u64 {
            let mut moov = vec![0u8; body_len as usize];
            if file.read_exact(&mut moov).is_ok() {
                parse_mp4_boxes(&moov, meta);
            }
            break;
        }
        offset = offset.saturating_add(box_size);
    }
}

pub(crate) fn parse_mp4_boxes(buf: &[u8], meta: &mut LocalFileMetadata) {
    let mut pos = 0usize;
    while pos + 8 <= buf.len() {
        let sz = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        let kind = &buf[pos + 4..pos + 8];
        let box_len = if sz == 0 { buf.len() - pos } else { sz };
        if box_len < 8 || pos + box_len > buf.len() {
            break;
        }
        let body = &buf[pos + 8..pos + box_len];
        pos += box_len;

        match kind {
            b"udta" | b"trak" | b"mdia" | b"minf" | b"stbl" => parse_mp4_boxes(body, meta),
            b"meta" if body.len() > 4 => parse_mp4_boxes(&body[4..], meta),
            b"ilst" => parse_mp4_ilst(body, meta),
            b"mdhd" if body.len() >= 24 => {
                let ver = body[0];
                if ver == 0 {
                    let ts = u32::from_be_bytes([body[12], body[13], body[14], body[15]]);
                    let dur = u32::from_be_bytes([body[16], body[17], body[18], body[19]]);
                    if ts > 0 && dur > 0 {
                        meta.duration_secs = Some(f64::from(dur) / f64::from(ts));
                    }
                } else if ver == 1 && body.len() >= 32 {
                    let ts = u32::from_be_bytes([body[20], body[21], body[22], body[23]]);
                    let dur = u64::from_be_bytes([
                        body[24], body[25], body[26], body[27], body[28], body[29], body[30], body[31],
                    ]);
                    if ts > 0 && dur > 0 {
                        meta.duration_secs = Some(dur as f64 / f64::from(ts));
                    }
                }
            }
            b"stsd" if body.len() >= 16 => {
                let entry_type = &body[12..16];
                match entry_type {
                    b"alac" => meta.codec = Some("ALAC"),
                    b"mp4a" => meta.codec = Some("AAC"),
                    b"fLaC" => meta.codec = Some("FLAC"),
                    b"Opus" => meta.codec = Some("OPUS"),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn parse_mp4_ilst(buf: &[u8], meta: &mut LocalFileMetadata) {
    let mut pos = 0usize;
    while pos + 8 <= buf.len() {
        let sz = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        if sz < 8 || pos + sz > buf.len() {
            break;
        }
        let item_id = &buf[pos + 4..pos + 8];
        let item_body = &buf[pos + 8..pos + sz];
        pos += sz;

        let Some(data_payload) = extract_mp4_data_atom(item_body) else { continue };
        match item_id {
            b"\xa9nam" => {
                let s = String::from_utf8_lossy(data_payload).trim().to_owned();
                if !s.is_empty() {
                    meta.title = Some(s);
                }
            }
            b"\xa9ART" => {
                let s = String::from_utf8_lossy(data_payload).trim().to_owned();
                if !s.is_empty() {
                    meta.artist = Some(s);
                }
            }
            b"aART" if meta.artist.is_none() => {
                let s = String::from_utf8_lossy(data_payload).trim().to_owned();
                if !s.is_empty() {
                    meta.artist = Some(s);
                }
            }
            b"\xa9alb" => {
                let s = String::from_utf8_lossy(data_payload).trim().to_owned();
                if !s.is_empty() {
                    meta.album = Some(s);
                }
            }
            b"trkn" if data_payload.len() >= 4 => {
                let tn = u16::from_be_bytes([data_payload[2], data_payload[3]]) as u32;
                if tn > 0 {
                    meta.track_number = Some(tn);
                }
                if data_payload.len() >= 6 {
                    let tc = u16::from_be_bytes([data_payload[4], data_payload[5]]) as u32;
                    if tc > 0 {
                        meta.track_count = Some(tc);
                    }
                }
            }
            b"covr" if meta.artwork.is_none() => {
                meta.artwork = decode_artwork_bytes(data_payload);
            }
            _ => {}
        }
    }
}

fn extract_mp4_data_atom(buf: &[u8]) -> Option<&[u8]> {
    let mut pos = 0usize;
    while pos + 16 <= buf.len() {
        let sz = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        if sz < 16 || pos + sz > buf.len() {
            break;
        }
        if &buf[pos + 4..pos + 8] == b"data" {
            return Some(&buf[pos + 16..pos + sz]);
        }
        pos += sz;
    }
    None
}

fn parse_slash_pair(text: &str) -> (Option<u32>, Option<u32>) {
    if let Some((a, b)) = text.split_once('/') {
        (a.trim().parse::<u32>().ok().filter(|&n| n > 0), b.trim().parse::<u32>().ok().filter(|&n| n > 0))
    } else {
        (text.trim().parse::<u32>().ok().filter(|&n| n > 0), None)
    }
}

// ============================================================================
// Windows VLC Recents & MusicBee Library Path Helpers
// ============================================================================

#[cfg(target_os = "windows")]
pub(crate) fn resolve_vlc_recent_file(title: &str, artist: &str) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let ini_path = PathBuf::from(appdata).join("vlc").join("vlc-qt-interface.ini");
    let content = std::fs::read_to_string(ini_path).ok()?;
    let title_l = title.to_ascii_lowercase();
    let artist_l = artist.to_ascii_lowercase();

    for line in content.lines() {
        let Some(rest) = line.trim().strip_prefix("list=") else { continue };
        let mut first_audio: Option<PathBuf> = None;
        for item in rest.split(',').take(16) {
            let Some(p) = file_url_to_path(item) else { continue };
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else { continue };
            if codec_from_extension(ext).is_none() || !p.exists() {
                continue;
            }
            if first_audio.is_none() {
                first_audio = Some(p.clone());
            }
            let stem_l = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            let full_l = p.to_string_lossy().to_ascii_lowercase();
            if (!title_l.is_empty() && stem_l.contains(&title_l))
                || (!artist_l.is_empty()
                    && !title_l.is_empty()
                    && full_l.contains(&artist_l)
                    && full_l.contains(&title_l))
            {
                return Some(p);
            }
        }
        // VLC prepends the most recently opened item at index 0 of `RecentsMRL`.
        if let Some(p) = first_audio {
            let meta = probe_local_audio_file(&p);
            if meta.title.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(title)) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub(crate) fn resolve_musicbee_local_file(title: &str, artist: &str) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    if let Some(appdata) = std::env::var_os("APPDATA") {
        let ini_path = PathBuf::from(appdata).join("MusicBee").join("MusicBee3Settings.ini");
        if let Ok(xml) = std::fs::read_to_string(&ini_path) {
            // Check `<PlayerLastTrackUrl>` first!
            if let Some(last) = extract_xml_tag(&xml, "PlayerLastTrackUrl") {
                let p = PathBuf::from(&last);
                if p.exists() && file_matches_track(&p, title, artist) {
                    return Some(p);
                }
                if let Some(dir) = p.parent()
                    && dir.exists()
                {
                    roots.push(dir.to_path_buf());
                }
            }
            if let Some(lib) = extract_xml_tag(&xml, "ENV_LibPath") {
                let p = PathBuf::from(lib);
                if p.exists() {
                    roots.push(p);
                }
            }
        }
    }

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let music = PathBuf::from(profile).join("Music");
        if music.exists() {
            roots.push(music);
        }
    }

    let mut budget = 2500usize;
    for root in roots {
        if let Some(found) = search_music_tree(&root, title, artist, 0, &mut budget) {
            return Some(found);
        }
        if budget == 0 {
            break;
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = start + xml[start..].find(&close)?;
    let raw = xml[start..end].trim();
    if raw.is_empty() {
        return None;
    }
    Some(
        raw.replace("&amp;", "&")
            .replace("&apos;", "'")
            .replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">"),
    )
}

#[cfg(target_os = "windows")]
fn file_matches_track(path: &Path, title: &str, artist: &str) -> bool {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let title_l = title.to_ascii_lowercase();
    if title_l.is_empty() || !stem.contains(&title_l) {
        return false;
    }
    if artist.is_empty() {
        return true;
    }
    let artist_l = artist.to_ascii_lowercase();
    let full = path.to_string_lossy().to_ascii_lowercase();
    if full.contains(&artist_l) {
        return true;
    }
    // Compilation / soundtrack folders (e.g. `Eidos Interactive\A Tribute To Lara Croft\02 Dark & Long.m4a`)
    // store the artist inside the embedded tag rather than the folder path.
    probe_local_audio_file(path).artist.is_some_and(|a| a.to_ascii_lowercase().contains(&artist_l))
}

#[cfg(target_os = "windows")]
fn search_music_tree(dir: &Path, title: &str, artist: &str, depth: u8, budget: &mut usize) -> Option<PathBuf> {
    if depth > 4 || *budget == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    let artist_l = artist.to_ascii_lowercase();

    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str())
                && codec_from_extension(ext).is_some()
                && file_matches_track(&path, title, artist)
            {
                return Some(path);
            }
        } else if ft.is_dir() {
            subdirs.push(path);
        }
    }

    // Prioritise subdirectories matching the artist name first so big libraries match in <20 entries!
    if !artist_l.is_empty() {
        subdirs.sort_by_key(|d| {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            u8::from(!name.contains(&artist_l))
        });
    }

    for sub in subdirs {
        if let Some(found) = search_music_tree(&sub, title, artist, depth + 1, budget) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_vlc_file_urls_on_unix_and_windows() {
        assert_eq!(
            file_url_to_path("file:///Users/luke/Music/02%20Dark%20%26%20Long.m4a"),
            Some(PathBuf::from("/Users/luke/Music/02 Dark & Long.m4a"))
        );
        assert_eq!(
            file_url_to_path("file:///C:/Users/Luke/Music/02%20Dark%20%26%20Long.m4a"),
            Some(PathBuf::from("C:/Users/Luke/Music/02 Dark & Long.m4a"))
        );
        assert_eq!(file_url_to_path("https://stream.example.com/live.aac"), None);
    }

    #[test]
    fn parses_musicbee_and_vlc_window_titles_and_rejects_dialogs() {
        // Exact live titles observed on Windows 11 (`192.168.1.6`) for MusicBee 3.5 & VLC 3.0.24:
        assert_eq!(
            parse_player_window_title("musicbee.exe", "Underworld - Dark & Long - MusicBee"),
            Some(ParsedWindowTrack {
                app: "MusicBee",
                title: "Dark & Long".into(),
                artist: "Underworld".into(),
                album: String::new(),
                track_number: None,
                codec: "MP3",
            })
        );
        // Reject MusicBee modal dialogs (`Confirmation`), helper hooks, and idle window:
        assert_eq!(parse_player_window_title("musicbee.exe", "Confirmation"), None);
        assert_eq!(parse_player_window_title("musicbee.exe", "MusicBee"), None);
        assert_eq!(parse_player_window_title("musicbee.exe", "GDI+ Window (MusicBee.exe)"), None);

        assert_eq!(
            parse_player_window_title("vlc.exe", "Underworld - Dark & Long - VLC media player"),
            Some(ParsedWindowTrack {
                app: "VLC",
                title: "Dark & Long".into(),
                artist: "Underworld".into(),
                album: String::new(),
                track_number: None,
                codec: "MP3",
            })
        );
        assert_eq!(
            parse_player_window_title("vlc.exe", "02 - Aphex Twin - Alberto Balsalm.flac - VLC media player"),
            Some(ParsedWindowTrack {
                app: "VLC",
                title: "Alberto Balsalm".into(),
                artist: "Aphex Twin".into(),
                album: String::new(),
                track_number: Some(2),
                codec: "FLAC",
            })
        );
        assert_eq!(parse_player_window_title("vlc.exe", "VLC media player"), None);
        assert_eq!(parse_player_window_title("vlc.exe", "VLC ghk 3.0.24"), None);
    }

    #[test]
    fn parses_id3v2_and_vorbis_comment_blocks() {
        // Build a synthetic ID3v2.3 buffer with TIT2 + TPE1 + TALB + TRCK.
        let mut frames = Vec::new();
        for (id, text) in [
            (*b"TIT2", "Dark & Long"),
            (*b"TPE1", "Underworld"),
            (*b"TALB", "A Tribute To Lara Croft"),
            (*b"TRCK", "2/7"),
        ] {
            frames.extend_from_slice(&id);
            let len = (1 + text.len()) as u32;
            frames.extend_from_slice(&len.to_be_bytes());
            frames.extend_from_slice(&[0, 0]); // flags
            frames.push(3); // UTF-8
            frames.extend_from_slice(text.as_bytes());
        }
        let mut meta = LocalFileMetadata::default();
        parse_id3_frames(&frames, 3, 0, &mut meta);
        assert_eq!(meta.title.as_deref(), Some("Dark & Long"));
        assert_eq!(meta.artist.as_deref(), Some("Underworld"));
        assert_eq!(meta.album.as_deref(), Some("A Tribute To Lara Croft"));
        assert_eq!(meta.track_number, Some(2));
        assert_eq!(meta.track_count, Some(7));

        // Synthetic FLAC Vorbis Comment block:
        let mut vc = Vec::new();
        vc.extend_from_slice(&4u32.to_le_bytes());
        vc.extend_from_slice(b"psvl");
        let tags = ["TITLE=Down In It", "ARTIST=Nine Inch Nails", "ALBUM=Pretty Hate Machine", "TRACKNUMBER=1/10"];
        vc.extend_from_slice(&(tags.len() as u32).to_le_bytes());
        for t in tags {
            vc.extend_from_slice(&(t.len() as u32).to_le_bytes());
            vc.extend_from_slice(t.as_bytes());
        }
        let mut fmeta = LocalFileMetadata::default();
        parse_vorbis_comments(&vc, &mut fmeta);
        assert_eq!(fmeta.title.as_deref(), Some("Down In It"));
        assert_eq!(fmeta.artist.as_deref(), Some("Nine Inch Nails"));
        assert_eq!(fmeta.album.as_deref(), Some("Pretty Hate Machine"));
        assert_eq!(fmeta.track_number, Some(1));
        assert_eq!(fmeta.track_count, Some(10));
    }
}
