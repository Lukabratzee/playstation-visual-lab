# PlayStation Visual Lab — v1.1.1

A standalone, cross-platform (**macOS Metal** + **Windows Vulkan / DX12**) native Rust + `wgpu` + WGSL + `egui` + `cpal` audio visualiser celebrating the **PlayStation 3 XMB** and **PlayStation Portable (6.61 Visual Player)** music visualisers — complete with console theme colours, date & time-of-day brightness, and live zero-setup **PS3 XMB** & **PSP 6.61** "Now Playing" overlays.

> **Provenance:** All shaders, Rust source, procedural iconography, and NASA/NOAA public-domain Earth textures are independently authored under the MIT licence. Zero Sony firmware, RPCS3, or PPSSPP code or assets are shipped.

---

## Included Visualisers (10 Total)

### PlayStation 3 (`XMB Music Player`)
1. **PS3 · XMB Waves (`ps3/xmb-waves`)** — Dual translucent 3D silk ribbons + bokeh sparkles with authentic PS3 Original monthly palette & time-of-day brightness curve.
2. **PS3 · Canyon (`ps3/canyon`)** — 155-second multi-chapter procedural demoscene loop (cobalt ocean valley, silvery snow, pale-sky rushing violet shards & star-sparks, emerald aurora ridges, bronze dunes, and motion-streaked olive hill dome).
3. **PS3 · Gaia (`ps3/gaia`)** — 3D ray-traced Earth with all **8 sweeping ~64-second RPCS3 orbital animation cycles** (orbital phase eclipse, left-to-right solar-glint fly-by, diamond-ring sunrise, low-orbit cyclone dawn, earthrise, lunar corona, Pacific pass, and twilight space approach; `Auto Cycle` + manual `C`/`V` selection) and instant toggle between **`PS3 Classic`** (authentic RSX sun-angle transmittance, 3D bump-embossed clouds, diamond-ring sunrise corona, and grazing HDR bloom) and **`High-Res (4K)`** (4K NASA Blue Marble + night city lights).

### PlayStation Portable (`PSP 6.61 Visual Player` + PSP-1000/2000 LCD Ghosting)
All 7 PSP visualisers run through an authentic **`Rgba16Float` PSP LCD Ghosting & Framebuffer Persistence** engine (`G` to toggle or adjust via slider) modelling asymmetric PSP-1000/2000 Sharp ASV TFT pixel relaxation and per-mode firmware trails:
4. **PSP · Wave (`psp/wave`)** — Classic PSP XMB wave ribbon reactive to live audio with soft LCD motion fade.
5. **PSP · Dot Spectrum (`psp/dot-spectrum`)** — 12×14 glowing LED matrix analyser with falling orange peak-hold dots and decaying trails.
6. **PSP · Particle Nebula (`psp/nebula`)** — Hardware-instanced 560-sprite additive bokeh cloud nebula with liquid LCD persistence.
7. **PSP · Oscilloscope (`psp/oscilloscope`)** — Single live phosphor audio waveform painting a ~20-frame 3D web of decaying historical echoes across cycling emerald/amber/aqua/orchid hues.
8. **PSP · Retro Bars (`psp/bars`)** — 30-column centre-baseline block spectrum on silver-grey with cycling PSP palettes and multi-step fading translucent ghost blocks.
9. **PSP · Green Curl (`psp/green-curl`)** — Acrobatic 3D double-strand glowing bead curl with comet afterimage trails.
10. **PSP · Parchment (`psp/paper-ripple`)** — Warm handmade parchment with lingering hair-thin calligraphic sepia pen flourishes.

---

## Live "Now Playing" Overlays (Zero API Keys / Zero Setup)

