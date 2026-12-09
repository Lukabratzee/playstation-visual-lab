//! Zero-setup, zero-API-key cross-platform "Now Playing" media detector.
//!
//! Polls active OS media players on a background thread every ~1.2 s so the
//! 60 FPS render loop never blocks, and smoothly interpolates playback elapsed
//! time between polls while `is_playing` is true.
//!
//! - **Windows**: Native WinRT `GlobalSystemMediaTransportControlsSessionManager`
//!   (picks up Spotify, Apple Music, Windows Media Player, VLC, Tidal, Foobar2000,
//!   Chrome/Edge/Firefox YouTube & SoundCloud, etc. with album artwork).
//! - **macOS**: Non-intrusive JXA (`NSWorkspace.runningApplications` check first so
//!   closed apps are never launched) covering Spotify, Apple Music, VOX, Swinsian,
//!   VLC, plus active web-player tabs in Safari/Chrome/Brave/Arc, with per-track
//!   album artwork caching.
//! - **Linux**: MPRIS via `playerctl` if installed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use image::imageops::FilterType;

const POLL_INTERVAL: Duration = Duration::from_millis(1200);
const ARTWORK_MAX_PX: u32 = 160;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtworkImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct NowPlayingTrack {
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
    pub artwork: Option<Arc<ArtworkImage>>,
}

impl NowPlayingTrack {
    /// Smoothly interpolated playback position in seconds for 60 FPS progress bars.
    pub fn live_position_secs(&self, now: Instant) -> Option<f64> {
        let base = self.position_secs?;
        let pos =
            if self.is_playing { base + now.saturating_duration_since(self.sampled_at).as_secs_f64() } else { base };
        Some(match self.duration_secs {
            Some(dur) if dur > 0.0 => pos.clamp(0.0, dur),
            _ => pos.max(0.0),
        })
    }
}

/// Handle owned by the main thread; drops stop the background poller cleanly.
pub struct NowPlayingMonitor {
    latest: Arc<Mutex<Option<NowPlayingTrack>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl NowPlayingMonitor {
    pub fn spawn() -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let latest_bg = Arc::clone(&latest);
        let stop_bg = Arc::clone(&stop);

        let worker = thread::Builder::new()
            .name("psvl-now-playing".to_owned())
            .spawn(move || {
                let mut cached_art: Option<(String, Option<Arc<ArtworkImage>>)> = None;
                while !stop_bg.load(Ordering::Relaxed) {
                    let next = poll_once(&mut cached_art);
                    if let Ok(mut slot) = latest_bg.lock() {
                        *slot = next;
                    }
                    // Sleep in small slices so window shutdown never waits 1.2 s.
                    for _ in 0..12 {
                        if stop_bg.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(POLL_INTERVAL / 12);
                    }
                }
            })
            .ok();

        Self { latest, stop, worker }
    }

    pub fn current(&self) -> Option<NowPlayingTrack> {
        self.latest.lock().ok().and_then(|g| g.clone())
    }
}

impl Drop for NowPlayingMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

