# PlayStation Visual Lab — v1.0.0

A standalone, cross-platform (**macOS Metal** + **Windows Vulkan / DX12**) native Rust + `wgpu` + WGSL + `egui` + `cpal` audio visualiser celebrating the **PlayStation 3 XMB** and **PlayStation Portable (6.61 Visual Player)** music visualisers — complete with console theme colours, date & time-of-day brightness, and live zero-setup **PS3 XMB** & **PSP 6.61** "Now Playing" overlays.

> **Provenance:** All shaders, Rust source, procedural iconography, and NASA/NOAA public-domain Earth textures are independently authored under the MIT licence. Zero Sony firmware, RPCS3, or PPSSPP code or assets are shipped.

---

## Included Visualisers (10 Total)

### PlayStation 3 (`XMB Music Player`)
1. **PS3 · XMB Waves (`ps3/xmb-waves`)** — Dual translucent 3D silk ribbons + bokeh sparkles with authentic PS3 Original monthly palette & time-of-day brightness curve.
2. **PS3 · Canyon (`ps3/canyon`)** — 155-second multi-chapter procedural demoscene loop (cobalt ocean valley, silvery snow, pale-sky rushing violet shards & star-sparks, emerald aurora ridges, bronze dunes, and motion-streaked olive hill dome).
3. **PS3 · Gaia (`ps3/gaia`)** — 3D ray-traced Earth with all **8 RPCS3 orbital camera angles** (`Auto Cycle` + manual `C`/`V` selection) and instant toggle between **`PS3 Classic`** (authentic RSX grading, 3D bump-embossed clouds, pitch-black night hemisphere, grazing cloud-peak HDR bloom) and **`High-Res (4K)`** (4K NASA Blue Marble + night city lights).

### PlayStation Portable (`PSP 6.61 Visual Player`)
4. **PSP · Wave (`psp/wave`)** — Classic PSP XMB wave ribbon reactive to live audio.
5. **PSP · Dot Spectrum (`psp/dot-spectrum`)** — 12×14 glowing LED matrix spectrum analyser.
6. **PSP · Particle Nebula (`psp/nebula`)** — Hardware-instanced 480-sprite additive bokeh nebula.
7. **PSP · Oscilloscope (`psp/oscilloscope`)** — 5 phase-triggered Catmull-Rom harmonic waveform strands.
8. **PSP · Retro Bars (`psp/bars`)** — Symmetrical centre-baseline block spectrum with peak ghost trails.
9. **PSP · Green Curl (`psp/green-curl`)** — Acrobatic 3D double-strand glowing bead curl.
10. **PSP · Parchment (`psp/paper-ripple`)** — Warm handmade parchment with continuous hair-thin calligraphic sepia pen flourishes.

---

## Live "Now Playing" Overlays (Zero API Keys / Zero Setup)

Press **`O`** anytime (or choose from **Music Overlay** in the left panel) to switch between:
- **`Auto (Match Console)`** — Automatically displays the **PS3 XMB** bottom-left overlay on PS3 scenes and the **PSP 6.61** top/bottom HUD on PSP scenes.
- **`PS3 XMB Overlay`** — Bottom-left square album cover (or procedural 3D satin-silver PS3 music-note tile) + `Track Title` and `Artist / Album`.
- **`PSP 6.61 Overlay`** — Translucent top album bar (`♫ Album` + `(Track/Total)`), live square album cover (or `[Track #]` badge), divider rule, `[AAC]` / `[ALAC]` / `[MP3]` / `[OGG]` codec pill, and bottom `▶` + split royal-blue/white timer + progress bar.
- **`Off`** — Clean visualiser only.

Automatically detects active playback & cover art from **Apple Music, Spotify, Windows Media Player, VLC, VOX, foobar2000, TIDAL**, and web players (`YouTube Music`, `Spotify Web`, `Apple Music Web`, `SoundCloud`) via native WinRT `GlobalSystemMediaTransportControls` on Windows and non-intrusive JXA on macOS.

---

## Building & Packaging Standalone Installers

### macOS (`.app` Bundle + Drag-to-Applications `.dmg`)
Requires Rust 1.91+ (`rustup`) and `ffmpeg`:
```sh
./tools/package-macos-dmg.sh
```
Produces:
- `dist/PlayStation Visual Lab.app`
- `dist/PlayStation-Visual-Lab-v1.0.0-macOS-arm64.dmg`

### Windows x64 (Single-File Standalone `.exe` + `.zip`)
Requires Rust 1.91+ (`rustup` with MSVC toolchain):
```powershell
powershell -ExecutionPolicy Bypass -File .\tools\package-windows.ps1
```
Produces:
- `dist\PlayStation Visual Lab.exe` (100% self-contained single-file GUI executable — all shaders and 4K Earth textures are embedded, with zero console popup window when double-clicked)
- `dist\PlayStation-Visual-Lab-v1.0.0-Windows-x64.zip`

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
| `[` / `]` | Decrease / Increase audio input gain |
| `Space` / `R` | Pause / Restart animation |
| `Backspace` | Reset visual & colour settings to factory defaults |

---

## Legacy Browser Prototype (`v0.1`)
The original zero-dependency WebGL2 prototype remains available in `web/` (`npm start` → `http://127.0.0.1:4173`, `npm test`). See `docs/ARCHITECTURE.md` and `docs/EMULATOR_ACCURACY.md` for research notes.
