# Project status: 12 December 2026 (v1.0.0 Cross-Platform Release; earlier sessions below)

## v1.0.0 Release (Sessions 3 & 4 — macOS Apple Silicon + Windows 11 RTX PRO 4500)

All 10 PlayStation 3 and PlayStation Portable audio visualisers, console theme colour tables, zero-driver system-audio loopback, zero-API-key "Now Playing" HUD overlays, and standalone macOS `.dmg` & single-file Windows `.exe` builds are complete and verified across both platforms.

### Delivered in v1.0.0

- **Complete 10-Visualiser Catalogue (`native/crates/scenes/`):**
  - **PS3 (`XMB Music Player`):**
    1. `ps3/xmb-waves` — Dual 3D silk ribbons + bokeh sparkles using measured PS3 monthly Original colours & time-of-day brightness (`theme.rs`).
    2. `ps3/canyon` — 155 s procedural demoscene loop matching the 235 s 1080p RPCS3 `acc1` timeline (cobalt ocean valley, silvery snow, pale-sky rushing violet/obsidian shards & star-sparks, emerald aurora ridges, bronze dunes, convex motion-streaked olive hill dome) at locked 60 FPS on Retina.
    3. `ps3/gaia` — Ray-traced 3D Earth with all **8 RPCS3 orbital camera angles** (`Auto Cycle` + manual `C`/`V` selection) and instant switch between **`PS3 Classic`** (audited against 1:1 pixel crops of lossless 1080p RPCS3 `F12` stills: 3D bump-embossed dusty-rose stratocumulus clouds, pure pitch-black night hemisphere, grazing cloud-peak coral/cyan RSX HDR bloom, `2048x1024` console landmass footprint, ~4 px icy-cyan/sunset-horn limb) and **`High-Res (4K)`** (`4096x2048` NASA Blue Marble + 8K-sourced MODIS clouds + 4.8K NOAA DMSP night city lights).
  - **PSP (`PSP 6.61 Visual Player`):**
    4. `psp/wave` — Audio-reactive PSP XMB wave ribbon.
    5. `psp/dot-spectrum` — 12×14 glowing LED matrix (drops cleanly to zero lit LEDs on silence in `Enhanced` mode; preserves 1-row PSP hardware baseline in `Authentic` mode).
    6. `psp/nebula` — Hardware-instanced 480-quad additive bokeh particle renderer (<0.1 ms/frame on Retina/4K).
    7. `psp/oscilloscope` — 5 rising-zero-crossing phase-triggered Catmull-Rom harmonic waveform strands.
    8. `psp/bars` — Symmetrical centre-baseline block spectrum with ghost peak trails.
    9. `psp/green-curl` — 3D double-strand glowing bead figure-8 curl matched to lossless PPSSPP Mode 6 AVI.
    10. `psp/paper-ripple` — Warm handmade parchment with continuous hair-thin calligraphic sepia flourishes matched to lossless PPSSPP Mode 7 AVI.
  - **Theme Colour Override & Reset:** Selecting any fixed console `Theme Colour` immediately resets ad-hoc `Hue shift` to `0°` and applies across all 10 visualisers; `Original (Date & Time)` preserves stock console palettes; `Reset to Defaults` (`Backspace`) restores factory settings.
- **Strictly Separated Zero-Driver System Audio vs Microphone (`audio_live.rs`, `macos_tap.m`):**
  - **macOS 14.2+:** Native Objective-C Core Audio Global Process Tap (`CATapDescription` / `AudioHardwareCreateProcessTap`) wrapped in a pure tap-only private Aggregate Device (zero physical subdevices attached, unmuted digital speaker mixdown, never opens any microphone).
  - **Windows 10/11:** Default WASAPI output device opened in loopback mode (never falls back to microphone), with a 90 ms idle-callback silence reset.
  - **Microphone / Line-in:** Isolated behind its own explicit `Live: Microphone / Line-in` option.
- **Switchable PS3 XMB & PSP 6.61 "Now Playing" Overlays (`overlay.rs`, `now_playing.rs`):**
  - Cycle `Auto (Match Console)` → `PS3 XMB Overlay` → `PSP 6.61 Overlay` → `Off` via `O` or the sidebar.
  - Zero-setup, zero-API-key background poller reading track, artist, album, track index, codec, live elapsed/total timeline, and square **album cover art** (rendered on both PS3 XMB and PSP 6.61 HUDs) via native WinRT `GlobalSystemMediaTransportControls` on Windows and non-intrusive `NSWorkspace` JXA on macOS (Apple Music, Spotify, Windows Media Player, VLC, VOX, foobar2000, TIDAL, and web players).
- **Cross-Platform Verification & Packaging (`tools/`):**
  - `cargo test --workspace`: **43 passed, 0 failed** on both macOS Apple Silicon (Metal) and Windows 11 (`DESKTOP-VS1DELP`, RTX PRO 4500 Blackwell, Vulkan/DX12).
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings** on both platforms.
  - `tools/package-macos-dmg.sh` → signed `PlayStation Visual Lab.app` + drag-to-Applications `PlayStation-Visual-Lab-v1.0.0-macOS-arm64.dmg`.
  - `tools/package-windows.ps1` → single-file standalone GUI executable `PlayStation Visual Lab.exe` (`PlayStation-Visual-Lab-v1.0.0-Windows-x64.zip`).

---

## Session 2 (9 Nov 2026, Windows PC `DESKTOP-VS1DELP`, Claude Code in Claude Desktop)

