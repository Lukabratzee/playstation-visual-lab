# PlayStation Visual Lab

**A standalone, zero-setup PlayStation 3 (XMB) & PlayStation Portable (6.61 Visual Player) real-time music visualiser for macOS, Windows, and Android TV / Sony Bravia.**

Built natively in **Rust + `wgpu` (Metal / Vulkan / DX12 / OpenGL ES) + WGSL + `egui`**, PlayStation Visual Lab recreates all **3 PS3 XMB** and **7 PSP 6.61** music visualisers at 60+ FPS — complete with console theme colours, real-time month & time-of-day lighting, authentic **PSP-1000/2000 LCD ghosting**, **60 Hz Living-Room TV LAN Sync**, and live **PS3 XMB** & **PSP 6.61 "Now Playing" overlays** that connect automatically to your music player with **zero API keys, zero plugins, and zero virtual audio drivers**.

[![Latest Release: v1.2.0](https://img.shields.io/badge/release-v1.2.0-0066cc?style=for-the-badge)](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.2.0)
[![Platform: macOS, Windows & Android TV](https://img.shields.io/badge/platform-macOS%2014.2%2B%20%7C%20Windows%2010%2F11%20%7C%20Android%20TV-222222?style=for-the-badge)](https://github.com/Lukabratzee/playstation-visual-lab/releases/latest)
[![Engine: Rust + wgpu](https://img.shields.io/badge/engine-Rust%20%2B%20wgpu-dea584?style=for-the-badge)](#building-from-source)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-2ea44f?style=for-the-badge)](#clean-room-provenance--licence)

---

## Download Latest Release (`v1.2.0`)

Grab the ready-to-run standalone build for your OS or living-room TV from the **[v1.2.0 Releases Page](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.2.0)**:

| Platform | Download | Setup & Notes |
|---|---|---|
| **macOS** *(Apple Silicon, macOS 14.2+)* | **[`PlayStation-Visual-Lab-v1.2.0-macOS-arm64.dmg`](https://github.com/Lukabratzee/playstation-visual-lab/releases/download/v1.2.0/PlayStation-Visual-Lab-v1.2.0-macOS-arm64.dmg)** | Open the `.dmg` and drag **PlayStation Visual Lab** to `Applications`. Uses macOS Core Audio Process Tap directly — **no BlackHole or virtual loopback cable required**. |
| **Windows 10 / 11** *(64-bit, Portable `.exe`)* | **[`PlayStation-Visual-Lab-v1.2.0-Windows-x64.exe`](https://github.com/Lukabratzee/playstation-visual-lab/releases/download/v1.2.0/PlayStation-Visual-Lab-v1.2.0-Windows-x64.exe)** | **100% single-file standalone app** (no installer needed — all shaders and 4K Earth textures are embedded). Just double-click and play music. |
| **Windows 10 / 11** *(64-bit, `.zip`)* | **[`PlayStation-Visual-Lab-v1.2.0-Windows-x64.zip`](https://github.com/Lukabratzee/playstation-visual-lab/releases/download/v1.2.0/PlayStation-Visual-Lab-v1.2.0-Windows-x64.zip)** | Zipped copy of `PlayStation Visual Lab.exe` for easier archiving/sharing. |
| **Android TV / Google TV** *(Sony Bravia, Shield, Fire TV — Universal `arm64-v8a` + `armeabi-v7a`)* | **[`PlayStation-Visual-Lab-v1.2.0-AndroidTV.apk`](https://github.com/Lukabratzee/playstation-visual-lab/releases/download/v1.2.0/PlayStation-Visual-Lab-v1.2.0-AndroidTV.apk)** | **Permanent living-room TV app (never expires!)**. Includes native 64-bit & 32-bit Rust `wgpu` engines, 10-foot Sony Bravia D-Pad OSD, 60 Hz LAN Sync (`UDP :5053`), TV `MediaSession` HUD, and optional USB/TV microphone support without disturbing HDMI eARC / surround-sound output. |

> **macOS First-Launch Gatekeeper Tip:** Because the `.app` is ad-hoc signed without an Apple Developer subscription, if macOS says the app cannot be verified on first open, **Right-Click (or Control-Click) `PlayStation Visual Lab.app` → Open** once (or click *Open Anyway* under *System Settings → Privacy & Security*).

---

## Visualiser Showcase

| **PS3 · Gaia (`Blazing Glint Fly-By`) + PS3 XMB Overlay** | **PS3 · Gaia (`Diamond-Ring Sunrise`) + PS3 XMB Overlay** |
| :---: | :---: |
| ![PS3 Gaia Solar Glint Fly-By](docs/images/ps3-gaia-flyby.jpg) | ![PS3 Gaia Diamond-Ring Sunrise](docs/images/ps3-gaia-sunrise.jpg) |
| **PS3 · XMB Waves (`Purple Theme`) + PS3 XMB Overlay** | **PSP · Oscilloscope (Mode 4, 20-Frame Phosphor Web) + PSP 6.61 HUD** |
| ![PS3 XMB Waves](docs/images/ps3-xmb-waves.jpg) | ![PSP Mode 4 Oscilloscope](docs/images/psp-oscilloscope.jpg) |
| **PSP · Dot Spectrum (Mode 2, Falling Peak-Hold & LCD Trail)** | **PSP · Particle Nebula (Mode 3, Bokeh Cloud LCD Persistence)** |
| ![PSP Mode 2 Dot Spectrum](docs/images/psp-dot-spectrum.jpg) | ![PSP Mode 3 Particle Nebula](docs/images/psp-nebula.jpg) |

---

## Living-Room TV Edition (Sony Bravia / Android TV / Google TV)

PlayStation Visual Lab `v1.2.0` ships a native Leanback Android TV app (`com.lukabratzee.psvl`) designed specifically for **Sony Bravia 4K OLED/LED TVs** and external **surround-sound systems (HDMI eARC / ARC / Optical)**:

- **Zero Surround-Sound Interference:** Never requests Android audio focus or re-routes audio output — background music on your TV and HDMI eARC output to your Sony surround sound system continue playing uninterrupted when you open the visualiser.
- **Permanent Install (No 7-Day Expiry):** Sideloads once over Wi-Fi ADB and lives permanently on your TV launcher, pairing cleanly with open-source Android TV de-bloat setups such as **[`Gathin23/cleanyourtv`](https://github.com/Gathin23/cleanyourtv)** + **Projectivy Launcher** as well as the stock Google TV Apps row.
- **Four Built-In Living-Room Audio & Now Playing Modes** *(switchable via the **`Red`** remote button or **`OK` → Audio Input**)*:
  1. **`Auto (LAN + TV + Mic)`** *(default)* — Automatically locks onto any 60 Hz LAN broadcast on your Wi-Fi/Ethernet (`UDP :5053`), falls back to a rear-port USB mini-microphone / TV mic listening to your room speakers, or syncs to active TV `MediaSession` playback (Spotify, Plex, VLC, Kodi, Tidal) with live Album Cover Art.
  2. **`LAN Sync (UDP :5053)`** — Tick **"Broadcast to Living Room TV (LAN :5053)"** in the macOS or Windows app (or run `psvl --lan-relay` headlessly on an always-on Mac Mini, PC, or Raspberry Pi). Transmits only analysed 60 Hz FFT bands, 64-sample waveform, Now Playing metadata, and `64×64` cover art (`<15 KB/s`, zero raw audio sent over Wi-Fi).
  3. **`USB / TV Microphone`** — Plug any tiny flush USB microphone into a spare USB port on the back of your Sony Bravia to pick up room sound from your surround speakers (Apple TV Plex, vinyl, Bluetooth/HomePod, or TV apps) without changing your TV's HDMI speaker output.
  4. **`TV Internal Audio`** — Uses Android 10+ `AudioPlaybackCapture` for apps that permit PCM capture (VLC, Kodi, local media) with automatic `MediaSession` rhythmic beat sync when DRM streaming apps block raw PCM.

### One-Command Wi-Fi ADB Sideload to Sony Bravia
1. On your Sony Bravia: open **Settings → System → About**, press **OK** on **Android TV OS build** 7 times to unlock **Developer options**, and enable **USB / Network debugging**.
2. From your Mac or PC on the same LAN, run:
   ```sh
   ./tools/install-sony-bravia.sh <SONY_BRAVIA_IP>
   ```
   *(Or manually: `adb connect <IP>:5555 && adb install -r PlayStation-Visual-Lab-v1.2.0-AndroidTV.apk`.)*

### Sony Bravia TV Remote Controls

| Remote Button | Action |
|---|---|
| **`◀` / `▶` (D-Pad Left / Right)** | Previous / Next visualiser *(or adjust value when Quick Settings OSD is open)* |
| **`▲` / `▼` (D-Pad Up / Down)** | Next / Previous console Theme Colour *(or select row when Quick Settings OSD is open)* |
| **`OK` / `Enter` / `Menu`** | Open / Toggle the 10-foot **TV Quick Settings OSD** *(auto-hides after 8 s)* |
| **`Back`** | Close Quick Settings OSD if open; exit cleanly to Bravia Home screen if closed |
| **`Red` · `Green` · `Yellow` · `Blue`** | **Red:** Cycle Audio Input · **Green:** Toggle PSP LCD Ghosting · **Yellow / `Info`:** Cycle Now Playing HUD · **Blue / `CH±`:** Cycle Gaia Orbital Camera |
| **`Play / Pause` · `1`–`9`, `0`** | Pause / Resume animation · Jump directly to visualisers 1–10 |
| **`Volume + / − / Mute`** | Passed straight through to your Sony Bravia / surround-sound system |

---

## What Desktop Connects To (Zero API Keys · Zero Plugins · Zero Virtual Cables)

Just open **PlayStation Visual Lab** on macOS or Windows and play music in your favourite desktop or web player. It automatically taps your system audio output **and** detects active track metadata & album artwork in real time — and can simultaneously **broadcast 60 Hz visuals + Now Playing cover art to your living-room TV** over UDP `:5053`.

### Supported Music Players & Streaming Apps

| Music Player / Source | Windows 10 / 11 | macOS 14.2+ | Live Audio Reaction | Track / Artist / Album | Live Cover Art & Codec Badge |
|---|:---:|:---:|:---:|:---:|:---:|
| **Apple Music** *(Desktop App)* | ✅ | ✅ | ✅ | ✅ | ✅ (`[ALAC]` / `[AAC]`) |
| **Spotify** *(Desktop App)* | ✅ | ✅ | ✅ | ✅ | ✅ (`[OGG]`) |
| **MusicBee** *(3.x Classic & Store — **no plugin needed**)* | ✅ | — | ✅ | ✅ | ✅ (`[FLAC]` / `[DSD]` / `[MP3]` / `[AAC]`) |
| **VLC Media Player** *(3.x / 4.x Desktop)* | ✅ | ✅ | ✅ | ✅ | ✅ (`[FLAC]` / `[ALAC]` / `[MP3]` / `[AAC]` / `[OGG]`) |
| **Windows Media Player** *(Modern & Legacy)* | ✅ | — | ✅ | ✅ | ✅ |
| **foobar2000** | ✅ | — | ✅ | ✅ | ✅ (`[FLAC]` / `[MP3]`) |
| **VOX Music Player** | — | ✅ | ✅ | ✅ | ✅ (`[FLAC]`) |
| **AIMP / Winamp** | ✅ | — | ✅ | ✅ | ✅ |
| **TIDAL** *(Desktop App)* | ✅ | — | ✅ | ✅ | ✅ (`[FLAC]`) |
| **YouTube Music / Spotify Web / Apple Music Web / SoundCloud** *(Chrome, Edge, Firefox, Safari, Brave, Arc)* | ✅ | ✅ | ✅ | ✅ | ✅ *(SMTC artwork on Windows)* |
| **Any Other App, Game, DAW, or Desktop Audio** | ✅ | ✅ | ✅ *(100% System Audio)* | Live uptime HUD | Procedural PS3 / PSP icon |
| **External Turntable, Mixer, Synth, or Microphone** | ✅ | ✅ | ✅ *(Select `Microphone / Line-in`)* | Live uptime HUD | Procedural PS3 / PSP icon |
| **Headless LAN Relay (`psvl --lan-relay`)** | ✅ | ✅ | ✅ *(Streams 60 Hz UDP `:5053` to TV)* | ✅ | ✅ *(Streams `64×64` cover art to TV)* |

### Audio & DAC Capabilities
- **Strict System Audio vs. Microphone Isolation:**
  - **`Live: System Audio (Music / Desktop)`** *(default)* captures **only** pure digital desktop playback (macOS Core Audio Global Process Tap on macOS 14.2+; WASAPI output loopback on Windows). When you pause your music, visualisers drop cleanly to true silence — **it never falls back to your webcam, AirPods, or headset microphone**.
  - **`Live: Microphone / Line-in`** is available as a separate explicit input option when you want to visualise external hardware, vinyl turntables, DJ mixers, or room audio.
  - **`Live: Network / TV LAN Sync (UDP :5053)`** lets a second desktop, laptop, or TV mirror another machine's 60 Hz audio analysis and Now Playing overlay across your local network.
- **Audiophile DAC & Surround Compatibility:** Supports **16-bit, 24-bit, and 32-bit integer PCM** (`I16` / `U16` / `I32`), **32-bit & 64-bit float** (`F32` / `F64`), and unattenuated **stereo + 5.1 / 7.1 surround** mixdown.
  - *Tip for MusicBee / Foobar audiophile setups on Windows:* Keep your player output set to **DirectSound** or **WASAPI (Shared)** (the default) so Windows loopback can hear the mix; `WASAPI (Exclusive)` and `ASIO` bypass the OS audio engine entirely.
- **Built-In Local Tag & Cover-Art Reader:** For standalone players like **MusicBee** and **VLC**, `psvl` includes a zero-dependency parser for **MP3 (`ID3v2` / `APIC`)**, **M4A / MP4 (`ilst` / `covr`, distinguishing `ALAC` vs `AAC`)**, **FLAC (`VORBIS_COMMENT` / `METADATA_BLOCK_PICTURE`)**, **DSD (`.dsf` / `.dff`)**, and album-folder artwork (`cover.jpg`, `folder.jpg`, `front.jpg`).

---

## Included Visualisers (All 10 PS3 & PSP Modes)

### PlayStation 3 (`XMB Music Player`)
1. **PS3 · XMB Waves (`ps3/xmb-waves`)**
   Silky dual-layer translucent 3D ribbons and drifting bokeh sparkles over the measured PS3 XMB backdrop, following the authentic monthly colour table and 24-hour day/sunset/night brightness curve in `Original` theme mode.
2. **PS3 · Canyon (`ps3/canyon`)**
   PS3 Music Visualiser #2 — a 155-second multi-chapter procedural demoscene flight sweeping seamlessly across cobalt ocean valleys, silvery snow peaks, rushing pale-sky violet shards & star-sparks, emerald aurora ridges, bronze desert dunes, and motion-streaked olive hills.
3. **PS3 · Gaia (`ps3/gaia`)**
   PS3 Music Visualiser #3 — 3D perspective ray-traced Earth matched against continuous multi-minute RPCS3 reference captures:
   - **All 8 Sweeping ~64-Second PS3 Orbital Sequences** (`Auto Cycle` tours all 8 without repeats, or press **`C` / `V`** to select any sequence manually):
     1. *Orbital Phase Eclipse* (Full daylight globe → Gibbous → Half → razor-thin golden-cyan crescent)
     2. *Blazing Glint Fly-By* (Left-edge entry → full-height center solar glint pass → right-edge exit)
     3. *Diamond-Ring Sunrise* (White-sapphire solar orb rising at 12 o'clock over a copper → amber → white horizon arc)
     4. *Low-Orbit Cyclone Dawn* (Close curved limb rolling from dark twilight into dusty-rose cyclone sunrise)
     5. *Earthrise Horizon* · 6. *Lunar Eclipse & Corona* · 7. *Close Pacific Glint Pass* · 8. *Twilight Space Approach*
   - **Dual Visual Styles:** Instant toggle between **`PS3 Classic`** (authentic RSX sun-angle transmittance, 3D bump-embossed stratocumulus clouds, coral-peach specular HDR glint, and subtle night-side amber bokeh) and **`High-Res (4K)`** (true-colour NASA Blue Marble + crisp NOAA night city-light networks).

### PlayStation Portable (`PSP 6.61 Visual Player` + PSP LCD Ghosting Engine)
Every PSP visualiser runs through an authentic **`Rgba16Float` PSP-1000 / PSP-2000 LCD Ghosting & Framebuffer Persistence** post-processor (press **`G`** to toggle or fine-tune with the *PSP LCD ghosting* slider) plus optional **`480×272` / 16-bit (5-6-5) Retro Pixel Mode (`P`)**:

4. **PSP · Wave (`psp/wave` — Mode 1)** — Layered translucent sine-wave sheets tinted by the active PSP theme colour with soft LCD motion persistence.
5. **PSP · Dot Spectrum (`psp/dot-spectrum` — Mode 2)** — 12×14 glowing cyan-to-amber LED matrix analyser with **falling orange peak-hold dots** and decaying LCD trails (drops cleanly to zero lit dots on silence in `Enhanced` mode).
6. **PSP · Particle Nebula (`psp/nebula` — Mode 3)** — Hardware-instanced 560-sprite 3D spiral bokeh cloud vortex (`<0.15 ms/frame` at 4K) with liquid emerald-and-cream LCD afterimages.
7. **PSP · Oscilloscope (`psp/oscilloscope` — Mode 4)** — Draws a single razor-crisp live phosphor audio waveform per frame while accumulating ~20 decaying historical frame echoes into PSP Mode 4's signature **3D almond phosphor web**, cycling smoothly across emerald-green, golden-amber, aqua, and orchid hues.
8. **PSP · Retro Bars (`psp/bars` — Mode 5)** — 30-column symmetrical square-block spectrum on a `#C8C8C8` silver-grey canvas with cycling PSP palettes (rose-taupe, forest emerald, slate) and multi-step fading translucent ghost blocks.
9. **PSP · Green Curl (`psp/green-curl` — Mode 6)** — Acrobatic figure-8 double-strand of glowing neon beads dancing across olive-green (`#889802`) with warm LCD comet trails.
10. **PSP · Parchment (`psp/paper-ripple` — Mode 7)** — Official PSP 6.61 Mode 7 warm terracotta handmade parchment with lingering, open-ended calligraphic sepia pen flourishes.

---

## Switchable Console "Now Playing" Overlays & Theme Colours

### Console Music Overlays (Press `O`)
- **`Auto (Match Console)`** *(default)* — Shows the **PS3 XMB** overlay on PS3 visualisers and the **PSP 6.61** HUD on PSP visualisers.
- **`PS3 XMB Overlay`** — Bottom-left square album cover art (or procedural 3D satin-silver PS3 music-note tile) + crisp shadowed `Track Title` and `Artist / Album`.
- **`PSP 6.61 Overlay`** — Full-width translucent top header (`♫ Album` + `(Track/Total)`), square album cover (or `[Track #]` badge), horizontal rule, `[FLAC]` / `[ALAC]` / `[DSD]` / `[AAC]` / `[MP3]` / `[OGG]` codec pill, and bottom `▶` / `⏸` transport + split royal-blue/white elapsed timer & progress bar.
- **`Off`** — Pure unobstructed visualiser canvas.

### Console Theme Colours (Press `↑` / `↓`)
- **`Original` (Date & Time Aware)** — Matches the real PS3 & PSP monthly colours (January–December) plus PS3's real-time hour-of-day brightness curve (with optional Month & Hour preview sliders in the side panel).
- **12 Fixed Console Swatches** — `Silver`, `Gold`, `Light Green`, `Pink`, `Green`, `Violet`, `Teal`, `Blue`, `Purple`, `Amber`, `Brown`, and `Red`. Selecting any theme colour immediately overrides ad-hoc hue shifts across all 10 scenes, and **Reset to Defaults (`Backspace`)** restores factory visual settings in one click.

---

## Desktop Keyboard Shortcuts

| Key | Action |
|---|---|
| `←` / `→` *(or `1`–`9`, `0`)* | Previous / Next visualiser *(or jump directly to visualiser 1–10)* |
| `↑` / `↓` | Previous / Next console Theme Colour *(resets ad-hoc hue shift)* |
| `C` / `V` | Next / Previous **Gaia** orbital animation sequence (`Auto` / `1`–`8`) |
| `O` | Cycle **Now Playing** overlay (`Auto` → `PS3 XMB` → `PSP 6.61` → `Off`) |
| `F` / `Esc` | Toggle borderless fullscreen *(mouse cursor auto-hides after 2 s when panel is hidden)* |
| `H` | Show / Hide the left control & diagnostics panel |
| `G` | Toggle **PSP LCD ghosting & temporal persistence** (`0.65` / `Off`) |
| `P` | Toggle **PSP `480×272` / 16-bit retro pixel mode** |
| `M` | Toggle **`Enhanced`** (audio-reactive) / **`Authentic`** fidelity mode |
| `[` / `]` | Decrease / Increase audio input sensitivity (gain) |
| `Space` / `R` | Pause *(freezes PSP phosphor trails in place)* / Restart animation |
| `Backspace` | Reset all visual & colour settings to factory defaults |

---

## Release History

- **[`v1.2.0`](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.2.0)** — Added universal **Android TV / Google TV (`arm64-v8a` + `armeabi-v7a`) `.apk`** for **Sony Bravia** TVs (Vulkan + OpenGL ES fallback, 10-foot remote Quick Settings OSD, zero surround-sound audio focus disruption, USB/TV microphone auto-selection, and TV `MediaSession` Now Playing HUD), plus **60 Hz Living-Room LAN Sync (`UDP :5053`)** (`--lan-broadcast` GUI toggle, `--source lan` receiver, and headless `psvl --lan-relay` daemon).
- **[`v1.1.1`](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.1.1)** — Added zero-plugin Windows **MusicBee** & desktop **VLC 3.x** detection (`EnumWindows` + WASAPI `IAudioSessionManager2` active-stream tracking), pure-Rust local tag & embedded/folder cover-art reader (`MP3`, `M4A/ALAC/AAC`, `FLAC`, `DSF/DSD`) for MusicBee and macOS/Windows VLC, and 24/32-bit integer (`I32`) + 5.1/7.1 surround audio capture support.
- **[`v1.1.0`](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.1.0)** — Overhauled **PS3 Gaia** with all 8 sweeping ~64-second RPCS3 orbital sequences & sun-elevation RSX grading, added the **`Rgba16Float` PSP-1000/2000 LCD Ghosting & Framebuffer Persistence** engine (`G`), upgraded **PSP Mode 4 Oscilloscope** to a real ~20-frame decaying phosphor web, and added falling orange peak-hold dots to **PSP Mode 2 Dot Spectrum**.
- **[`v1.0.0`](https://github.com/Lukabratzee/playstation-visual-lab/releases/tag/v1.0.0)** — Initial cross-platform standalone macOS (Metal) & Windows (Vulkan/DX12) release with all 10 PS3 & PSP visualisers, zero-driver macOS Core Audio Process Tap & Windows WASAPI loopback strictly separated from microphone input, and switchable PS3 XMB & PSP 6.61 Now Playing overlays.

---

## Building from Source

### Prerequisites
- **Rust `1.91+`** via [`rustup`](https://rustup.rs/)
  - **macOS:** Xcode Command Line Tools (`xcode-select --install`) + `ffmpeg` (used by packaging scripts to composite app icons & TV banners)
  - **Windows 10 / 11 (x64):** Rust MSVC toolchain (`x86_64-pc-windows-msvc`) with Visual Studio C++ Build Tools
  - **Android TV (`.apk`):** OpenJDK 17+, Android SDK (`platforms;android-34`, `build-tools;34.0.0`, `ndk;27+`), and `rustup target add aarch64-linux-android armv7-linux-androideabi`

### Run, Test & Package
```sh
# Run the test suite (unit tests + headless GPU shader & persistence verification) and strict linter
cd native
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Launch directly in release mode (or run headless 60 Hz TV LAN broadcaster with --lan-relay)
cargo run --release -p psvl-app
```

**Package standalone installers:**
```sh
# macOS (.app bundle + drag-to-Applications .dmg in dist/)
./tools/package-macos-dmg.sh

# Sony Bravia / Android TV (universal arm64-v8a + armeabi-v7a signed .apk in dist/)
./tools/package-android-tv.sh
```
```powershell
# Windows x64 (standalone single-file .exe + .zip in dist\)
powershell -ExecutionPolicy Bypass -File .\tools\package-windows.ps1
```

*(The original `v0.1` zero-dependency browser WebGL2 study also remains available in [`web/`](web/) via `npm start`, alongside architecture and emulator measurement notes in [`docs/`](docs/).)*

---

## Clean-Room Provenance & Licence

Released under the **[MIT Licence](native/Cargo.toml)**.
All WGSL shaders, Rust rendering/audio/metadata code, procedural console icons, and public-domain NASA Blue Marble / MODIS / NOAA Earth textures ([`PROVENANCE.md`](native/crates/scenes/assets/PROVENANCE.md)) are independently authored clean-room implementations. **Zero** Sony PlayStation firmware binaries (`earth.qrc`, `.rco`, `.prx`), **zero** RPCS3 or PPSSPP GPL code, and **zero** proprietary console assets are included or required.