pub(crate) fn decode_artwork_bytes(bytes: &[u8]) -> Option<Arc<ArtworkImage>> {
    if bytes.len() < 16 {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img.resize_to_fill(ARTWORK_MAX_PX, ARTWORK_MAX_PX, FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(Arc::new(ArtworkImage { width, height, rgba: rgba.into_raw() }))
}

#[allow(dead_code)]
pub(crate) fn infer_codec_badge(kind_or_source: &str) -> &'static str {
    let lower = kind_or_source.to_ascii_lowercase();
    if lower.contains("apple lossless") || lower.contains("alac") {
        "ALAC"
    } else if lower.contains("flac") {
        "FLAC"
    } else if lower.contains("wav") || lower.contains("aiff") || lower.contains("pcm") {
        "PCM"
    } else if lower.contains("mpeg") || lower.contains("mp3") {
        "MP3"
    } else if lower.contains("ogg") || lower.contains("vorbis") || lower.contains("spotify") {
        "OGG"
    } else if lower.contains("opus") {
        "OPUS"
    } else {
        "AAC"
    }
}

#[allow(dead_code)]
pub(crate) fn friendly_windows_app_name(aumid: &str) -> (&'static str, &'static str) {
    let lower = aumid.to_ascii_lowercase();
    if lower.contains("spotify") {
        ("Spotify", "OGG")
    } else if lower.contains("applemusic") || lower.contains("itunes") {
        ("Apple Music", "AAC")
    } else if lower.contains("zunemusic") || lower.contains("wmplayer") || lower.contains("windows.media") {
        ("Windows Media Player", "AAC")
    } else if lower.contains("vlc") {
        ("VLC", "MP3")
    } else if lower.contains("foobar") {
        ("foobar2000", "FLAC")
    } else if lower.contains("tidal") {
        ("TIDAL", "FLAC")
    } else if lower.contains("musicbee") {
        ("MusicBee", "MP3")
    } else if lower.contains("chrome") {
        ("Google Chrome", "AAC")
    } else if lower.contains("msedge") || lower.contains("edge") {
        ("Microsoft Edge", "AAC")
    } else if lower.contains("firefox") {
        ("Firefox", "OPUS")
    } else {
        ("System Media", "AAC")
    }
}

#[derive(Default, Debug, PartialEq)]
pub(crate) struct RawKVTrack {
    pub app: String,
    pub state: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_num: Option<u32>,
    pub track_count: Option<u32>,
    pub duration_secs: Option<f64>,
    pub position_secs: Option<f64>,
    pub kind: String,
    pub art_url: String,
}

#[allow(dead_code)]
pub(crate) fn parse_kv_lines(output: &str) -> Option<RawKVTrack> {
    let mut raw = RawKVTrack::default();
    for line in output.lines() {
        let Some((k, v)) = line.split_once('\t') else { continue };
        let v = v.trim();
        match k.trim() {
            "APP" => raw.app = v.to_owned(),
            "STATE" => raw.state = v.to_owned(),
            "TITLE" => raw.title = v.to_owned(),
            "ARTIST" => raw.artist = v.to_owned(),
            "ALBUM" => raw.album = v.to_owned(),
            "TRACK_NUM" => raw.track_num = v.parse::<u32>().ok().filter(|&n| n > 0),
            "TRACK_COUNT" => raw.track_count = v.parse::<u32>().ok().filter(|&n| n > 0),
            "DURATION" => {
                if let Ok(mut d) = v.parse::<f64>()
                    && d.is_finite()
                    && d > 0.0
                {
                    // Spotify AppleScript reports track duration in milliseconds (e.g. 249000),
                    // whereas Apple Music / VLC / VOX report seconds (e.g. 249.0).
                    if raw.app.eq_ignore_ascii_case("Spotify") && d > 1800.0 {
                        d /= 1000.0;
                    }
                    raw.duration_secs = Some(d);
                }
            }
            "POSITION" => {
                if let Ok(p) = v.parse::<f64>()
                    && p.is_finite()
                    && p >= 0.0
                {
                    raw.position_secs = Some(p);
                }
            }
            "KIND" => raw.kind = v.to_owned(),
            "ART_URL" => raw.art_url = v.to_owned(),
            _ => {}
        }
    }
    if raw.title.is_empty() {
        return None;
    }
    Some(raw)
}

// ============================================================================
// macOS Backend (Non-intrusive JXA via NSWorkspace + per-track artwork cache)
// ============================================================================

#[cfg(target_os = "macos")]
const MACOS_JXA_PROBE: &str = r#"
ObjC.import('AppKit');
function clean(v) {
  if (v === undefined || v === null) return '';
  return String(v).replace(/[\r\n\t]+/g, ' ').trim();
}
function probe() {
  const running = new Set();
  const apps = $.NSWorkspace.sharedWorkspace.runningApplications;
  const count = apps.count;
  for (let i = 0; i < count; i++) {
    const bid = apps.objectAtIndex(i).bundleIdentifier;
    if (bid && !bid.isNil()) running.add(ObjC.unwrap(bid));
  }
  let best = null;
  function consider(candidate) {
    if (!candidate || !candidate.title) return;
    if (candidate.state === 'playing') { best = candidate; }
    else if (!best) { best = candidate; }
  }

  if (running.has('com.spotify.client')) {
    try {
      const sp = Application('Spotify');
      const st = clean(sp.playerState()).toLowerCase();
      if (st === 'playing' || st === 'paused') {
        const t = sp.currentTrack;
        consider({
          app: 'Spotify', state: st,
          title: clean(t.name()), artist: clean(t.artist()), album: clean(t.album()),
          trackNum: clean(t.trackNumber()), trackCount: '',
          dur: clean(t.duration()), pos: clean(sp.playerPosition()),
          kind: 'Spotify OGG', artUrl: clean(t.artworkUrl())
        });
      }
    } catch (e) {}
  }

  if ((!best || best.state !== 'playing') && running.has('com.apple.Music')) {
    try {
      const mu = Application('Music');
      const st = clean(mu.playerState()).toLowerCase();
      if (st === 'playing' || st === 'paused') {
        const t = mu.currentTrack;
        consider({
          app: 'Apple Music', state: st,
          title: clean(t.name()), artist: clean(t.artist()), album: clean(t.album()),
          trackNum: clean(t.trackNumber()), trackCount: clean(t.trackCount()),
          dur: clean(t.duration()), pos: clean(mu.playerPosition()),
          kind: clean(t.kind()), artUrl: 'apple-music://current'
        });
      }
    } catch (e) {}
  }

  if ((!best || best.state !== 'playing') && running.has('com.coppertino.Vox')) {
    try {
      const vx = Application('VOX');
      const st = vx.playerState() === 1 ? 'playing' : 'paused';
      const title = clean(vx.track());
      if (title) {
        consider({
          app: 'VOX', state: st,
          title: title, artist: clean(vx.artist()), album: clean(vx.album()),
          trackNum: '', trackCount: '',
          dur: clean(vx.totalTime()), pos: clean(vx.currentTime()),
          kind: 'FLAC', artUrl: ''
        });
      }
    } catch (e) {}
  }

  if ((!best || best.state !== 'playing') && running.has('org.videolan.vlc')) {
    try {
      const vlc = Application('VLC');
      const title = clean(vlc.nameOfCurrentItem());
      if (title) {
        const st = vlc.playing() ? 'playing' : 'paused';
        consider({
          app: 'VLC', state: st,
          title: title, artist: '', album: '',
          trackNum: '', trackCount: '',
          dur: clean(vlc.durationOfCurrentItem()), pos: clean(vlc.currentTime()),
          kind: 'MP3', artUrl: ''
        });
      }
    } catch (e) {}
  }

  if (!best) {
    const browsers = [
      ['com.google.Chrome', 'Google Chrome', 'title'],
      ['com.brave.Browser', 'Brave Browser', 'title'],
      ['company.thebrowser.Browser', 'Arc', 'title'],
      ['com.apple.Safari', 'Safari', 'name']
    ];
    for (const [bid, appName, prop] of browsers) {
      if (!running.has(bid)) continue;
      try {
        const br = Application(appName);
        const wins = br.windows();
        for (let w = 0; w < Math.min(wins.length, 3); w++) {
          const tabs = wins[w].tabs();
          for (let i = 0; i < Math.min(tabs.length, 16); i++) {
            const url = clean(tabs[i].url());
            if (!/(open\.spotify\.com|music\.apple\.com|music\.youtube\.com|soundcloud\.com)/.test(url)) continue;
            let rawTitle = clean(prop === 'name' ? tabs[i].name() : tabs[i].title());
            rawTitle = rawTitle.replace(/\s*[-•·|]\s*(YouTube Music|Spotify|SoundCloud|Apple Music).*$/i, '').trim();
            if (!rawTitle || /^(Spotify|YouTube Music|Apple Music|SoundCloud)$/i.test(rawTitle)) continue;
            let artist = appName;
            let song = rawTitle;
            const sep = rawTitle.indexOf(' • ') >= 0 ? ' • ' : (rawTitle.indexOf(' - ') >= 0 ? ' - ' : null);
            if (sep) {
              const parts = rawTitle.split(sep);
              song = parts[0].trim();
              artist = parts.slice(1).join(' / ').trim();
            }
            best = {
              app: appName, state: 'playing',
              title: song, artist: artist, album: 'Web Player',
              trackNum: '', trackCount: '', dur: '', pos: '', kind: 'AAC', artUrl: ''
            };
            break;
          }
          if (best) break;
        }
      } catch (e) {}
      if (best) break;
    }
  }

  if (!best) return '';
  return [
    'APP\t' + best.app,
    'STATE\t' + best.state,
    'TITLE\t' + best.title,
    'ARTIST\t' + best.artist,
    'ALBUM\t' + best.album,
    'TRACK_NUM\t' + best.trackNum,
    'TRACK_COUNT\t' + best.trackCount,
    'DURATION\t' + best.dur,
    'POSITION\t' + best.pos,
    'KIND\t' + best.kind,
    'ART_URL\t' + best.artUrl
  ].join('\n');
}
probe();
"#;

#[cfg(target_os = "macos")]
fn fetch_macos_artwork(art_url: &str) -> Option<Arc<ArtworkImage>> {
    use std::process::Command;

    if art_url.starts_with("https://") || art_url.starts_with("http://") {
        let out = Command::new("curl").args(["-sL", "--max-time", "3", art_url]).output().ok()?;
        if out.status.success() {
            return decode_artwork_bytes(&out.stdout);
        }
        return None;
    }

    if art_url == "apple-music://current" {
        let tmp = std::env::temp_dir().join(format!("psvl_am_art_{}.bin", std::process::id()));
        let tmp_str = tmp.to_str()?.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "tell application \"Music\"\n\
             if it is running and (count of artworks of current track) > 0 then\n\
                 set artBytes to raw data of artwork 1 of current track\n\
                 set fRef to open for access POSIX file \"{tmp_str}\" with write permission\n\
                 set eof fRef to 0\n\
                 write artBytes to fRef\n\
                 close access fRef\n\
                 return \"ok\"\n\
             end if\n\
             end tell"
        );
        let status = Command::new("osascript").args(["-e", &script]).output().ok()?;
        let decoded = if status.status.success() {
            std::fs::read(&tmp).ok().and_then(|b| decode_artwork_bytes(&b))
        } else {
            None
        };
        let _ = std::fs::remove_file(&tmp);
        return decoded;
    }

    None
}

