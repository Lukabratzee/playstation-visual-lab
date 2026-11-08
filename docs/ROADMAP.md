# Delivery roadmap and acceptance criteria

**v0.3 hardware update (8 Nov 2026):** Apple Silicon Mac initial development; native Metal via wgpu; BOTH system sound and local audio are core requirements. Confirmed PS3 Fat/Slim and PSP-1000/3000, successful Elgato PS3 HDMI capture, and PSP-3000 cable. See `CONFIRMED_CAPTURE_HARDWARE.md`. New operating plan: `FIRST_WORK_SESSION.md`. The web code itself is still v0.1. No emulators or native builds were executed in this planning update.

## P0 — Research + portable web proof of concept (current)
- [x] Investigate RPCS3, PPSSPP XMB support, licences, wgpu backends.
- [x] Create fully original WebGL2 visual study prototype (3 PS3 + 4 PSP studies).
- [x] Create local music playback, FFT bands, microphone, optional browser tab audio, UI and basic tests.
- [x] Compile, render and capture screenshots of PS3/PSP scenes using Chromium + SwiftShader software WebGL2 (no JS/GLSL errors).
- [ ] Verify GPU output and audio playback on actual Mac / Windows hardware. (Mac GPU output verified: 60 FPS in Chromium over ANGLE/Metal on an M1. Audible playback and Windows are still open; see `STATUS.md`.)
- [ ] Get emulator reference captures.

## Session 1 — Apple Silicon technical baseline (current next milestone)
- [x] Inventory macOS/model/tooling using read-only preflight.
- [ ] Run all existing WebGL2 tests on the Mac; verify local sound output and analysis. (Tests 4/4 and all seven studies render; audible output and analysis response need you: `STATUS.md` checklist B.)
- [x] Scaffold Rust/wgpu Metal-native executable with reproducible time-driven wave. (35 tests; about 60 FPS vsync-bound on M1; byte-identical fixed-step frames.)
- [ ] Verify synthesised spectrum frame propagation; start permission-gated Core Audio process tap feasibility test (ScreenCaptureKit fallback). (Spectrum propagation verified. Tap spike compiled, not run: checklist C.)
- [x] Identify physical console models and available PS3 HDMI/PSP-3000 cable setup (user-reported; capture not yet performed in Work).
- [ ] Verify capture interface details and get at least one measured PS3/PSP observation or document blockers. (Blocked on you: `STATUS.md` checklist D.)
- [x] Record status honestly in `docs/STATUS.md` with test logs and builds.

## P1 — Ground-truth catalogues and baseline
- [ ] RPCS3 VSH launch and capture XMB, Waves, Canyon, Gaia, colour/day/night transitions. (Procedure: `EMULATOR_RUNBOOK.md` section 6. Boot path confirmed in RPCS3's source: File > Boot VSH/XMB. Colour and time of day are recorded, not changed: the system clock is off limits.)
- [ ] PPSSPP XMB launch and enumerate all firmware Visual Player modes (names, order and controls). (Procedure: `EMULATOR_RUNBOOK.md` section 8. Needs a `master` build and firmware 6.61 exactly.)
- [ ] Version-stamp every reference capture; record audio-to-visual behaviour per mode.
- [ ] Decide which independently researched assets/shader values can lawfully be used.

## P2 — Native engine + faithful first effect
- [x] Rust workspace, winit window, wgpu swapchain/surface, WGSL shader, egui overlay.
- [ ] Native file playback + PCM analyser + test-tone generator. (Analyser and test signals done; file playback not started.)
- [ ] Implement PS3 XMB surface and particles based on legal reference measurements.
- [ ] Fixed-time reference capture and screenshot diff harness.
- **Exit criterion:** 60fps at 1080p on target Apple Silicon and Windows GPU, controlled test images accepted after capture-based review.

## P3 — System sound and PS3 completeness
- [ ] Core Audio process taps on macOS 14.2+ (ScreenCaptureKit fallback), WASAPI loopback Windows; PipeWire Linux later.
- [ ] Add Gaia with accurate camera presets, licensed Earth imagery and atmosphere.
- [ ] Add Canyon with recovered movement/geometry relationships.
- [ ] Authentic vs enhanced switch, 3D renderer performance counters.
- **Exit criterion:** three official PS3 music visualisers + XMB idle background selectable with local file or system audio.

## P4 — PSP completeness and release packaging
- [ ] Implement **all enumerated**, validated PSP Visual Player variants (no speculative count).
- [ ] PSP XMB background as separate entry.
- [ ] Build macOS arm64/x86_64, Windows x64 and Linux builds; further ARM64 as tested.
- [ ] Profile battery/GPU use; multi-monitor, wallpaper mode, presets.
- **Exit criterion:** documented capture-based validation per official effect and native installation experience.

## Risks
1. Accuracy: exact shaders are complex and require reliable reference capture, not memory or video-only guesses.
2. Legal: proprietary Sony content and unlicensed reverse engineering artefacts cannot be assumed redistributable.
3. Cross-platform audio: macOS permissions and browser/OS loopback vary; adapters must be isolated.
4. PSP coverage: incomplete catalogue until actual PPSSPP XMB and older firmware variants are recorded.
5. Performance: Gaia atmosphere and Canyon motion may need compute/multi-pass rendering; profile only after baseline.
