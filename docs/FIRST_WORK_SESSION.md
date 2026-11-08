# First ChatGPT Work session — Apple Silicon execution plan

**Goal:** Replace speculation with a verified Apple Silicon development baseline, retain functioning v0.1 browser prototype, and make the smallest native Metal-rendered scene capable of receiving analysis data from a local audio source. Create an executable plan for original hardware reference captures. Do not pretend an emulator has been run until it has actually been launched, logged and captured.

## Preflight — inventory first (no automatic installations)

1. Extract the supplied ZIP into a user-selected workspace and inspect `README.md`, `docs/DECISIONS_V0.2.md`, `docs/ARCHITECTURE.md`, `docs/REFERENCE_CAPTURE.md` and this file.
2. Run `bash tools/macos-preflight.sh`; record macOS version, architecture, graphics tooling and installed Rust/Node versions. The script makes no changes. Confirm Mac model and OS compatibility before installing tools.
3. Confirm the user's preferred folder and whether the Mac has Xcode Command Line Tools, `rustup`, `cargo`, Homebrew, Node 20+, optional `ffmpeg` and `git`. Ask approval before installs, permissions or edits outside the project.
4. Create a git repository (if not already under source control) and make an initial snapshot of the v0.3 archive. Do not commit local captures, firmware, device identifiers, permissions dumps or music files.

**Gate:** A documented machine inventory and an untouched copy of v0.3 exist.

## Baseline — verify what already exists

1. Run `npm test`, `npm run check`, then `npm start`; open `http://127.0.0.1:4173`.
2. Check PS3: XMB waves, Gaia study, Canyon study. Check PSP: four existing illustrative studies. Note that these are NOT authenticated copies of console effects.
3. Select a local user-owned music file; verify playback goes to the current output device exactly once, then inspect spectrum response, pause/stop and application fullscreen.
4. Save a short test report with reproducible failures. If issues are present, fix with full commented code and regression tests before new native functionality.

**Gate:** Browser baseline passes (or failures are recorded with reproducible cases).

## Native engine — the first real vertical slice

1. Add `native/` as a Rust workspace. Separate `core` (clock/settings), `audio-core` (PCM and test FFT analyser), `scenes` (scene selection) and `app` (winit/wgpu/egui host). Start with one runnable binary, do not overarchitect crates before there is a working render loop.
2. Explicitly choose the `wgpu` Metal backend on macOS; show adapter/backend information in the diagnostics UI and test log. Make resize, high-DPI Retina scaling, fullscreen and device-loss handling explicit.
3. Display one **independently authored** XMB-wave approximation in WGSL (not ported Sony shaders), driven by deterministic `AnimationClock`. Label scene `experimental` until matched against captured firmware output.
4. Add an injectable `AudioFrame`/`SpectrumFrame` data type with timestamp, PCM-derived RMS and bass/mid/high. Generate deterministic synthetic audio with `python3 tools/generate_reference_audio.py --output <local-outside-repo>`; optionally decode a user-owned music file.
5. Verify the render loop remains stable with audio disabled, silent audio and a deterministic tone. The `authentic`/`enhanced` toggle must exist architecturally even if authentic fidelity is not yet achieved.

**Gate:** A macOS ARM64 binary presents animated waves through **Metal**, can read an audio analysis frame, can be closed safely, and has automated core tests. Report observed FPS instead of asserting a performance number prematurely.

## System audio spike — permission-gated

1. Prefer **Core Audio process taps** on macOS 14.2+ for audio-only capture, through a Swift/Objective-C bridge or tested native Rust integration. Apple provides a sample project at https://developer.apple.com/documentation/CoreAudio/capturing-system-audio-with-core-audio-taps. The renderer depends only on a PCM input interface, never Apple API types.
2. Include `NSAudioCaptureUsageDescription` in a properly packaged macOS app; request system-audio permission only after explicit user action. Use pass-through/nonmuting tap behaviour so the source keeps playing normally. Check actual sample timestamps, sample formats and aggregate-device cleanup.
3. If process taps are unsupported or impractical, investigate **ScreenCaptureKit** with `capturesAudio = true`, user-selected filter and correct permissions. Exclude own-process playback where appropriate. Do not require screen capture for audio-only usage unless the chosen fallback requires it.
4. Analyse samples; **do not play captured sound again**. Show source, signal level and capture status; include disconnect, silence, permission-denied and app-close behaviours.
5. Test with non-DRM content the user is authorised to play and an obvious test tone; document platform/app limitations. Do not infer protected apps work without actually testing them.

**Gate:** A transparent feasibility result with real test evidence. This spike may be unfinished after the first Work session; the separate adapter/interface and a reproducible test are sufficient for first integration.

## Physical consoles + emulators — reference branch

1. **Do not ask which console models the user owns again.** They have PS3 Fat, PS3 Slim, PSP-1000 and PSP-3000. Ask only for not-yet-known firmware versions, which PS3 was successfully captured, the exact Elgato model, and whether the PSP-3000 cable is composite/component; see `CONFIRMED_CAPTURE_HARDWARE.md`.
2. **Use the user's already-working PS3-to-Elgato HDMI capture setup first** to obtain XMB wave and one built-in music effect. Do not imply HDMI capture is impossible in this user's case. For PSP-3000 use the available output cable after confirming capture input compatibility. Record audio test identification, settings and local manifest.
3. If capture hardware is not ready, record firmware/model/settings and obtain non-authoritative observation footage clearly flagged as such; don't block the native engine on a cable purchase.
4. Install RPCS3 from an official source only with approval. Attempt VSH/XMB on macOS if supported; explicitly log render/backend/emulator build and any failures.
5. For PSP XMB, use PPSSPP XMB-capable development builds. If a Mac binary is not offered, follow the project's source-build instructions; log commit and build prerequisites. Do **not** assume stable PPSSPP already supports XMB.
6. Capture every reachable effect and count the firmware Visual Player variants **after** running the original menu. Record XMB idle animation separately. Do not upload firmware or private captures to public repositories.

**Gate:** At least one source-backed PS3 reference entry and one PSP reference entry, or documented equipment/build blockers with a concrete next action. The capture matrix must mark physical/emulated and observed/not observed.

## Session finish — expected deliverables

- Updated README and `docs/STATUS.md` with actual completed, attempted and blocked items.
- Version-pinned Rust workspace and lockfile only if a native executable was successfully scaffolded.
- Reproducible `cargo test`, `cargo run` and existing `npm` commands where applicable; full commented code.
- A capture manifest and side-by-side screenshot comparison if real references have been obtained; no fake fidelity percentages.
- A source-provenance log for any third-party snippets or assets; never silently copy proprietary expressions/textures.
- Next-session backlog ordered by measured fidelity issues, not guessed features.

## Work execution boundaries

The Work session may be run from the ChatGPT desktop app on the Mac. Actual local control depends on the supported Work/desktop permissions and handoff capabilities. Ask the user to approve installations, OS recording prompts and use of protected/licensed assets. If local device access is unavailable, provide commands and complete portable code for the user to run. Do not claim a test passed without tool output.