#[cfg(target_os = "macos")]
fn poll_once(cached_art: &mut Option<(String, Option<Arc<ArtworkImage>>)>) -> Option<NowPlayingTrack> {
    use std::process::Command;

    let out = Command::new("osascript").args(["-l", "JavaScript", "-e", MACOS_JXA_PROBE]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let raw = parse_kv_lines(&text)?;
    let sampled_at = Instant::now();
    let track_key = format!("{}|{}|{}|{}", raw.app, raw.title, raw.artist, raw.album);

    let artwork = match cached_art {
        Some((prev_key, art)) if prev_key == &track_key => art.clone(),
        _ => {
            let fetched = if raw.art_url.is_empty() { None } else { fetch_macos_artwork(&raw.art_url) };
            *cached_art = Some((track_key.clone(), fetched.clone()));
            fetched
        }
    };

    let codec = Some(infer_codec_badge(if raw.kind.is_empty() { &raw.app } else { &raw.kind }).to_owned());
    Some(NowPlayingTrack {
        source_app: raw.app,
        title: raw.title,
        artist: raw.artist,
        album: raw.album,
        track_number: raw.track_num,
        track_count: raw.track_count,
        codec,
        duration_secs: raw.duration_secs,
        position_secs: raw.position_secs,
        sampled_at,
        is_playing: raw.state.eq_ignore_ascii_case("playing"),
        track_key,
        artwork,
    })
}

// ============================================================================
// Windows Backend (Native WinRT GlobalSystemMediaTransportControls / SMTC)
// ============================================================================

#[cfg(target_os = "windows")]
fn read_winrt_thumbnail(
    thumb_ref: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<Arc<ArtworkImage>> {
    use windows::Storage::Streams::DataReader;

    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if !(16..=8_000_000).contains(&size) {
        return None;
    }
    let len = size as u32;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(len).ok()?.get().ok()?;
    let mut buf = vec![0u8; len as usize];
    reader.ReadBytes(&mut buf).ok()?;
    decode_artwork_bytes(&buf)
}

#[cfg(target_os = "windows")]
fn poll_once(cached_art: &mut Option<(String, Option<Arc<ArtworkImage>>)>) -> Option<NowPlayingTrack> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.get().ok()?;
    let sessions = manager.GetSessions().ok()?;
    let count = sessions.Size().ok().unwrap_or(0);

    let mut chosen = None;
    for i in 0..count {
        if let Ok(sess) = sessions.GetAt(i)
            && let Ok(info) = sess.GetPlaybackInfo()
            && info.PlaybackStatus().ok() == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        {
            chosen = Some(sess);
            break;
        }
    }
    let session = match chosen {
        Some(s) => s,
        None => manager.GetCurrentSession().ok()?,
    };

    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string().trim().to_owned();
    if title.is_empty() {
        return None;
    }
    let artist = props.Artist().ok().map(|s| s.to_string().trim().to_owned()).unwrap_or_default();
    let album = props.AlbumTitle().ok().map(|s| s.to_string().trim().to_owned()).unwrap_or_default();
    let track_number = props.TrackNumber().ok().filter(|&n| n > 0).map(|n| n as u32);
    let track_count = props.AlbumTrackCount().ok().filter(|&n| n > 0).map(|n| n as u32);

    let aumid = session.SourceAppUserModelId().ok().map(|s| s.to_string()).unwrap_or_default();
    let (friendly_app, default_codec) = friendly_windows_app_name(&aumid);

    let is_playing = session.GetPlaybackInfo().ok().and_then(|i| i.PlaybackStatus().ok())
        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);

    let (position_secs, duration_secs) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let pos = tl.Position().ok().map(|ts| (ts.Duration as f64 / 10_000_000.0).max(0.0));
            let dur = tl.EndTime().ok().map(|ts| ts.Duration as f64 / 10_000_000.0).filter(|&d| d > 0.5);
            (pos, dur)
        })
        .unwrap_or((None, None));

    let sampled_at = Instant::now();
    let track_key = format!("{friendly_app}|{title}|{artist}|{album}");

    let artwork = match cached_art {
        Some((prev_key, art)) if prev_key == &track_key => art.clone(),
        _ => {
            let fetched = props.Thumbnail().ok().and_then(|t| read_winrt_thumbnail(&t));
            *cached_art = Some((track_key.clone(), fetched.clone()));
            fetched
        }
    };

    Some(NowPlayingTrack {
        source_app: friendly_app.to_owned(),
        title,
        artist,
        album,
        track_number,
        track_count,
        codec: Some(default_codec.to_owned()),
        duration_secs,
        position_secs,
        sampled_at,
        is_playing,
        track_key,
        artwork,
    })
}

