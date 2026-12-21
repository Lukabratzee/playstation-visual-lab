//! Compact, MTU-safe binary UDP packet codec for PlayStation Visual Lab LAN Sync.
//!
//! Pure data serialization (no OS socket types, honouring ADR-002) shared across
//! macOS, Windows, Linux/Raspberry Pi, Android TV (Sony Bravia), and tvOS (Apple TV).
//!
//! - **`PSVL` (Spectrum + Now Playing packet, ~380-620 bytes @ 60 Hz):**
//!   Carries 16 FFT bands, 64 PCM waveform samples, `[bass, mid, high, rms]`, and
//!   active track metadata (`app`, `title`, `artist`, `album`, `codec`, `track X/Y`,
//!   `position / duration`). Fits inside a single unfragmented Wi-Fi UDP datagram.
//! - **`PSVA` (Cover-art tile chunk, 1,040 bytes x 16 chunks = 64x64 RGBA8):**
//!   Streams a crisp 64x64 RGBA album cover thumbnail across 16 tiny MTU-safe chunks
//!   whenever a track changes, requiring zero HTTP ports or firewall rules.

use crate::SpectrumFrame;

/// Default UDP port for PlayStation Visual Lab LAN Broadcast / Multicast Sync.
pub const LAN_SYNC_PORT: u16 = 5053;
/// Local IPv4 administratively-scoped multicast group (`239.80.83.86` = `"PSV"`).
pub const LAN_MULTICAST_IPV4: [u8; 4] = [239, 80, 83, 86];

pub const ART_TILE_DIM: u32 = 64;
pub const ART_CHUNK_COUNT: usize = 16;
pub const ART_CHUNK_BYTES: usize = 1024; // 16 * 1024 = 16,384 = 64 * 64 * 4 RGBA8

const MAGIC_FRAME: &[u8; 4] = b"PSVL";
const MAGIC_ART: &[u8; 4] = b"PSVA";
const WIRE_VERSION: u8 = 1;
const MAX_TEXT_BYTES: usize = 120;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LanTrackMeta {
    pub source_app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub codec: String,
    pub track_number: Option<u32>,
    pub track_count: Option<u32>,
    pub duration_secs: Option<f64>,
    pub position_secs: Option<f64>,
    pub is_playing: bool,
    /// Stable 64-bit hash of the track's cover art (`0` when no artwork is available).
    pub art_hash: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LanSyncPacket {
    pub seq: u64,
    pub spectrum: SpectrumFrame,
    pub track: Option<LanTrackMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanArtChunk {
    pub art_hash: u64,
    pub chunk_index: u8,
    pub rgba_slice: [u8; ART_CHUNK_BYTES],
}

#[derive(Clone, Debug, PartialEq)]
pub enum LanDatagram {
    Frame(Box<LanSyncPacket>),
    Art(Box<LanArtChunk>),
}

/// FNV-1a 64-bit hash for track keys & artwork deduplication.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    if h == 0 { 1 } else { h }
}

impl LanSyncPacket {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(640);
        out.extend_from_slice(MAGIC_FRAME);
        out.push(WIRE_VERSION);

        let mut flags = 0u8;
        if self.spectrum.silent {
            flags |= 1;
        }
        if let Some(ref tr) = self.track {
            flags |= 2;
            if tr.is_playing {
                flags |= 4;
            }
        }
        out.push(flags);
        out.extend_from_slice(&0u16.to_le_bytes());

        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.spectrum.timestamp.to_le_bytes());

        for v in [self.spectrum.bass, self.spectrum.mid, self.spectrum.high, self.spectrum.rms] {
            out.extend_from_slice(&clean_f32(v).to_le_bytes());
        }
        for &b in &self.spectrum.bands {
            out.extend_from_slice(&clean_f32(b).to_le_bytes());
        }
        for &w in &self.spectrum.waveform {
            out.extend_from_slice(&clean_signed_f32(w).to_le_bytes());
        }

        if let Some(ref tr) = self.track {
            let dur = tr.duration_secs.unwrap_or(-1.0) as f32;
            let pos = tr.position_secs.unwrap_or(-1.0) as f32;
            let tn = tr.track_number.unwrap_or(0).min(u32::from(u16::MAX)) as u16;
            let tc = tr.track_count.unwrap_or(0).min(u32::from(u16::MAX)) as u16;
            out.extend_from_slice(&dur.to_le_bytes());
            out.extend_from_slice(&pos.to_le_bytes());
            out.extend_from_slice(&tn.to_le_bytes());
            out.extend_from_slice(&tc.to_le_bytes());
            out.extend_from_slice(&tr.art_hash.to_le_bytes());
            write_short_str(&mut out, &tr.source_app);
            write_short_str(&mut out, &tr.title);
            write_short_str(&mut out, &tr.artist);
            write_short_str(&mut out, &tr.album);
            write_short_str(&mut out, &tr.codec);
        }

        out
    }
}

