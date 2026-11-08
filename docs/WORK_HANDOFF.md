# ChatGPT Work handoff — PlayStation Visual Lab, v0.3 (8 Nov 2026)

Continue this PlayStation Visual Lab project from the attached **`playstation-visual-lab-v0.3.zip`** on my **Apple Silicon MacBook or Mac Mini**. My confirmed priorities are **both native local music playback and macOS system-audio capture**, and I own **PS3 Fat, PS3 Slim, PSP-1000 and PSP-3000** for fidelity reference. I already **capture PS3 HDMI using Elgato successfully** and have a **PSP-3000 video-out cable**. I also have a Windows machine with a powerful GPU for later Vulkan testing. Do not ask me again to choose the initial architecture, platform or audio priority; these decisions are in `docs/DECISIONS_V0.2.md`.

First read `README.md`, `docs/DECISIONS_V0.2.md`, `docs/CONFIRMED_CAPTURE_HARDWARE.md`, `docs/ARCHITECTURE.md`, `docs/FIRST_WORK_SESSION.md`, `docs/REFERENCE_CAPTURE.md`, and `docs/ROADMAP.md`. The existing v0.1 WebGL2 effects are **illustrative**, not faithful console shaders. The v0.3 update confirms the exact physical hardware and working capture setup; it is a planning/capture update; it does not pretend to contain an already-built native Rust application.

Follow `docs/FIRST_WORK_SESSION.md` in order. Inventory the Mac first (`bash tools/macos-preflight.sh`), check `npm test`, `npm run check`, `npm start`, and validate the original seven browser visual studies. Scaffold a small but real Rust `winit` + `wgpu` (Metal on macOS) + `egui` application showing an independent WGSL wave, with testable `AnimationClock`, `SpectrumFrame` and audio-source interface. Create commented production-quality source and unit tests; record exact version pins, errors, GPU backend and actual run results. File playback and system capture are separate inputs. Treat system capture as analysis-only, require permission, and do not play captured system sound twice. Prefer Apple Core Audio process taps (macOS 14.2+, audio-only permission with NSAudioCaptureUsageDescription); use ScreenCaptureKit only as a fallback where needed.

Build the physical-hardware and emulator capture catalogue using original PS3/PSP as ground truth. The exact console models and working PS3 capture route are recorded in `docs/CONFIRMED_CAPTURE_HARDWARE.md`; **do not ask me to reidentify the hardware or imply PS3 HDMI capture is impossible**. Use my existing Elgato HDMI setup. Clarify only the unknown Elgato model/PSP-3000 cable connector type and signal compatibility at setup time. Don't infer a particular HDCP arrangement from the fact the capture works. RPCS3 may be evaluated on the Mac; PPSSPP XMB requires 1.21 or a late development build, and official macOS builds may need to be compiled from source. Record firmware, exact effect, audio stimulus and capture method in `references/manifest-template.csv`. Never package Sony firmware, copyrighted extracted assets, private captures or third-party code without permissions. Do not report a scene as authentic until compared against originals.

**Completion report:** Provide actual build/test output, implemented changes with file paths, what was run versus merely planned, one or more labelled source references or clearly identified blockers, and a prioritised next-session backlog. Preserve the repo's separation between original source and proprietary research artefacts. Do not promise asynchronous work.

Sources for checking instructions:
- https://github.com/RPCS3/rpcs3
- https://www.ppsspp.org/docs/getting-started/how-to-run-the-xmb/
- https://www.ppsspp.org/devbuilds/
- https://github.com/hrydgard/ppsspp/wiki/build-instructions
- https://developer.apple.com/documentation/CoreAudio/capturing-system-audio-with-core-audio-taps
- https://developer.apple.com/documentation/screencapturekit/
- https://help.elgato.com/hc/en-us/articles/33789257509649-PlayStation-3-PS3-is-not-supported-by-modern-Elgato-Capture-Cards