Full timestamped log: `Documents\psvl-captures\RUNLOG.md` (outside git). Captures, manifest and contact sheets are in `Documents\psvl-captures\` too. Nothing from there is committed.

**How the emulators were driven.** This session had **no desktop computer-use tools**, so it used the runbook appendix route: PowerShell drives the windows (Win32 focus plus key events), and .NET window-region screenshots are used for looking only. All capture data comes from the emulators' own capture features.

### Done (run, with output)

- **Native app on Windows** (RTX PRO 4500 Blackwell, driver 596.36):
  - `cargo test --workspace`: **35 passed, 0 failed**, including the 6 headless GPU tests on the RTX.
  - Release windowed runs with `--frames 600 --source pulse`, 1280x720, Bgra8Unorm, AutoVsync:

    | Backend | Avg FPS | Worst frame | Device recoveries |
    |---|---|---|---|
    | Vulkan | 238.8 | 6.4 ms @ frame 43 | 0 |
    | DX12 | 239.2 | 8.6 ms @ frame 1 | 0 |

    About 240 is the primary display's refresh rate (vsync-bound), not headroom.
- **RPCS3 updated in place** to **0.0.43-20574-8183f6e3**: the official `rpcs3-binaries-win` 7z, sha256 verified, extracted over the existing install at the user's request.
  - `config\` and `GuiConfigs\` were backed up first to `psvl-captures\rpcs3\backup-20261109\`. The archive overlaps only program files, themes, test ELFs and the stock `gamecontrollerdb.txt`. `rpcs3_old\` was not touched.
  - Capture settings (old values in RUNLOG): 1920x1080, scale 100, VSync on, Record With Overlays off, trophy popups off.
- **PS3 XMB boots** in RPCS3 (Vulkan, about 60 FPS) via `rpcs3.exe <dev_flash>\vsh\module\vsh.self`. The first boot on a new build spends about 25 minutes precompiling shaders and PPU modules (one-time, cached).
  - Theme, Colour, Background and Font are all **Original**. The wave shows November's bronze/brown.
- **XMB idle reference captures (RPCS3):**
  - 15 F12 stills: lossless PNG, 1920x1080, RPCS3's own output.
  - One 30 s F11 recording: MPEG-4, 1080p60.
  - Contact sheet `contact-sheets\ps3-xmb-idle_rpcs3-0.0.43-20574.png`, and 17 manifest rows with SHA-256 (`confidence = unverified-vs-hardware`).
- **PS3 music visualisers work in RPCS3** (Visual Player). Route:
  1. Copy audio into `dev_hdd0\music\`.
  2. Remove `dev_hdd0\mms\` so the XMB rebuilds its media database at boot. Accept "The database on the system storage will be rebuilt" with PS, then OK. This is from RPCS3 issue #18601.
  3. In XMB > Music, play a track. Triangle opens the panel; its "Visual Player" entry has the shortcut Square.
  - **Square cycles exactly three: Canyon -> Gaia -> Waves -> Canyon.** Waves is the default at playback start.
    - Canyon's palette varies a lot: white, pale, teal, green with sky, even purple.
    - Gaia is a roughly 30 s animation: black space, then the Earth rises from the bottom edge, then a rotating close-up with sun glint and city lights.
  - **Captured:** each visualiser with each psvl stimulus (silence, frequency sweep, 75 BPM pulse) and with one real track (the user's own "Dark & Long", not committed). Each set has 5 F12 stills, then a separate 30 s F11 recording; Gaia also has 5 stills after its recording.
  - The stimuli are bit-exact 24x loops of the 8 s MP3s (`psvl-audio\looped-193s\`, with SHA256SUMS), so a single play covers all three modes.
  - 93 manifest rows. Contact sheets: one per visualiser (rows = silence / sweep / pulse) and one for the real track.
- **PPSSPP** master **`bf11170ed407`** (9 Nov 2026), from the official buildbot (`builds.ppsspp.org`, no GitHub login needed). It's in `Documents\psvl-emulators\ppsspp-bf11170ed407\`, portable, with its own `memstick\`. PSP model 1 (PSP-2000/3000), rendering 1x.
- **`tools/dlna_test_server.mjs`**: a Node DLNA media server with no dependencies. It serves the psvl MP3s read-only to a PS3 (XMB > Music > Search for Media Servers). Discovery, Browse and Range GET were verified from this PC. RPCS3 can't use it (see blockers), but a **real PS3 can**, which avoids needing a USB stick.

### Blockers and findings

- **RPCS3 music sources (correction).** An earlier entry in this session wrongly called the visualisers blocked. Only the USB and network routes fail:
  - The XMB never lists `dev_usb000` as a USB device.
  - "Search for Media Servers" says "An Ethernet cable is not connected" (MAC Address "-": no emulated NIC for the VSH).
  - The HDD route with a DB rebuild works (above). The evidence is still in `psvl-captures\rpcs3\blocker-evidence\`.
- **Driving the music player blind:** a 60 ms key hold for Square was sometimes dropped, so one take was mislabelled (renamed; the user caught it). 150 ms works. The Repeat icon's states look identical, which is why looped stimuli were used instead. The emulated PS3 rebooted itself once (22:26), cause unknown.
- **RPCS3 recorder** (superseded in part by the 12 Nov accuracy pass below: the frame loss is a design flaw in the recorder, not load). This build reads `config\recording.yml` only at start-up, as **nested `Video:` / `Audio:` sections** (`rpcs3/Emu/Io/recording_config.h`). The old flat file is silently ignored (you get 720p30 at about 2 Mbps).
  - Bundled encoders: ffv1, h263, mjpeg, mpeg4 (video); aac, ac3, pcm_s16le (audio). The FFV1 combinations failed (container and audio constraints, details in RUNLOG).
  - **Working: mpeg4 at 1920x1080, 60 fps, 60 Mbps target**. It drops frames: about 6% when used alone, about 19% while F12 stills are taken at the same time. Motion analysis should therefore use the stills' timestamps or a real-console capture.
- **Displays differ from the runbook.** DISPLAY1 is 5120x1440 @ 240 Hz (primary, 100%), DISPLAY2 is 2560x1440 @ **30 Hz** (125%), DISPLAY3 is 1080x1920 portrait @ 60 Hz.
  - Desktop grabs on DISPLAY2 hold only 30 unique frames/s. The one ddagrab clip taken there is labelled not motion-grade.
  - ddagrab `output_idx`: 0 = DISPLAY1, 1 = DISPLAY2, 2 = DISPLAY3.
- `gh` token on the PC is invalid, so GitHub `origin` was not pushed. The branches are pushed to the user's Gitea instead: remote `gitea` = `http://192.168.1.111:3000/lukabratzee/playstation-visual-lab.git` (`main`, `session-1-native`, `session-2-emulators`, tag `v0.3-snapshot`).
- GPU: about 28 GB of the 32 GB VRAM is held by the user's local AI model. RPCS3 adds about 0.6 GB; the native app and PPSSPP need far less. GPU time, not VRAM, is the thing to watch if the model is busy during a capture.

