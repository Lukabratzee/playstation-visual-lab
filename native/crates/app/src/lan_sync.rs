//! Non-blocking UDP LAN Broadcaster & Receiver for Living-Room TV Visualiser Sync.
//!
//! Sends and receives compact `PSVL` (60 Hz spectrum + Now Playing metadata) and
//! `PSVA` (64x64 RGBA8 cover-art chunks) datagrams on UDP port `5053` using both
//! IPv4 subnet broadcast (`255.255.255.255:5053`) and local multicast (`239.80.83.86:5053`).

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::imageops::FilterType;
use psvl_core::SpectrumFrame;
use psvl_core::lan_packet::{
    ART_CHUNK_BYTES, ART_CHUNK_COUNT, ART_TILE_DIM, LAN_MULTICAST_IPV4, LAN_SYNC_PORT, LanArtChunk, LanDatagram,
    LanSyncPacket, LanTrackMeta, decode_datagram, fnv1a_64, split_art_tile_64,
};

use crate::now_playing::{ArtworkImage, NowPlayingTrack};

const STALE_LAN_TIMEOUT: Duration = Duration::from_millis(650);

/// Non-blocking 60 Hz LAN broadcaster owned by the desktop visualiser or `--lan-relay` daemon.
pub struct LanBroadcaster {
    socket: UdpSocket,
    bcast_addr: SocketAddrV4,
    mcast_addr: SocketAddrV4,
    target_override: Option<SocketAddrV4>,
    seq: u64,
    cached_art_key: String,
    cached_art_hash: u64,
    cached_art_chunks: Option<[LanArtChunk; ART_CHUNK_COUNT]>,
    next_art_chunk: usize,
    frame_counter: u64,
}

impl LanBroadcaster {
    pub fn bind(target_override: Option<SocketAddrV4>) -> Result<Self, String> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|e| format!("failed to open LAN broadcast UDP socket: {e}"))?;
        let _ = socket.set_broadcast(true);
        let _ = socket.set_nonblocking(true);
        let _ = socket.set_multicast_ttl_v4(2);
        let mcast_ip =
            Ipv4Addr::new(LAN_MULTICAST_IPV4[0], LAN_MULTICAST_IPV4[1], LAN_MULTICAST_IPV4[2], LAN_MULTICAST_IPV4[3]);

        Ok(Self {
            socket,
            bcast_addr: SocketAddrV4::new(Ipv4Addr::BROADCAST, LAN_SYNC_PORT),
            mcast_addr: SocketAddrV4::new(mcast_ip, LAN_SYNC_PORT),
            target_override,
            seq: 0,
            cached_art_key: String::new(),
            cached_art_hash: 0,
            cached_art_chunks: None,
            next_art_chunk: 0,
            frame_counter: 0,
        })
    }

    pub fn send_frame(&mut self, spectrum: &SpectrumFrame, track: Option<&NowPlayingTrack>) {
        self.seq = self.seq.wrapping_add(1);
        self.frame_counter = self.frame_counter.wrapping_add(1);

        let lan_track = track.map(|t| {
            if self.cached_art_key != t.track_key {
                self.cached_art_key.clone_from(&t.track_key);
                self.next_art_chunk = 0;
                if let Some(ref art) = t.artwork
                    && let Some(rgba64) = downscale_artwork_64(art)
                {
                    let h = fnv1a_64(&rgba64);
                    self.cached_art_hash = h;
                    self.cached_art_chunks = split_art_tile_64(h, &rgba64);
                } else {
                    self.cached_art_hash = 0;
                    self.cached_art_chunks = None;
                }
            }

            LanTrackMeta {
                source_app: t.source_app.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                codec: t.codec.clone().unwrap_or_else(|| "AAC".to_owned()),
                track_number: t.track_number,
                track_count: t.track_count,
                duration_secs: t.duration_secs,
                position_secs: t.live_position_secs(Instant::now()),
                is_playing: t.is_playing,
                art_hash: self.cached_art_hash,
            }
        });

        let pkt = LanSyncPacket { seq: self.seq, spectrum: spectrum.clone(), track: lan_track };
        let bytes = pkt.encode();
        self.transmit(&bytes);

        // Trickle 1 cover-art chunk every 4 frames (~15 chunks/sec -> full 64x64 cover arrives in ~1s
        // and continuously refreshes for newly opened TVs on the LAN with <15 KB/s overhead).
        if self.frame_counter.is_multiple_of(4)
            && let Some(ref chunks) = self.cached_art_chunks
        {
            let chunk_bytes = chunks[self.next_art_chunk % ART_CHUNK_COUNT].encode();
            self.transmit(&chunk_bytes);
            self.next_art_chunk = (self.next_art_chunk + 1) % ART_CHUNK_COUNT;
        }
    }

    fn transmit(&self, bytes: &[u8]) {
        if let Some(target) = self.target_override {
            let _ = self.socket.send_to(bytes, target);
        } else {
            let _ = self.socket.send_to(bytes, self.mcast_addr);
            let _ = self.socket.send_to(bytes, self.bcast_addr);
        }
    }
}