impl LanArtChunk {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + ART_CHUNK_BYTES);
        out.extend_from_slice(MAGIC_ART);
        out.push(WIRE_VERSION);
        out.push(self.chunk_index);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.art_hash.to_le_bytes());
        out.extend_from_slice(&self.rgba_slice);
        out
    }
}

/// Split a `64x64` RGBA8 image (`16,384` bytes) into 16 MTU-safe UDP datagrams.
pub fn split_art_tile_64(art_hash: u64, rgba_64x64: &[u8]) -> Option<[LanArtChunk; ART_CHUNK_COUNT]> {
    if rgba_64x64.len() != ART_CHUNK_COUNT * ART_CHUNK_BYTES {
        return None;
    }
    let chunks = std::array::from_fn(|idx| {
        let mut slice = [0u8; ART_CHUNK_BYTES];
        let start = idx * ART_CHUNK_BYTES;
        slice.copy_from_slice(&rgba_64x64[start..start + ART_CHUNK_BYTES]);
        LanArtChunk { art_hash, chunk_index: idx as u8, rgba_slice: slice }
    });
    Some(chunks)
}

pub fn decode_datagram(buf: &[u8]) -> Option<LanDatagram> {
    if buf.len() < 16 {
        return None;
    }
    let magic = &buf[0..4];
    let version = buf[4];
    if version != WIRE_VERSION {
        return None;
    }

    if magic == MAGIC_ART {
        if buf.len() != 16 + ART_CHUNK_BYTES {
            return None;
        }
        let chunk_index = buf[5];
        if usize::from(chunk_index) >= ART_CHUNK_COUNT {
            return None;
        }
        let art_hash = u64::from_le_bytes(buf[8..16].try_into().ok()?);
        let mut rgba_slice = [0u8; ART_CHUNK_BYTES];
        rgba_slice.copy_from_slice(&buf[16..16 + ART_CHUNK_BYTES]);
        return Some(LanDatagram::Art(Box::new(LanArtChunk { art_hash, chunk_index, rgba_slice })));
    }

    if magic != MAGIC_FRAME {
        return None;
    }

    // Header (8) + seq (8) + timestamp (8) + 4 floats (16) + 16 bands (64) + 64 wave (256) = 360 bytes min.
    if buf.len() < 360 {
        return None;
    }
    let flags = buf[5];
    let silent = (flags & 1) != 0;
    let has_track = (flags & 2) != 0;
    let track_playing = (flags & 4) != 0;

    let seq = u64::from_le_bytes(buf[8..16].try_into().ok()?);
    let timestamp = clean_f64(f64::from_le_bytes(buf[16..24].try_into().ok()?));

    let mut pos = 24usize;
    let bass = clean_f32(read_f32(buf, &mut pos)?);
    let mid = clean_f32(read_f32(buf, &mut pos)?);
    let high = clean_f32(read_f32(buf, &mut pos)?);
    let rms = clean_f32(read_f32(buf, &mut pos)?);

    let mut bands = [0.0_f32; 16];
    for b in &mut bands {
        *b = clean_f32(read_f32(buf, &mut pos)?);
    }
    let mut waveform = [0.0_f32; 64];
    for w in &mut waveform {
        *w = clean_signed_f32(read_f32(buf, &mut pos)?);
    }

    let track = if has_track {
        if pos + 20 > buf.len() {
            return None;
        }
        let dur_raw = read_f32(buf, &mut pos)?;
        let pos_raw = read_f32(buf, &mut pos)?;
        let tn = u16::from_le_bytes(buf[pos..pos + 2].try_into().ok()?);
        pos += 2;
        let tc = u16::from_le_bytes(buf[pos..pos + 2].try_into().ok()?);
        pos += 2;
        let art_hash = u64::from_le_bytes(buf[pos..pos + 8].try_into().ok()?);
        pos += 8;

        let source_app = read_short_str(buf, &mut pos)?;
        let title = read_short_str(buf, &mut pos)?;
        let artist = read_short_str(buf, &mut pos)?;
        let album = read_short_str(buf, &mut pos)?;
        let codec = read_short_str(buf, &mut pos)?;

        Some(LanTrackMeta {
            source_app,
            title,
            artist,
            album,
            codec,
            track_number: (tn > 0).then_some(u32::from(tn)),
            track_count: (tc > 0).then_some(u32::from(tc)),
            duration_secs: (dur_raw.is_finite() && dur_raw > 0.0).then_some(f64::from(dur_raw)),
            position_secs: (pos_raw.is_finite() && pos_raw >= 0.0).then_some(f64::from(pos_raw)),
            is_playing: track_playing,
            art_hash,
        })
    } else {
        None
    };

    Some(LanDatagram::Frame(Box::new(LanSyncPacket {
        seq,
        spectrum: SpectrumFrame { timestamp, bins: Vec::new(), bands, waveform, bass, mid, high, rms, silent },
        track,
    })))
}