### PSP (PPSSPP), 11 Nov

- **Firmware 6.61:** downloaded with the user's approval from Sony's update server. MD5 `6be8878f475ac5b1a499b95ab2f7d301` matches the hash in Sony's URL. Installed via Settings > Tools > PSP Firmware > Install PSP firmware update; opening the PBP as a game does not install it. The PSP XMB boots.
- **Capture path:**
  - Stills: Debug > Take screenshot, with `ScreenshotMode = 1` (GameImage) and `ScreenshotsAsPNG = True`. That gives PNG at the native 480x272.
  - Recordings: File > Record > Record display, which writes **lossless FFV1 BGRA at 59.94 fps with no dropped frames**. The video has no audio.
- **Idle:** 10 stills and a 30 s recording.
- **Visual Player:** play a Memory Stick track, open the Triangle panel, choose "Visual Player" (shortcut Square). It opens a picker strip: **OFF, 1 wave (the tile is blue, but it draws in the theme colour), 2 dot-matrix spectrum, 3 particle nebula, 4 oscilloscope, 5 bars, 6 green with a light curl, 7 brown paper texture, RANDOM.**
  - The picker opens on the current mode, which carries over between tracks.
  - Left stops at OFF without wrapping, so selection is "Left x9, then Right x N".
  - The PSP shows no names; the names above are descriptive.
