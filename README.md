# PlayStation Visual Lab — v0.1 browser prototype + v0.3 hardware handoff

An independent, **asset-free** proof of concept for studying the visual effects associated with the PlayStation 3 and PlayStation Portable. It is **not** a Sony product, port of console firmware, or a pixel-accurate implementation.

## Quick start

Requirements: Node.js 20+ and a WebGL2-capable browser (Chrome, Safari, Firefox or Edge).

```sh
cd playstation-visual-lab
npm start
```

Visit **http://127.0.0.1:4173**.

No `npm install` needed: the browser prototype and development server have **zero external dependencies**.

Run JavaScript tests and syntax checks:

```sh
npm test
npm run check
```

## Native app (session 1, Apple Silicon)

A Rust + wgpu (Metal on macOS) + egui application in `native/`. It shows one independently authored XMB-wave **study** in WGSL (labelled experimental, not matched to firmware) and analyses built-in test signals. **Native file playback and system-audio capture are not implemented yet.** Needs Rust 1.91+ (`rustup`).

```sh
cd native
cargo test --workspace                      # 35 tests; GPU tests need a Metal/Vulkan/DX12 adapter (PSVL_SKIP_GPU_TESTS=1 skips them)
cargo run --release -p psvl-app -- --source pulse
cargo run --release -p psvl-app -- --help   # --mode, --fixed-step, --seed, --frames, ...
```

Keys: `F` fullscreen, `Space` pause, `R` restart, `H` hide panel. `WGPU_BACKEND=metal|vulkan|dx12` forces a graphics backend. Measured results, known issues and what is waiting on you: `docs/STATUS.md`. The permission-gated macOS system-audio spike is in `native/spikes/macos-audio-tap/` (compiled, not yet run).

## What changed in the v0.3 handoff (8 Nov 2026)

The v0.2 architecture remains in `docs/DECISIONS_V0.2.md`. Hardware confirmation is recorded in `docs/CONFIRMED_CAPTURE_HARDWARE.md`: PS3 Fat/Slim, PSP-1000/3000, **working Elgato HDMI capture from PS3** and a PSP-3000 video-out cable. Capture guidance and the Work prompt have been updated to use this equipment rather than assume that PS3 HDMI capture is unavailable. `docs/FIRST_WORK_SESSION.md` remains the ordered Work execution plan. **No new native binary, emulator run or original-console capture is included in v0.3**. The WebGL2 prototype is still v0.1.

## What actually works in v0.1

- Fullscreen WebGL2 rendering with **seven independently authored procedural studies**: three PS3 (XMB Waves, Gaia/Earth, Canyon) and four PSP (XMB background, radial spectrum, water ripple, particle field).
- PS3/PSP mode selection, reactivity/intensity/hue controls, demo pulse, fullscreen (`F`), arrow-key effect cycling.
- Local audio playback (browser-supported files) through default speakers while Web Audio analyses the *same* signal.
- Optional microphone analysis with explicit permission and **no audio echo**.
- Optional browser tab/display audio capture **only if the browser supplies an audio track**; screen capture support is browser- and OS-dependent.
- Lightweight FFT energy band processing (bass/mids/treble), plus basic unit tests.

## Honest accuracy assessment

These procedural effects are **illustrative scaffolding**. They do not yet match measured console shaders, animation paths, colour tables, camera presets, Earth textures, or true PSP visualiser enumeration. No originals or assets were copied from PS3 firmware, RPCS3, PPSSPP, or xmb-web. The PSP named studies are **not** presented as verified firmware effect titles. Gaia currently uses synthetic continents, which are noticeably different from the original NASA Blue Marble imagery.

The purpose is to validate the **audio -> shader parameters -> GPU output** pathway and design the UI and rendering contract before starting measured fidelity work.

**Reference-testing status:** No PS3 or PSP firmware was supplied. RPCS3/PPSSPP console sessions were **not executed** in this environment. The browser effects **were executed** under Chromium with an Xvfb display and SwiftShader software WebGL2; visual screenshots were captured with no browser runtime or shader compilation errors. Frame rates in that software-only environment (~7–10 FPS) are not a meaningful measure of native GPU performance. The app is not yet verified on your Mac/Windows hardware; audio capture/playback also needs user-device testing.

## Architecture documents

- `docs/ARCHITECTURE.md` — Native Rust / wgpu target architecture, backends, audio adapters and boundaries.
- `docs/REFERENCE_CAPTURE.md` — How to capture original effects through RPCS3 / PPSSPP and compare them objectively.
- `docs/ROADMAP.md` — Fidelity milestones and criteria.
- `docs/WORK_HANDOFF.md` — Ready-to-paste prompt for ChatGPT Work on the next device.
- `docs/DECISIONS_V0.2.md` — Confirmed platform and audio decisions.
- `docs/CONFIRMED_CAPTURE_HARDWARE.md` — Exact PS3/PSP models, working PS3 capture path and capture priorities.
- `docs/FIRST_WORK_SESSION.md` — Ordered Mac session tasks, gates and output contract.
- `docs/STATUS.md` — What was actually run and measured, what is not verified, and the checklist of what is waiting on you.
- `docs/EMULATOR_ACCURACY.md` — What RPCS3 and PPSSPP actually do (read from their source), the accuracy profiles used, why RPCS3 recordings lose frames, and what is still not understood about Canyon.
- `tools/macos-preflight.sh` — Read-only Mac environment inventory.
- `tools/generate_reference_audio.py` — Generate original deterministic WAV test stimuli.
- `tools/dlna_test_server.mjs` — Serve the test stimuli to a PS3 over the LAN (XMB > Music > Search for Media Servers). `node tools/dlna_test_server.mjs`.
- `tools/emulator-capture/` — The PowerShell scripts that drove RPCS3 and PPSSPP for the Session 2 captures (kept as a record of the method; paths are specific to that PC).
- `references/manifest-template.csv` — Blank console capture metadata schema.

## Licences and provenance

This newly written prototype's code is provided under the MIT terms in `LICENSE`. That does **not** confer rights to Sony firmware, third-party emulator assets, artwork, or another project's code.

Reference projects:

- PS3 visual fidelity research: https://github.com/TheGammaSqueeze/xmb-web (repository does not advertise a general reuse licence; assess before copying anything)
- PS3 emulator: https://github.com/RPCS3/rpcs3 (primarily GPL-2.0-only; inspect per-file licences)
- PSP emulator: https://github.com/hrydgard/ppsspp (GPL-2.0-or-later)
- PSP XMB emulator documentation: https://www.ppsspp.org/docs/getting-started/how-to-run-the-xmb/
- wgpu backends: https://docs.rs/wgpu/latest/wgpu/struct.Backends.html

Contributions should be newly authored or have fully documented licence and asset provenance.