fn clean_f32(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

fn clean_signed_f32(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }
}

fn clean_f64(v: f64) -> f64 {
    if v.is_finite() && v >= 0.0 { v } else { 0.0 }
}

fn read_f32(buf: &[u8], pos: &mut usize) -> Option<f32> {
    let bytes: [u8; 4] = buf.get(*pos..*pos + 4)?.try_into().ok()?;
    *pos += 4;
    Some(f32::from_le_bytes(bytes))
}

fn write_short_str(out: &mut Vec<u8>, s: &str) {
    let mut end = s.len().min(MAX_TEXT_BYTES);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    out.push(end as u8);
    out.extend_from_slice(&s.as_bytes()[..end]);
}

fn read_short_str(buf: &[u8], pos: &mut usize) -> Option<String> {
    let len = usize::from(*buf.get(*pos)?);
    *pos += 1;
    let slice = buf.get(*pos..*pos + len)?;
    *pos += len;
    Some(String::from_utf8_lossy(slice).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_spectrum_and_now_playing_packet() {
        let mut spec = SpectrumFrame::silent(12.5);
        spec.silent = false;
        spec.bass = 0.75;
        spec.mid = 0.50;
        spec.high = 0.25;
        spec.rms = 0.42;
        spec.bands[0] = 0.9;
        spec.waveform[32] = -0.65;

        let pkt = LanSyncPacket {
            seq: 99,
            spectrum: spec,
            track: Some(LanTrackMeta {
                source_app: "Apple Music".into(),
                title: "Dark & Long".into(),
                artist: "Underworld".into(),
                album: "A Tribute To Lara Croft".into(),
                codec: "ALAC".into(),
                track_number: Some(2),
                track_count: Some(7),
                duration_secs: Some(249.0),
                position_secs: Some(45.5),
                is_playing: true,
                art_hash: 0x1234_5678,
            }),
        };

        let bytes = pkt.encode();
        assert!(bytes.len() < 1200, "datagram must stay MTU-safe ({} bytes)", bytes.len());
        match decode_datagram(&bytes) {
            Some(LanDatagram::Frame(decoded)) => {
                assert_eq!(decoded.seq, 99);
                assert!((decoded.spectrum.bass - 0.75).abs() < 1e-6);
                assert!((decoded.spectrum.waveform[32] + 0.65).abs() < 1e-6);
                let tr = decoded.track.expect("track present");
                assert_eq!(tr.source_app, "Apple Music");
                assert_eq!(tr.title, "Dark & Long");
                assert_eq!(tr.codec, "ALAC");
                assert_eq!(tr.track_number, Some(2));
                assert!(tr.is_playing);
            }
            other => panic!("unexpected decode: {other:?}"),
        }
    }

    #[test]
    fn roundtrips_64x64_cover_art_chunks() {
        let img = vec![0xAB_u8; ART_CHUNK_COUNT * ART_CHUNK_BYTES];
        let chunks = split_art_tile_64(0xCAFE_BABE, &img).expect("16 chunks");
        let encoded = chunks[7].encode();
        match decode_datagram(&encoded) {
            Some(LanDatagram::Art(c)) => {
                assert_eq!(c.art_hash, 0xCAFE_BABE);
                assert_eq!(c.chunk_index, 7);
                assert_eq!(c.rgba_slice[0], 0xAB);
            }
            other => panic!("unexpected decode: {other:?}"),
        }
    }
}