- **Captured:** all 7 modes with silence, sweep and pulse. Each set has 5 stills and a separate 30 s recording.
  - The stimuli are bit-exact 60x loops (`psvl-audio\looped-482s\`).
  - Contact sheets: one per mode (rows = silence / sweep / pulse), plus an overview and an idle sheet.
### Test matrix coverage (`REFERENCE_CAPTURE.md` section B), 12 Nov

| Run | PS3 (RPCS3: Waves, Canyon, Gaia) | PSP (PPSSPP: modes 1-7) |
|---|---|---|
| Idle XMB background | done | done |
| A silence | done | done |
| B 75 BPM pulse | done | done |
| C frequency sweep | done | done |
| D normal music ("Dark & Long", the user's own track) | done | done |
| E the same track 6 dB quieter | done | done |

- **E source:** made with `ffmpeg volume=-6dB` and re-encoded as AAC 256k. Measured mean -18.4 dB against the original's -12.4 dB. On the PSP it only played once remuxed to the `mp42` brand; the `M4A ` brand was silently ignored. Hashes are in `psvl-audio\user-music-gain\SHA256SUMS`. Not committed.
- **Gain response is visible:** PSP bars, oscilloscope and dot spectrum are clearly lower at -6 dB; PS3 Waves highlights and Canyon ridges are lower. **Gaia's camera path differs between runs**, so it can't be compared frame-for-frame on gain.
- **Contact sheets:** `psp-vis-all_..._music-gain_cols-D03-D05-E03-E05.png` and `ps3-vis-all_..._music-gain_cols-D-E.png`.
- **Manifest:** 354 rows in total.
- On 12 Nov the PC had two monitors: a 2560x1440 primary and a portrait 1080x1920. RPCS3 ran with its window off-screen and was steered by F12 look-frames, which don't depend on the window.

### Accuracy pass, 12 Nov (day): source review, recorder fix, colours

Full notes: [`EMULATOR_ACCURACY.md`](EMULATOR_ACCURACY.md). Everything below was run; emulator output is still `unverified-vs-hardware`.

- **Source read at the build commits** (checkouts in `Documents\psvl-emulators\src\`, outside the repo; nothing copied in).
- **RPCS3 had been ignoring part of my settings.** `config.yml` was in a 2023 format and this build silently drops keys it no longer knows. The log's "Used configuration" shows what really ran on 9-12 Nov: VSync **off** (not on, as earlier notes said), default shader mode, NTSC vblank fix off. Manifest notes corrected.
- **Accuracy profile `acc1`** now applied with the right key names: 59.94 Hz vblank, single-threaded shader recompiler, ultra shader precision, strict rendering, accurate SPU floats, all PPU accuracy flags, tighter sleep timers. Controlled restarts showed it does **not** change how the visualisers look; it is the documented baseline from here on.
- **Why PS3 recordings lost frames (the "10-25% dropped").** RPCS3's recorder rounds each frame's wall-clock time onto a 60-per-second grid and discards a frame whose slot is taken. Depending on a timing phase it keeps every frame or exactly every other one, and a short emulator stall can flip it mid-take. The emulator itself delivers frames evenly (its log shows 16-17 ms spacing). A window on the 30 Hz main screen makes it worse.
  - Method now: window off-screen, each 30 s take checked from its timestamps, up to five takes, best kept. `psvl-captures\rpcs3\recording-stats_acc1.txt` lists every kept take.
- **PS3 visualisers re-captured with `acc1`** (file tag `_acc1`): Waves, Canyon, Gaia x silence, pulse, sweep, "Dark & Long", "Dark & Long (-6 dB)". Each set has 5 or 10 stills and a 30 s recording.
  - 12 of 15 recordings lose 0-2 frames out of about 1,812. The other three: Gaia on the sweep 176 lost, Canyon on silence 139, Canyon on the sweep 12.
  - Extras: a normal-music set on a second track ("Alberto Balsalm", Waves and Gaia; captured by mistake when the album moved on, kept and labelled), Waves on a 320 kbps **MP3** copy of "Dark & Long", and a fresh 10-still + 30 s idle XMB set.
- **MP3 audio is fine.** The sweep as recorded through RPCS3 matches the test file on a spectrogram, loop for loop. The MP3 copy of the music track plays and drives Waves like the AAC original.
- **Canyon is a loop of about a dozen scenes (about 155 s), and it has a second, soft pastel look.** A 235 s recording of each exists. What switches between crisp and pastel is not understood (details and the disproved rule are in the accuracy notes). Earlier pastel sets are kept as `acc1-washed` and `acc1-startedOnCanyon`.
- **PS3 theme colours, without touching the PC clock:**
  - The XMB's own Settings > Theme Settings > Colour has **12 fixed colours** plus "Original": silver, gold, light green, pink, green, violet, teal, blue, purple, amber, brown, red. Three stills of each (`acc1-colour01..12`).
  - RPCS3's `Console time offset (s)` shifts the emulated clock. With Colour = Original: stills at 00:30, 03:00, 06:00, 09:00, 12:00, 15:00, 17:00 and 21:00 on 12 Nov (brightness by time of day: near black at night), and on the 20th of each other month at 13:00 (month colour).
  - **"Original" does not reuse the 12 fixed colours.** Its monthly colours are softer and different (January khaki, March taupe, May slate, September peach, December rose, for example). Contact sheets: `ps3-xmb-idle_..._acc1_time-of-day_12nov.png`, `..._month-colours_20th-1300.png`, `..._theme-colours-01-12.png`.
- **PSP re-captured with PPSSPP's accurate path** (file tag `_acc1`): software renderer ("slow, accurate" in PPSSPP's own UI), interpreter CPU, no function replacements, no anisotropic filtering. It shows the PSP's real 16-bit colour steps, which the Vulkan captures smooth away (30 distinct levels against 71 in the same patch of the idle gradient). Recordings stay lossless and frame-exact.
  - PPSSPP ran at half speed on the 30 Hz main screen (its vsync follows the monitor) and at full speed on the 60 Hz side monitor, so it runs there.
  - **Captured:** idle XMB (10 stills, 30.8 s), all 7 Visual Player modes x silence, pulse, sweep, "Dark & Long" and "Dark & Long (-6 dB)" (5 stills and a recording each), plus modes 2 and 5 on the MP3 copy. Every set checked against its picker snapshot (track and mode).
  - Recordings hold about 1,845 frames (30.8 s of PSP time) for modes 1, 2, 4, 5; mode 3 about 1,620-1,660 (it runs at about 90%); mode 7 was re-recorded with 75 s takes (about 1,890 frames) because it runs at about 42%.
  - **PSP theme colours:** Settings > Theme Settings > Color has "By Month" plus **34 fixed colours**; the last 12 are the monthly set, in the same order as the PS3's 12. Two stills of each (`acc1-colour01..34`). The PSP has no clock offset in PPSSPP, so time-of-day was not varied.
  - Contact sheets: `psp-vis-all_..._acc1-software_rows-...png`, `psp-xmb-idle_..._acc1-software_theme-colours-01-34.png`.
- **The 30 Hz main screen is behind most of the capture trouble:** it halves PPSSPP's speed and worsens RPCS3's recorder. Keep emulator windows off it (off-screen or on the 60 Hz monitor); the captured picture is the emulated one either way.
- **Manifest:** 994 rows, every file hashed. `psvl-captures\RUNLOG.md` has the timeline.

### Still open (not coverable from the emulators here)

- **Real consoles.** The emulators are a reference, not the truth. PS3 through the HD60 S+ is the main missing source. The PSP-3000's component output can't go through the HD60 S+, so PPSSPP stays the PSP reference for now.
- **PS3 colour variants on hardware.** Captured in RPCS3 on 12 Nov (fixed colours, months, times of day). Still to check on the real PS3: which day of the month the colour changes, and the hours at which brightness changes.
- **Canyon: crisp or pastel.** What switches between its two looks is not understood, and whether the pastel look is real is unknown. Needs the real PS3 (see `EMULATOR_ACCURACY.md`).
- **PS3 motion timing:** 12 of the 15 `acc1` visualiser recordings are full-rate (0-2 frames lost in 30 s), but RPCS3 itself stalls for about 120 ms a few times a minute and its recorder stamps frames by wall clock. Frame-exact motion still needs the real PS3 or a patched recorder.
- **PSP audio/video sync:** PPSSPP's display recording has no audio; "Record audio" exists if needed.
- **Silence-to-music transition** (section A.4) not captured.
- **RSX/GE instrumentation** (A.5) not done.
- **PSP RANDOM** not captured (it picks among the 7).
- **Older PSP firmware** not tried.

---

# Session 1: 8 November 2026 (Apple Silicon baseline + first native slice)

Baseline for every diff below: git tag `v0.3-snapshot` (the untouched v0.3 archive, zip sha256 `fb8981367c97810d567cd695849fce60a83a90cdd866adb18ed2d785c0ff678a`).
Everything in "Done" was run in this session and has tool output behind it. Anything not in "Done" says what is missing.

## Machine

MacBook Pro `MacBookPro17,1`, Apple M1, 16 GiB, macOS 26.6.2 (arm64). Xcode CLT, Swift 6.4, git 2.54.0, Node v26.3.0, npm 11.16.0, Python 3.14.5, CMake 4.3.3, ffmpeg 8.1.1 (libmp3lame), Homebrew.
Rust: `rustc 1.91.1 (ed61e7d7e 2025-11-07)`, `cargo 1.91.1`, host `aarch64-apple-darwin`, rustup `stable`. No tools were installed (all were already present); `cargo` downloaded the 329 locked crates into `~/.cargo` as usual. `native/target/` (git-ignored build output) is about 2 GB; `cargo clean` reclaims it.

## Done

### Browser baseline (v0.1, unchanged code)

- `npm test`: 4 of 4 pass. `npm run check`: exit 0.
- `npm start`, opened in Chromium (Playwright): WebGL2 renderer `ANGLE (Apple, ANGLE Metal Renderer: Apple M1)`. All seven studies (PS3: XMB Waves, Gaia, Canyon; PSP: XMB Waves, Spectrum, Water Ripple, Particles) switch and render, HUD reads 60 FPS on each. Console: one `favicon.ico` 404, no JS or GLSL errors. Screenshots are in `../.playwright-mcp/` (outside the repo).
- Local file path: the generated 8 s 75 BPM WAV loads, plays (`paused=false`) and `currentTime` advances in real time (3.11 s to 5.11 s across a 2 s wait). **Not verified:** that sound leaves the speakers exactly once, and that the visuals respond convincingly. Those need your ears and eyes (checklist B).
- **KI-1, PSP Particles Study (v0.1 defect, recorded, not fixed).** Particles show flat horizontal edges from about 3 s after page load, and the field thins over time. Reproduce: `npm start`, PSP tab, Particles Study, wait 10 s. Cause, from reading `pspParticles` in `web/shaders.js` (not yet proven by a fix): each particle drifts `t*speed` cells in y, leaving the 3x3 cell neighbourhood of its home cell, so it is clipped at row boundaries. Not fixed because the browser is a throwaway harness (ADR-001) and the plan's baseline gate accepts recorded reproducible failures. The native XMB scene keeps every particle inside its own cell to avoid this pattern.

### Native slice (`native/`, Rust workspace, 2,393 lines including tests)

| Crate | Contents |
|---|---|
| `psvl-core` | `AnimationClock` (real-time, fixed-step, pause, reset, seed), `SceneSettings`, `FidelityMode`, `SpectrumFrame` |
| `psvl-audio-core` | `AudioSource` interface, `SyntheticSource` (silence, tone, 75 BPM pulse, sweep: same maths as `tools/generate_reference_audio.py`), `Analyzer` (radix-2 FFT, Web Audio-style bands, RMS, silence flag) |
| `psvl-scenes` | `Scene` trait, scene catalogue, `XmbWaves` WGSL study (labelled experimental) |
| `psvl-app` | winit + wgpu + egui host, binary `psvl` |

- **Pins** (`native/Cargo.lock`, 329 packages): wgpu 27.0.1 (wgpu-core 27.0.3, wgpu-hal 27.0.4), naga 27.0.3, winit 0.30.13, egui / egui-wgpu / egui-winit 0.33.3, bytemuck 1.25.2, pollster 1.0.1. `resolver = "3"` with `rust-version = "1.91"` made Cargo skip egui 0.37.0 (needs Rust 1.95).
- **Tests:** `cargo test --workspace`: **35 pass, 0 fail** (4 CLI, 14 audio-core, 9 core, 2 WGSL validation/layout, 6 headless GPU). `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- **What the tests prove:**
  - Native `pulse` and `sweep` signals match golden values taken from the real Python generator to 1e-9.
  - The CPU uniform struct has exactly the byte layout the WGSL declares.
  - Rendered on the M1 over Metal: frames are not blank, are **byte-identical** for the same clock/seed/audio, change with time, change with seed, and **Authentic mode ignores audio while Enhanced mode reacts**.
- **Real windowed runs** (Metal, Apple M1, surface `Bgra8Unorm`, `AutoVsync`, 2560x1440 physical = 1280x720 logical at scale 2.0). Frame rate is vsync-bound at about 60, so it shows the app keeps up, not how much headroom exists.

| Run | Frames | Avg FPS | Worst frame |
|---|---|---|---|
| debug build, pulse | 120 | 57.8 | 92.2 ms |
| release, pulse | 600 | 59.7 | 42.9 ms |
| release, audio off | 300 | 59.6 | 51.3 ms |
| release, silence | 300 | 59.7 | 49.0 ms |
| release, 440 Hz tone | 300 | 59.6 | 46.7 ms |
| release, sweep | 300 | 59.7 | 50.1 ms |
| release, authentic + fixed-step, pulse | 300 | 59.7 | 48.8 ms |
| release, pulse (x2, worst-frame index added) | 300 | 59.7 / 59.6 | 44.7 ms at frame 2 / 55.0 ms at frame 1 |

  The worst frame is always frame 1 or 2: a start-up hitch, not recurring stutter.
- **Device loss, run for real:** `--debug-lose-device-at 100` calls `device.destroy()` on Metal. Log: one failed swapchain acquire, then `GPU device lost (Destroyed)`, rebuild of device + scene + egui renderer, `recovered on "Apple M1" / Metal`, and all 300 frames presented (`device_recoveries=1`, avg 59.4 FPS).
  - **First attempt hung** (more than 64 MB of log lines): wgpu 27 only dispatches the lost-callback from `poll`, and my loop returned on the acquire error before polling. Fixed by polling every frame and capping consecutive surface failures (120) with a fatal error instead of a silent retry.
- Release binary: 9.5 MB arm64 Mach-O (`native/target/release/psvl`).

### Reference audio for the consoles (local, outside the repo)

`../psvl-audio/`: `psvl_silence`, `psvl_75bpm_pulse`, `psvl_frequency_sweep` as 16-bit 44.1 kHz WAV (generated by `tools/generate_reference_audio.py`) and 320 kbps CBR 44.1 kHz MP3 (ffmpeg/libmp3lame), plus `SHA256SUMS`. The MP3s carry normal encoder delay/padding; quote the file hash in the capture manifest.

## Attempted, not verified

- **macOS system-audio capture spike** (`native/spikes/macos-audio-tap/`): Swift Core Audio process tap, global stereo, `.unmuted`, private aggregate device, analysis only, explicit teardown, packaged as an `.app` with `NSAudioCaptureUsageDescription`. **Compiled and signed (ad hoc), never run:** running it triggers macOS's System Audio Recording consent prompt, which needs you present (checklist C). No feasibility claim until that output exists.

## Not done

- **No emulator was run**, and **no console was captured.** Both need you (below). No effect is reported as authentic, and `references/manifest-template.csv` still holds only its two `EXAMPLE_NOT_CAPTURED` rows.
- **Not exercised in the app** (code paths exist): fullscreen (F), Retina scale-factor change between displays, interactive resize, minimise. **I have not seen the egui panel**: I have no screen access, so its layout needs your eyes (checklist A).
- **Genuine hardware GPU loss** (reason `Unknown`) goes through the same callback and recovery code as the `Destroyed` case tested above, but was not triggered.
- **Windows / Vulkan / DX12:** code is portable (`WGPU_BACKEND` override, Vulkan+DX12 default on Windows) but never compiled or run there.
- Native file playback and audible output, MP3/FLAC/AAC decoding, onset/tempo in `SpectrumFrame`, `SceneSettings` aspect/resolution/colour transform, Gaia, Canyon, all PSP scenes.

## Waiting on you (checklist)

**A. 2 minutes, native app.** `cd native && cargo run --release -p psvl-app -- --source pulse`. Check the panel looks right, waves animate, Space pauses, F goes fullscreen, H hides the panel, Authentic vs Enhanced changes whether audio moves the waves. A window opens on your screen.

**B. 2 minutes, browser audio.** `npm start`, choose your own track: confirm sound comes out **once** and the visuals respond.

**C. 1 minute, system-audio spike (permission prompt).** Start any audio, then `sh native/spikes/macos-audio-tap/build-and-run.sh run 10`. Allow *System Audio Recording* when asked. Paste back the `RESULT` / `VERDICT` lines. Exit codes: 0 audio observed, 3 only silence (nothing playing, or permission denied), 4 no buffers, 1 API error.

**D. Console details and captures** (use `psvl-audio/` MP3s as stimuli; keep captures outside the repo; add metadata rows to a *copy* of `references/manifest-template.csv`):
- *Answered by you:* Elgato **HD60 S+**; both PS3s on the latest system software; PSP-3000 cable is **component**. The HD60 S+ is HDMI-only, so **no PSP capture** with current gear: PPSSPP is the PSP reference (see `CONFIRMED_CAPTURE_HARDWARE.md`).
- *Still needed:* exact PS3 and PSP firmware numbers (PS3: Settings > System Settings > System Information). Plug the HD60 S+ into this Mac: it was **not detected** (not on USB, not an AVFoundation device) when I checked.
- *Live PS3 capture:* PS3 -> HD60 S+ -> Mac. I can grab frames straight from the capture device with `ffmpeg` (no OBS needed; macOS will ask once to allow Camera access for the app running me) or via OBS. You drive the PS3 menus and music player; I look at frames and say what to try next. Use the `psvl-audio/` MP3s as stimuli.

**E. Emulators.**
- *RPCS3:* official **macOS arm64 builds exist and are current**. Verified via the GitHub API on 8 Nov 2026: repo `RPCS3/rpcs3-binaries-mac-arm64`, release `0.0.43-20573` (published the same day), asset `rpcs3-v0.0.43-20573-47599599_macos_aarch64.7z` (33 MiB). A GitHub tracking issue (April 2026) reports tests on an M1 with macOS 26.3 (search-result summary, not opened). **Not verified:** that the PS3 VSH/XMB boots on Apple Silicon. Recommendation: do the XMB work on your Windows PC (Vulkan), as you suggested. It needs PS3 firmware (`PS3UPDAT.PUP`) from your own console or Sony's official update page: please download it yourself; I will not fetch or ship firmware.
- *PPSSPP:* the XMB needs **1.21, unreleased** (latest stable is v1.20.4, 16 May 2026), so use a `master` CI build. **No source build is needed**: the `Build` workflow on `master` publishes artifacts, e.g. run `42496782053` (commit `9dc79eb81d`, 8 Nov 2026): `Windows x64 build` (75 MiB), `Windows ARM64 build`, `macos-latest build` (40 MiB), Linux and iOS. Download needs a GitHub login (the `gh` already logged in here works) and artifacts expire, so resolve the newest *successful* run first: `gh run list -R hrydgard/ppsspp -w Build -b master -s success -L 1`, then `gh run download <run-id> -R hrydgard/ppsspp -n "Windows x64 build"`. You supply PSP firmware 6.61 from Sony's official update page (same rule as above). **Download speed:** measured on 8 Nov 2026 from the Mac, the artifact's Azure blob host ran at about 32 KB/s (75 MiB would take roughly 40 minutes) while an ordinary GitHub release asset ran at about 1.6 MB/s. The PC may route better; otherwise build from source there (Visual Studio 2022 and CMake are installed).
  - *Correction:* an earlier version of this file said a source build was needed. That came from PPSSPP's dev-builds web page, which lists only Linux; the CI artifacts are the better source.

**F/G. Windows PC: reached over SSH and set up** (the PC is `192.168.1.6`, user `luke`; the old `192.168.1.217` entry in `~/.ssh/config` is stale). What is left for you: run `gh auth login -h github.com` once in a normal terminal on the PC (the stored token is unusable over SSH), update RPCS3 in-app if you want the current build, and download PSP firmware 6.61 from Sony's page. Details and first steps are in the next section. The repo is private: https://github.com/Lukabratzee/playstation-visual-lab (work on branch `session-1-native`, `main` is the untouched v0.3 snapshot).

## Resume on the Windows PC (`DESKTOP-VS1DELP`, 192.168.1.6)

Found over SSH on 8 Nov 2026 (read-only inventory, plus the transfers below):

- **Machine:** Windows 11 Pro 10.0.26300; NVIDIA RTX PRO 4500 Blackwell (driver 32.0.15.9636); Visual Studio 2022 Community (VC tools); Rust 1.93.0 MSVC; git 2.53; gh; cmake; node; ffmpeg (WinGet); the `claude` CLI; 50 GiB free on C:. A desktop session (`luke`, console) was logged in.
- **Project:** `C:\Users\Luke\Documents\playstation-visual-lab`, branch `session-1-native`, transferred as a git bundle because **GitHub credentials do not work over SSH** (Windows Credential Manager is unusable there, and the PC's `gh` reports an invalid token).
- **Test audio:** `C:\Users\Luke\Documents\psvl-audio\` (3 WAV, 3 MP3 and `SHA256SUMS`; hashes verified identical to the Mac's).
- **RPCS3:** `C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64\rpcs3.exe`. The folder name is only the first version you downloaded; the in-app updater has since moved it to **0.0.39-18847** (25 Feb 2026), with the previous build in `rpcs3_old\`. Its `dev_flash` reports firmware **4.90** (`vsh.self` present) and `PS3UPDAT.PUP` sits alongside. The current release is 0.0.43-20573, so update in-app before capture work. Your consoles are on the "latest" firmware (number not yet read): record any difference in the manifest.
- **PPSSPP:** not installed, and not staged (see the download-speed note in checklist E).
- **Display and capture tools:** 2 monitors, primary 1920x1080 @ 60 Hz, 125% scaling. ffmpeg 9.0.2 has `ddagrab`, `gdigrab`, `dshow`, lossless FFV1, libx264 and NVENC.
- **Claude Desktop:** **not found** on the PC (no installed package named Claude, no `%LOCALAPPDATA%\AnthropicClaude`). If it lives somewhere unusual, ignore this; otherwise it is the first thing you need (below).
- **Prepared for the session:** `C:\Users\Luke\Documents\psvl-captures\` (outside git) with `rpcs3\`, `ppsspp\`, `native\`, `contact-sheets\`, `manifest.csv` (header only) and `RUNLOG.md`.

**How the emulators get driven.** Playwright only drives *browsers*, so it cannot control RPCS3 or PPSSPP. The plan is **Claude Desktop with Computer use** on the PC, following `docs/EMULATOR_RUNBOOK.md`. The short version:

- Computer use is for the emulator windows only. Terminals and IDEs are click-only for it, so shell work (git, cargo, ffmpeg, file copies) goes through the session's own shell tool.
- Computer-use screenshots are for *looking* (navigation, checking state). Measurement-grade frames come from the emulators' own capture: RPCS3 **F12** screenshot and **F11** recording, PPSSPP **Take Screenshot** and **File > Record > Record Display**; lossless `ffmpeg ddagrab` is the fallback. All were confirmed from the emulators' source or UI strings on 8 Nov 2026; the runbook marks what still needs checking on screen.
- Boot paths: RPCS3 **File > Boot VSH/XMB**; PPSSPP **File > Load XMB (VSH)**, which **only works with firmware 6.61**.
- The runbook lists what is pre-approved (RPCS3 in-app update, PPSSPP build download or build, files under `psvl-captures\`, emulator settings with old values logged) and what is not (drivers, any account or PlayStation Store, firmware from non-Sony sources, deleting user data, changing the system clock).

Start the session in **Claude Desktop on the PC** with the project folder `C:\Users\Luke\Documents\playstation-visual-lab` and paste: *"Read docs/EMULATOR_RUNBOOK.md and docs/STATUS.md (section 'Resume on the Windows PC'), then carry out the runbook. Use Computer use only for the emulator windows and your shell tool for everything else. Follow the runbook's approved and not-approved lists, time-box each goal, log to psvl-captures\RUNLOG.md, and finish with the hand-off checklist from STATUS.md."*

## Remaining steps, in order

| # | Step | Who | Specified in |
|---|---|---|---|
| 1 | Install Claude Desktop on the PC, sign in, turn on Computer use (Settings > This computer); run `gh auth login -h github.com`; put the PSP 6.61 update file on the PC | you | runbook section 1 |
| 2 | Native app: `cargo test --workspace` and Vulkan / DX12 runs on the RTX | Claude (shell) | runbook section 7 |
| 3 | RPCS3: update, boot the XMB, capture XMB idle, enumerate and capture the music visualisers | Claude (Computer use) | runbook section 6 |
| 4 | PPSSPP: get a `master` build, install 6.61, XMB, Visual Player enumeration and captures | Claude (Computer use) | runbook section 8 |
| 5 | Contact sheets, manifest rows with hashes, run log, this file updated with real results and blockers | Claude | runbook sections 9 and 10 |
| 6 | Your hand-off checklist | you | below |
| 7 | PS3 live capture (HD60 S+), then side-by-side with the emulator and the native app | you set it up, Claude compares | below, backlog |
| 8 | Mac-side checklists A to C (app look, browser audio, system-audio spike) | you | above |
| 9 | Native work that needs the captures: offscreen snapshot mode and diff harness, XMB fidelity comparison, file playback, system-audio adapter, Gaia, Canyon, PSP scenes | Claude | backlog |

## Your hand-off checklist (after the emulator side is done)

- [ ] **Eyeball the captures.** Open `psvl-captures\contact-sheets\` next to your real PS3 and PSP. For each effect say: same or different? Look at colour and hue, wave speed and amplitude, ribbon count and softness, particle density, and anything missing. Short notes or photos of the real screen are enough. Emulator frames are an extra reference, not the truth: where they disagree with your console, your console wins.
- [ ] **Set up direct PS3 capture for me.** Recommended: plug the HD60 S+ into **this Windows PC** (USB 3.0), so one session can see the PS3, both emulators and the native app. PS3 to the HD60 S+ HDMI IN. Set the PS3 to 1080p output and note its HDMI "RGB Full Range" setting (it affects colour measurement). Check that `ffmpeg -f dshow -list_devices true -i dummy` lists the card (name *to verify*, probably "Game Capture HD60 S+"), then test with `ffmpeg -f dshow -video_size 1920x1080 -framerate 60 -i video="Game Capture HD60 S+" -frames:v 1 test.png` and tell the session "ready". If you keep it on the Mac instead, the Mac session does the same with `ffmpeg -f avfoundation` after you allow Camera access once.
- [ ] **Numbers I still need:** your consoles' exact PS3 and PSP firmware versions, and which PS3 you will capture first.
- [ ] **Match the colour.** Set your real PS3's XMB to a fixed colour matching what the session recorded for the emulator (or note "Original" plus the date and time).
- [ ] Mac items A to C, if not done yet.

## Decisions taken this session

- App starts in **Enhanced** (`--mode authentic` for the no-reaction reference profile): nothing is verified against firmware, so "Authentic" would claim more than we know, and Enhanced lets audio visibly drive the scene. `psvl-core` itself still defaults to Authentic.
- Surface format is **non-sRGB** so shader output is written as-is, like the browser canvas the studies were tuned in; colour management is revisited once captures exist.
- No `rust-toolchain.toml`: pinning `1.91.1` would make rustup download a second toolchain next to your `stable`. `Cargo.lock` plus the toolchain line above is the pin.
- Per-cell randomness in WGSL uses an integer PCG hash seeded from the clock, not `fract(sin())`, so the same seed gives the same sparkles on Metal, Vulkan and D3D12.
- Hand-written FFT and CLI parser instead of dependencies.
- Side effects outside the repo: `../psvl-audio/` (test stimuli) and `../.playwright-mcp/` (browser screenshots), plus the original zip left untouched.

## Provenance (no third-party code or assets were copied)

- `xmb_waves.wgsl` is a port of this project's own MIT-licensed GLSL study (`web/shaders.js`). No Sony, RPCS3, PPSSPP or xmb-web material was used.
- PCG integer hash: Jarzynski & Olano, "Hash Functions for GPU Rendering", JCGT 9(3), 2020 (algorithm constants only).
- Blackman window and dB mapping follow the W3C Web Audio `AnalyserNode` definition; band edges and smoothing come from this project's `web/audio.js`.
- The Core Audio tap spike was written against the macOS SDK headers (`AudioHardwareTapping.h`, `CATapDescription.h`) and Apple's public API documentation; Apple's sample project was not copied.
- Golden audio values come from this project's own `tools/generate_reference_audio.py`.

## Next-session backlog (ordered by what unblocks measurement)

1. Reference captures: emulators via `docs/EMULATOR_RUNBOOK.md`, then the real PS3 through the HD60 S+ (hand-off checklist). Nothing about fidelity can be measured without them.
2. Run checklist C; if the tap works, build `psvl-capture-macos` behind `AudioSource` with a lock-free ring buffer and a visible permission/disconnect/silence status.
3. Native file playback: decode (symphonia) and output (cpal) feeding the same PCM bus; analysis-only vs audible stays two separate paths.
4. Offscreen `--snapshot` mode (fixed-step frame N to PNG) on top of the headless render already tested, then the SSIM / CIELAB diff harness from `docs/REFERENCE_CAPTURE.md`.
5. Windows validation on Vulkan and DX12 is runbook section 7; still to do: GPU timestamp queries so headroom can be measured instead of vsync-bound FPS.
6. Compare the XMB study against captures; replace approximations with measured values.
7. `SpectrumFrame` onset/tempo, remaining `SceneSettings` fields, Gaia, Canyon, then PSP scenes after the Visual Player list is enumerated.
8. Fix KI-1 only if the browser harness will keep being used.
