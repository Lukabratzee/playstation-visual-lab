# PlayStation Visual Lab — Confirmed decisions (ADR-002)

**Recorded:** 8 November 2026  
**Status:** Accepted for the next Work session; adjust if hardware inspection changes the constraints.

## User-confirmed inputs

| Dimension | Decision | Implication |
|---|---|---|
| Primary development | MacBook **or** Mac Mini with Apple Silicon | Native ARM64 macOS build is the first supported binary. Exact model, macOS version and RAM to be measured, not assumed. |
| Audio | **Both** local files and system sound are core requirements | Independent input adapters share one analysed PCM/spectrum data contract. Neither is an afterthought. |
| Reference consoles | **PS3 Fat, PS3 Slim, PSP-1000, PSP-3000** | Ground truth available across console variants; use PSP-3000 for digital video output and PSP-1000 as a filmed/observed secondary reference. |
| Capture chain | **Working PS3 HDMI recording with Elgato; PSP-3000 video-out cable owned** | Preserve existing PS3 setup. Verify PSP cable signal type and capture compatibility rather than assuming new equipment is needed. |
| Secondary host | Windows machine with powerful dedicated GPU (previous project context) | Validate Vulkan backend and profile after Metal baseline. |

## Architecture decisions

- **Native runtime:** Rust workspace; `winit` event loop, `wgpu` renderer/WGSL shaders, `egui` for control surfaces. Use Metal on Apple Silicon. Windows uses Vulkan or DX12; Linux uses Vulkan where supported. No Electron/React runtime required for first release.
- **Browser prototype:** Retain dependency-free WebGL2 v0.1 as an inexpensive UI/shader experiment, not the canonical implementation or evidence of PlayStation accuracy.
- **Scene taxonomy:** PS3 XMB idle background distinct from PS3 music-player Waves, Canyon and Gaia. PSP idle XMB background distinct from firmware music Visual Player modes. Do not infer how many PSP variants exist until tested on specified firmware.
- **Two profiles:** `authentic` only reproduces verified console effects (no assumed Gaia beat reaction); `enhanced` may add optional per-scene audio responsiveness and modern enhancements.
- **Local playback:** Files decode to PCM; samples are time-aligned and split to audio output and non-blocking analysis. Avoid dual output/echo.
- **System audio:** On macOS **14.2+**, prefer **Core Audio process taps** (`AudioHardwareCreateProcessTap`) for audio-only analysis, with explicit **System Audio Recording** consent (`NSAudioCaptureUsageDescription`). Avoid muting source output: keep tap mute behaviour pass-through. Retain ScreenCaptureKit as a possible fallback with its own user consent, app/display filter and `excludesCurrentProcessAudio` where appropriate. Analyse only, never echo to output. Protected audio or apps that cannot be captured must fail visibly and gracefully; never bypass protection. Consider a user-approved virtual loopback driver only as a later optional fallback.
- **Reference capture:** Keep original-console video/screenshots/firmware out of redistributable build. Maintain separate, local-only captured data directory with model/firmware/source/controls/audio test identifiers and hashes.
- **Reuse/licensing:** Emulators emulate the machine; PlayStation firmware contains the original visualisation logic. RPCS3/PPSSPP source is not synonymous with a native standalone visualiser. Emulator source use must comply with each file's GPL terms. Treat xmb-web code and extracted assets as reference-only absent a clear compatible grant. Own all newly authored shaders unless provenance recorded.

## Reference platforms and practical limitations

**Original PS3:** User has successfully captured PS3 video via HDMI using Elgato. That working route takes precedence over generic capture-card HDCP advice. Record model, firmware, capture resolution, audio and complete chain without guessing why it works; no need to buy analogue gear unless an actual issue is found.

**Original PSP:** PSP-3000 has a user-owned video-out cable; identify its signal type (composite/component) and capture input compatibility during Work. PSP-1000 has no standard video-out and is a supplementary physical-observation/camera reference. See `CONFIRMED_CAPTURE_HARDWARE.md`.

**Emulators on macOS:** RPCS3 offers macOS builds, but VSH/visualisation fidelity is not guaranteed. PPSSPP official XMB documentation currently targets 1.21 or late development builds; its dev-build list does not consistently provide a macOS binary. Follow official macOS build instructions for a development revision if required. Neither emulator was executed as part of this ADR update.

## Deliberate deferrals

- No Electron shell, wallpaper integration or live streaming until native pipeline is stable.
- No bundling PS3/PSP firmware, proprietary shader binaries, ripped textures or original licensed music.
- No fixed claims of pixel-perfect fidelity or enumerated PSP visualisers until original captures and documented comparisons exist.
- No forced audio-reactivity in Authentic mode without observed evidence.

## References

- Apple Core Audio process taps: https://developer.apple.com/documentation/CoreAudio/capturing-system-audio-with-core-audio-taps
- Apple ScreenCaptureKit: https://developer.apple.com/documentation/screencapturekit/
- Apple capture audio: https://developer.apple.com/documentation/screencapturekit/scstreamconfiguration/capturesaudio
- RPCS3 source: https://github.com/RPCS3/rpcs3
- PPSSPP XMB: https://www.ppsspp.org/docs/getting-started/how-to-run-the-xmb/
- PPSSPP development builds: https://www.ppsspp.org/devbuilds/
- PPSSPP macOS build: https://github.com/hrydgard/ppsspp/wiki/build-instructions
- Elgato PS3 capture limitations: https://help.elgato.com/hc/en-us/articles/33789257509649-PlayStation-3-PS3-is-not-supported-by-modern-Elgato-Capture-Cards