// ============================================================================
// Linux / Other Unix Fallback (MPRIS via `playerctl`)
// ============================================================================

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn poll_once(_cached_art: &mut Option<(String, Option<Arc<ArtworkImage>>)>) -> Option<NowPlayingTrack> {
    use std::process::Command;

    let out = Command::new("playerctl")
        .args([
            "metadata",
            "--format",
            "APP\t{{playerName}}\nSTATE\t{{lc(status)}}\nTITLE\t{{title}}\nARTIST\t{{artist}}\nALBUM\t{{album}}\nDURATION\t{{mpris:length}}\nPOSITION\t{{position}}",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut raw = parse_kv_lines(&text)?;
    // MPRIS reports microseconds for mpris:length and position.
    if let Some(d) = raw.duration_secs
        && d > 100_000.0
    {
        raw.duration_secs = Some(d / 1_000_000.0);
    }
    if let Some(p) = raw.position_secs
        && p > 100_000.0
    {
        raw.position_secs = Some(p / 1_000_000.0);
    }
    let track_key = format!("{}|{}|{}|{}", raw.app, raw.title, raw.artist, raw.album);
    Some(NowPlayingTrack {
        codec: Some(infer_codec_badge(&raw.app).to_owned()),
        source_app: raw.app,
        title: raw.title,
        artist: raw.artist,
        album: raw.album,
        track_number: None,
        track_count: None,
        duration_secs: raw.duration_secs,
        position_secs: raw.position_secs,
        sampled_at: Instant::now(),
        is_playing: raw.state.eq_ignore_ascii_case("playing"),
        track_key,
        artwork: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spotify_milliseconds_and_fields() {
        let sample = "\
APP\tSpotify
STATE\tplaying
TITLE\tDark & Long
ARTIST\tUnderworld
ALBUM\tA Tribute To Lara Croft
TRACK_NUM\t3
TRACK_COUNT\t
DURATION\t249000
POSITION\t45.25
KIND\tSpotify OGG
ART_URL\thttps://i.scdn.co/image/abc";
        let parsed = parse_kv_lines(sample).expect("valid track");
        assert_eq!(parsed.app, "Spotify");
        assert_eq!(parsed.title, "Dark & Long");
        assert_eq!(parsed.artist, "Underworld");
        assert_eq!(parsed.album, "A Tribute To Lara Croft");
        assert_eq!(parsed.track_num, Some(3));
        assert_eq!(parsed.track_count, None);
        assert_eq!(parsed.duration_secs, Some(249.0));
        assert_eq!(parsed.position_secs, Some(45.25));
    }

    #[test]
    fn parses_apple_music_seconds_and_lossless_codec() {
        let sample = "\
APP\tApple Music
STATE\tpaused
TITLE\tAlberto Balsalm
ARTIST\tAphex Twin
ALBUM\t...I Care Because You Do
TRACK_NUM\t8
TRACK_COUNT\t12
DURATION\t311.4
POSITION\t120.0
KIND\tApple Lossless audio file
ART_URL\tapple-music://current";
        let parsed = parse_kv_lines(sample).expect("valid track");
        assert_eq!(parsed.duration_secs, Some(311.4));
        assert_eq!(parsed.track_count, Some(12));
        assert_eq!(infer_codec_badge(&parsed.kind), "ALAC");
    }

    #[test]
    fn maps_windows_aumids_to_clean_player_names() {
        assert_eq!(friendly_windows_app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), ("Spotify", "OGG"));
        assert_eq!(friendly_windows_app_name("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App"), ("Apple Music", "AAC"));
        assert_eq!(
            friendly_windows_app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            ("Windows Media Player", "AAC")
        );
    }

    #[test]
    fn live_position_advances_only_while_playing_and_clamps_to_duration() {
        let t0 = Instant::now();
        let mut track = NowPlayingTrack {
            source_app: "Spotify".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            track_number: Some(1),
            track_count: Some(10),
            codec: Some("OGG".into()),
            duration_secs: Some(100.0),
            position_secs: Some(98.0),
            sampled_at: t0,
            is_playing: true,
            track_key: "k".into(),
            artwork: None,
        };
        assert_eq!(track.live_position_secs(t0 + Duration::from_secs(5)), Some(100.0));
        track.is_playing = false;
        assert_eq!(track.live_position_secs(t0 + Duration::from_secs(5)), Some(98.0));
    }
}