fn downscale_artwork_64(art: &ArtworkImage) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(art.width, art.height, art.rgba.clone())?;
    let small = image::imageops::resize(&img, ART_TILE_DIM, ART_TILE_DIM, FilterType::Triangle);
    Some(small.into_raw())
}

struct PartialArt {
    art_hash: u64,
    received_mask: u16,
    rgba: Vec<u8>,
}

/// Non-blocking UDP listener on port `5053` for receiving live spectrum & Now Playing packets.
pub struct LanReceiver {
    socket: UdpSocket,
    last_seq: u64,
    last_received: Option<Instant>,
    sender_label: String,
    latest_spectrum: SpectrumFrame,
    latest_track: Option<NowPlayingTrack>,
    assembled_art: Option<(u64, Arc<ArtworkImage>)>,
    partial_art: Option<PartialArt>,
}

impl LanReceiver {
    pub fn bind(port: u16) -> Result<Self, String> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))
            .map_err(|e| format!("failed to bind LAN Sync UDP port {port}: {e}"))?;
        let _ = socket.set_nonblocking(true);
        let mcast_ip =
            Ipv4Addr::new(LAN_MULTICAST_IPV4[0], LAN_MULTICAST_IPV4[1], LAN_MULTICAST_IPV4[2], LAN_MULTICAST_IPV4[3]);
        let _ = socket.join_multicast_v4(&mcast_ip, &Ipv4Addr::UNSPECIFIED);

        Ok(Self {
            socket,
            last_seq: 0,
            last_received: None,
            sender_label: format!("LAN Sync (UDP :{port}, waiting for sender...)"),
            latest_spectrum: SpectrumFrame::silent(0.0),
            latest_track: None,
            assembled_art: None,
            partial_art: None,
        })
    }

    /// Drain all queued UDP packets and return the freshest analysed [`SpectrumFrame`].
    pub fn poll(&mut self, clock_time: f64) -> (&SpectrumFrame, Option<&NowPlayingTrack>, &str) {
        let mut buf = [0u8; 1500];
        while let Ok((len, src_addr)) = self.socket.recv_from(&mut buf) {
            let Some(dgram) = decode_datagram(&buf[..len]) else { continue };
            match dgram {
                LanDatagram::Art(chunk) => self.ingest_art_chunk(&chunk),
                LanDatagram::Frame(pkt) => {
                    // Accept wrap-around or new sender restarts (>120 packets behind).
                    if self.last_received.is_none()
                        || pkt.seq > self.last_seq
                        || self.last_seq.saturating_sub(pkt.seq) > 120
                    {
                        self.last_seq = pkt.seq;
                        let now = Instant::now();
                        self.last_received = Some(now);
                        self.sender_label = format!("LAN Sync: {}", src_addr.ip());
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
                            NowPlayingTrack {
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

        if self.last_received.is_none_or(|t| t.elapsed() > STALE_LAN_TIMEOUT) {
            self.latest_spectrum = SpectrumFrame::silent(clock_time);
        } else {
            self.latest_spectrum.timestamp = clock_time;
        }

        (&self.latest_spectrum, self.latest_track.as_ref(), &self.sender_label)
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
                self.partial_art.as_mut().expect("just set")
            }
        };

        let idx = usize::from(chunk.chunk_index);
        let offset = idx * ART_CHUNK_BYTES;
        partial.rgba[offset..offset + ART_CHUNK_BYTES].copy_from_slice(&chunk.rgba_slice);
        partial.received_mask |= 1u16 << idx;

        if partial.received_mask == u16::MAX {
            let art = Arc::new(ArtworkImage {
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