Press **`O`** anytime (or choose from **Music Overlay** in the left panel) to switch between:
- **`Auto (Match Console)`** — Automatically displays the **PS3 XMB** bottom-left overlay on PS3 scenes and the **PSP 6.61** top/bottom HUD on PSP scenes.
- **`PS3 XMB Overlay`** — Bottom-left square album cover (or procedural 3D satin-silver PS3 music-note tile) + `Track Title` and `Artist / Album`.
- **`PSP 6.61 Overlay`** — Translucent top album bar (`♫ Album` + `(Track/Total)`), live square album cover (or `[Track #]` badge), divider rule, `[AAC]` / `[ALAC]` / `[MP3]` / `[OGG]` codec pill, and bottom `▶` + split royal-blue/white timer + progress bar.
- **`Off`** — Clean visualiser only.

Automatically detects active playback & cover art from **MusicBee, VLC, Apple Music, Spotify, Windows Media Player, VOX, foobar2000, AIMP, Winamp, TIDAL**, and web players (`YouTube Music`, `Spotify Web`, `Apple Music Web`, `SoundCloud`) via native WinRT `GlobalSystemMediaTransportControls` + Win32 / WASAPI active-session detection on Windows (so **MusicBee** and desktop **VLC 3.x** work out-of-the-box with zero plugins, including embedded MP3/M4A/FLAC/DSF tags & cover art) and non-intrusive JXA + local file tag/cover probing on macOS.
> **Note for MusicBee / audiophile DAC users on Windows:** Use **DirectSound** or **WASAPI (Shared)** output in MusicBee (default) so Windows WASAPI loopback can tap the audio mix; `WASAPI (Exclusive)` / `ASIO` bypasses the OS mixer. All 16-bit, 24-bit, 32-bit integer, and 32/64-bit float output devices (stereo and 5.1/7.1 surround) are supported.

---

## Building & Packaging Standalone Installers

### macOS (`.app` Bundle + Drag-to-Applications `.dmg`)
Requires Rust 1.91+ (`rustup`) and `ffmpeg`:
```sh
./tools/package-macos-dmg.sh
```
Produces:
- `dist/PlayStation Visual Lab.app`
- `dist/PlayStation-Visual-Lab-v1.1.1-macOS-arm64.dmg`

### Windows x64 (Single-File Standalone `.exe` + `.zip`)
Requires Rust 1.91+ (`rustup` with MSVC toolchain):
```powershell
powershell -ExecutionPolicy Bypass -File .\tools\package-windows.ps1
```
Produces:
- `dist\PlayStation Visual Lab.exe` (100% self-contained single-file GUI executable — all shaders and 4K Earth textures are embedded, with zero console popup window when double-clicked)
- `dist\PlayStation-Visual-Lab-v1.1.1-Windows-x64.zip`

### Development & Test Suite
```sh
cd native
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release
```

---

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `←` / `→` or `1`–`9`, `0` | Previous / Next visualiser (or jump directly to 1–10) |
| `↑` / `↓` | Previous / Next console theme colour (resets ad-hoc hue shift) |
| `C` / `V` | Next / Previous Gaia orbital camera angle |
| `O` | Cycle Now Playing overlay (`Auto` → `PS3 XMB` → `PSP 6.61` → `Off`) |
| `F` / `Esc` | Toggle borderless fullscreen |
| `H` | Show / Hide control panel |
| `M` | Toggle `Authentic` / `Enhanced` audio reactivity |
| `P` | Toggle PSP `480×272` / 16-bit retro pixel mode |
| `G` | Toggle PSP LCD ghosting & temporal trail (`0.65` / `Off`) |
| `[` / `]` | Decrease / Increase audio input gain |
| `Space` / `R` | Pause / Restart animation |
| `Backspace` | Reset visual & colour settings to factory defaults |

---

## Legacy Browser Prototype (`v0.1`)
The original zero-dependency WebGL2 prototype remains available in `web/` (`npm start` → `http://127.0.0.1:4173`, `npm test`). See `docs/ARCHITECTURE.md` and `docs/EMULATOR_ACCURACY.md` for research notes.
