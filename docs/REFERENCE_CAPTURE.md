# Original-console reference capture protocol

This is a procedure for the **next Work session on the user's local computer**, not a claim that the emulators have been run here.

## 0. Physical hardware first

The user owns **PS3 Fat, PS3 Slim, PSP-1000 and PSP-3000**. The user reports **successful direct PS3 HDMI capture using an Elgato**, and owns a **PSP-3000 video-out cable**. See `docs/CONFIRMED_CAPTURE_HARDWARE.md`; do not ask these already answered questions.

- **PS3:** Use the *working* Elgato HDMI setup first. General PS3 HDCP guidance does not establish that this user's capture chain fails. Record the actual chain, resolution, frame rate, firmware and any intermediate equipment without assuming how the signal is handled or recommending a new purchase.
- **PSP-3000:** Test the owned video-out cable. Check whether it is composite or component and whether the Elgato/adapter supports that input. Capture XMB and each available music Visual Player mode.
- **PSP-1000:** No standard direct video-out; use physical observation/filming as supplementary evidence, and get digital captures from PSP-3000 or PPSSPP when applicable.
- Aim for one physical-console XMB observation per system initially, not an exhaustive archive before the first renderer compiles.
- Use `references/manifest-template.csv` for metadata, storing proprietary footage outside the source tree.

## A. Establish reference environments

### PS3: RPCS3

1. Install a current **official** RPCS3 build from https://rpcs3.net/ and set up PS3 system software using RPCS3's official quickstart guide. Acquire console firmware from a lawful source; do not commit it to this repository.
2. Enable the emulator's VSH/XMB support using the **current** version-specific instructions; XMB compatibility may vary by build. Prefer Vulkan on suitable Windows hardware; record exact graphics driver, renderer, emulator commit/build and firmware revision.
3. Copy one or more **user-owned** test music tracks to a location accessible to the PS3 music player (verify current import workflow). Use a short royalty-free audio clip and a silent clip.
4. Record independent baseline captures of the XMB idle wave, the native music-player Waves, Canyon, and Gaia/Earth for **at least 30 seconds each** at fixed 1920x1080 if practical. Include 10 seconds of silence vs music, and record settings.
5. If available, instrument RPCS3's RSX/Vulkan render path to capture draw calls, shader IDs, render target dimensions, vertex/index formats and uniform changes. Exclude proprietary shader binaries from shared files. Cross-validate against publicly documented analyses.

### PSP: PPSSPP

1. Choose a **development build supporting XMB** as directed by https://www.ppsspp.org/docs/getting-started/how-to-run-the-xmb/ . The documentation checked on 8 Nov 2026 says version 1.21 is not yet released. Current dev-build listing shows no macOS download for some revisions; follow https://github.com/hrydgard/ppsspp/wiki/build-instructions to build a documented Git revision when necessary. **Update (8 Nov 2026, checked via the GitHub API):** the `Build` workflow on `master` publishes downloadable artifacts (`Windows x64 build`, `Windows ARM64 build`, `macos-latest build`, Linux, iOS), so a source build is usually unnecessary; see `STATUS.md` checklist E for the download command.
2. Install official PSP firmware 6.61 through PPSSPP's firmware UI. Official docs say to use `Settings > Tools > PSP Firmware > Launch XMB` or `File > Load XMB (VSH)` on desktop.
3. Put an MP3 in the memory stick `/MUSIC` or `/PSP/MUSIC` folder. Enter Music -> Visual Player.
4. Enumerate **every available Visual Player mode**, recording on-screen label (if any), cycle order, screenshots, 30-second video, firmware and exact control sequence. Record the ordinary PSP XMB background separately because it isn't the same as the Visual Player.
5. Repeat after switching to a reference older firmware version **only if feasible and lawfully available**. Avoid inventing a number of visualiser variants before enumeration.

## B. Controlled test matrix

For each mode, capture:

| Run | Audio | Capture | Purpose |
| --- | --- | --- | --- |
| A | Silence | 30s at fixed FPS | Determine whether there is autonomous animation |
| B | 60–80 BPM percussive test (original/licensed) | 30s | Detect beat response |
| C | Frequency sweep / isolated tones | 30s | Find frequency-dependent responses |
| D | Normal music at fixed volume | 30s | Subjective reference |
| E | Same audio 6 dB quieter | 30s | Compare gain sensitivity |

Record frame timestamps, run parameters and exported screenshot SHA-256. Do not share copyright-restricted music, game assets, or firmware files in the repository.

## C. Quantitative fidelity validation

1. Generate matching 16:9/480×272 outputs as appropriate from our native app, with crop rather than geometric stretch where necessary.
2. Freeze/align time, console firmware settings, hue cycle, camera and animation seed. A raw mean-square pixel comparison **alone** is misleading for dynamic art.
3. Use SSIM on stationary reference frames, colour histogram differences in CIELAB, luminance and per-region alpha/edge overlays; for motion, compare optical flow and frame-to-frame timing.
4. Create a per-effect `fidelity.md` documenting discrepancies, confidence, source evidence, captures and remediation commits.
5. Keep reproducible, non-copyrighted reference exports. Use personal copies of lawfully obtained original captures locally.

## D. Attribution and licence check

- RPCS3: https://github.com/RPCS3/rpcs3 — largely GPL-2.0-only.
- PPSSPP: https://github.com/hrydgard/ppsspp — GPL-2.0-or-later.
- xmb-web: https://github.com/TheGammaSqueeze/xmb-web — reference notes on measured shader geometry, but no broad licence for copying was identified; note its own warnings about extracted asset ownership.
- Publicly documented shader mathematics and independent observations may guide a fresh implementation. Any copying of concrete expression, compiled shaders, textures or code requires a copyright/licence assessment.
