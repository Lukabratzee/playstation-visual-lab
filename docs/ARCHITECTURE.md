# Technical architecture — native application target

## Decision record ADR-001 (8 November 2026)

**Choose Rust + wgpu + WGSL + egui for the eventual native application.**

Rationale: one rendering API can target Vulkan (Windows/Linux), Metal (macOS) and Direct3D 12 (Windows); produces small, fast binaries on Apple Silicon, Intel Mac, Windows and Linux. Direct Vulkan plus MoltenVK is possible on macOS but is not our first choice. Avoid Electron memory/runtime overhead and dependence on browser permissions for audio loopback. Browser/WebGL2 remains a deliberately temporary iteration harness, not the chosen production engine.

Alternative: React/Three.js is fastest for demos but ties a native app to a browser rendering environment. Electron is viable as an optional shell but should not own shader/audio core. Unity/Godot would add unnecessary engine dependencies and different shader semantics.

## Decision record ADR-002 (8 November 2026) — confirmed hardware and audio

Primary target is an **Apple Silicon MacBook/Mac Mini**. **Both** local-file playback and capture/analysis of macOS system audio are core requirements; original **physical PS3/PSP hardware is available** for reference. The Windows GPU computer is a second-stage Vulkan/performance target. See `DECISIONS_V0.2.md` for model-dependent capture caveats and provenance rules.

For the next Work session, keep the renderer backend testable on **Metal**, obtain macOS version/model inventory, and verify audio permissions via an explicit user-driven action; prefer audio-only Core Audio taps where supported. Cross-platform interfaces must not contain Apple-specific types. Do not delay the first WGSL renderer on emulator capture hardware being ready.

## Boundaries

```
playstation-visual-lab/
  web/                      v0.1 experiment: WebGL2 + Web Audio
  docs/                     architecture, capture plan and handoff
  native/                   Rust workspace. Session 1 built core, audio-core, scenes and app
                            (render lives inside scenes, ui inside app, until a second scene or
                            host justifies splitting them). Everything else below is still planned.
    crates/
      core/                 settings, clocks, scene scheduling, original/enhanced mode
      render/               wgpu device, uniform buffers, render graphs, WGSL
      scenes/               ps3/xmb, ps3/gaia, ps3/canyon, psp/*
      audio/                source manager, PCM bus, FFT, beat tracking
      capture-macos/        Core Audio process tap + ScreenCaptureKit fallback (permission gated)
      capture-windows/      WASAPI loopback adapter
      capture-linux/        PipeWire capture adapter
      ui/                   egui scene picker and display controls
      fidelity/             capture metadata and image comparisons
    assets/                 only licensed / original textures and LUTs
```

Modules communicate through versioned data interfaces, not references to emulator internals.

## Rendering pipeline

- A scene implements `prepare`, `update(AnimationClock, SpectrumFrame, SceneSettings)`, `render(wgpu::RenderPass)` and `reset`.
- `AnimationClock` supports real time, fixed-step playback (e.g. 1/60s), pausing and seeded deterministic animation for reproducible comparisons.
- `SpectrumFrame` carries timestamp, raw FFT bins, perceptually grouped bass/mid/high bands, RMS, onset confidence, tempo/phase estimate and silence flag.
- `SceneSettings` includes `fidelity_mode` (`authentic`, `enhanced`), fidelity preset, visual parameter overrides, aspect ratio, internal resolution and optional colour transform.
- Render graph supports one-pass fullscreen shaders and multi-pass scenes (XMB ribbon mesh + particles + bloom; Gaia globe + atmosphere + stars + glare; Canyon geometry + post processing).
- Default output: display-refresh presentation (60/120 Hz possible); fixed-reference capture mode: 60 Hz target and locked time. Visual precision, colour spaces, gamma and frame pacing are tested against emulator captures.

## Audio pipeline: analyse without breaking the source

```
local file -> decoder -> PCM bus -----> optional native playback output
                            |
                            +-------> ring buffer -> FFT -> smoothing -> scene

external app -> OS loopback capture (analysis only) -> FFT -> scene
               (external app still plays through OS by itself)
```

- **macOS:** On 14.2+, prefer Core Audio process taps for audio-only system capture (with `NSAudioCaptureUsageDescription`, explicit user consent, nonmuting pass-through, careful aggregate device teardown). ScreenCaptureKit can serve as a permission-gated fallback. Older or constrained environments may need a user-approved virtual loopback driver; never assume universal capture.
- **Windows:** WASAPI loopback on the selected output endpoint. Audio should not be played a second time or echo.
- **Linux:** PipeWire monitor/loopback source when available.
- **File playback:** Native decoder and audio output library, with time-aligned PCM fed into the same analyser.
- **Microphone:** Optional diagnostic fallback.
- Distinguish internal native file playback, capture of Spotify/Apple Music/browser sound and audio from an external receiver/turntable. These are different adapters and permissions.
- Respect DRM/OS restrictions. No protected-audio bypass.

## Emulators: reference only

1. Run RPCS3 with PS3 VSH and legally obtained firmware. Inspect the XMB background and the three native music visualisers; collect captures and frame timing.
2. Run PPSSPP development build that supports XMB (official docs currently say upcoming 1.21) with Sony PSP 6.61 update. Capture its real music Visual Player variants and the standalone XMB background.
3. Compare captures with our engine. Port shader math or geometry only from material with clear rights to reuse, or implement afresh based on documented mathematics and measurements.
4. Do **not** embed or distribute Sony firmware, emulator-extracted textures, or console binaries in release packages. If we someday link GPL emulator code directly, review copyleft obligations for the entire distribution; avoid this for the core design.

## What fidelity means

- Complete catalogue first, validated effect-by-effect against a specified firmware version.
- Static appearance: colour gradients, hue/colour cycles, textures, gamma, dithering, post processing, geometry, stars/particles.
- Dynamics: movement frequencies and paths, camera trajectory, particle lifetimes, response to user interaction and audio.
- Determinism: named capture scenario, frame index, animation time, audio file/hash and settings must reproduce the same frame across runs.
- Timing: possible intentionally non-reactive scenes (Gaia in original mode) must stay non-reactive until enhanced mode is selected.
- Reference-frame comparisons: tracked structural similarity and colour-distance metrics under controlled capture conditions; tune scene-specific thresholds after obtaining legal reference screenshots.

## Packaging and future extensions

Targets: macOS universal binaries where practical (arm64 + x86_64), Windows x86_64 (ARM64 if hardware/tests permit), Linux x86_64 and arm64. Distribution as portable binaries/installer. Windowed, fullscreen, multi-display, wallpaper integration later. Expose a preset format (`.json`) containing scene ID/version, renderer, audio parameters and seed to permit reproducible reports.

## Security/privacy

No uploads, telemetry or accounts in the app. All audio analysis local. Explicit permissions for recording; no auto-capture of system audio. Screen/loopback capture must stop when requested and on exit. Do not save microphone data without explicit opt-in.
