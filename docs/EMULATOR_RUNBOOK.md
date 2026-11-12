# Emulator-side runbook: RPCS3 (PS3 XMB) and PPSSPP (PSP XMB)

Written 8 Nov 2026 for a **Claude Desktop session with Computer use on the Windows PC** (`DESKTOP-VS1DELP`) that resumes from `docs/STATUS.md`, and for the person handing it over.

**Goal:** reference captures of the PS3 and PSP XMB backgrounds and music visualisers from the emulators, with metadata and honest blockers, plus Windows results for the native app. Then stop and hand over (section 10).
**Not the goal:** calling anything authentic. Emulator output is one more reference, never more authoritative than the real consoles (`docs/REFERENCE_CAPTURE.md`).

Marking: *(source)* = read on 8 Nov 2026 from the emulator's own source or UI strings. *verify* = not confirmed: look on screen before relying on it. Never assume a menu name or key.

## 1. Preconditions (the user does these; check before starting)

- Claude Desktop is installed and signed in on the PC with **Computer use on** (Settings > This computer > Computer use; off by default). It was **not found** in the standard install locations on 8 Nov 2026.
- `gh auth login -h github.com` has been run once on the PC (needed for the PPSSPP build download and for pushing).
- The PSP **6.61** update file is on the PC (outside the repo) and you have been told where. PPSSPP says "Only firmware 6.61 can boot the XMB so far" *(source: PPSSPP `en_US.ini`)*. PS3 firmware 4.90 is already in RPCS3's `dev_flash`.

## 2. How to use Computer use here

1. If the computer-use tools are deferred, load them all in one ToolSearch call (query `computer`, max_results 60). Call `request_access` for exactly the apps needed (RPCS3, PPSSPP, and File Explorer only if a dialog needs it). Wait for approval; ask again if another app turns up.
2. **Tiers.** Terminals and IDEs are click-only (no typing); browsers are read-only. Run every shell command (git, cargo, ffmpeg, hashing, copying files) with the session's own shell tool, and use Computer use only for the emulator GUIs. If the session has no shell tool, stop and tell the user; do not type into a terminal window.
3. **Looking is not measuring.** Computer-use screenshots are for navigating and checking state and may be scaled or compressed. Measurement-grade frames come only from the emulators' own screenshot and recording features (sections 5 and 6) or from lossless `ffmpeg` capture (section 9). Never record a Computer-use screenshot as capture data.
4. **Ground every claim in a screenshot.** Before saying a menu item, key or setting exists, look at it. Write what you saw in the run log.
5. **No links.** Never click a web link from any app (emulator Help menus, XMB, dialogs). Web steps go through browser tools or the user.
6. **Layout.** The PC has two monitors at 125% scaling. Put each emulator on the primary 1920x1080 monitor, windowed (not exclusive fullscreen), mouse parked outside the game window while capturing, and ask the user not to touch the PC during a capture run.
7. **Keys.** Read the pad mapping from the emulator's own settings before using it (RPCS3: Configure > Pads; PPSSPP: Settings > Controls > Control mapping) and write it in the run log.
8. Use background tools if the toolkit has them; take full-screen control only when a step needs it or the user asks.

## 3. Permissions

Treated as approved (the user asked for "everything you possibly can on the emulator side", 8 Nov 2026): updating RPCS3 with its own updater; downloading and running a PPSSPP `master` build from the official GitHub CI, or building it from source in a new folder; creating files under `psvl-captures\` and the emulators' own data folders; changing emulator settings (write the old value in the run log first); `cargo` builds and tests in the repo.

**Not approved (ask first, or leave to the user):** installing drivers or system software; signing in to any account (including PlayStation Network) or opening the PlayStation Store; any purchase; getting firmware from anywhere but Sony; deleting or overwriting user data (games, saves, `rpcs3_old\`, other repos); changing the system clock; committing firmware, captures or music to git.

## 4. Where things are

| What | Where |
|---|---|
| Project | `C:\Users\Luke\Documents\playstation-visual-lab` (branch `session-1-native`) |
| Test audio | `C:\Users\Luke\Documents\psvl-audio\` (3 WAV, 3 MP3, `SHA256SUMS`) |
| Captures, manifest, run log | `C:\Users\Luke\Documents\psvl-captures\` (outside git): `rpcs3\`, `ppsspp\`, `native\`, `contact-sheets\`, `manifest.csv`, `RUNLOG.md` |
| RPCS3 | `C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64\rpcs3.exe`: build 0.0.39-18847, portable (data beside the exe), firmware 4.90, previous build in `rpcs3_old\` |
| PPSSPP | not installed yet |
| Tools | git, gh, Rust 1.93 MSVC, Visual Studio 2022, cmake, node, ffmpeg 9.0.2 (`ddagrab`, `gdigrab`, `dshow`, FFV1, libx264, NVENC) |
| Machine | RTX PRO 4500 Blackwell, 2 monitors, primary 1920x1080 @ 60 Hz, 125% scaling |

## 5. Order of work

1. **Native app on Windows** (shell only, about 15 minutes): section 7.
2. **RPCS3**: section 6. Time-box 60 minutes per goal (boot, XMB idle, music visualisers).
3. **PPSSPP**: section 8. Same time-boxes (build, XMB boot, Visual Player).
4. **Wrap-up**: contact sheets, manifest, `RUNLOG.md`, `docs/STATUS.md`, hand-off (sections 9 to 11).

## 6. RPCS3 (PS3 XMB)

R1. **Record the starting state:** the build string (top of `RPCS3.log`), a screenshot of Configure > GPU, `dev_flash\vsh\etc\version.txt`. Copy `config\config.yml` and `config\recording.yml` to `psvl-captures\rpcs3\backup-<date>\`. *Read over SSH on 8 Nov 2026, before any change:* renderer Vulkan on the RTX PRO 4500, resolution 1280x720 at scale 100, VSync off, frame limit Auto, performance overlay off, windowed, audio Cubeb, trophy popups on; no `vfs.yml` (default paths); `dev_usb000` and `dev_hdd0\music` already exist; `screenshots\` and `recordings\` do not exist yet (created on first use).
R2. **Update** with the Help menu's update check (label *verify*), accept, wait for the restart, confirm the new build (current release on 8 Nov 2026: 0.0.43-20573). The old build moves to `rpcs3_old\`: leave it alone.
R3. **Capture settings** (log old values first). Configure > GPU: renderer **Vulkan**; resolution **1920x1080** (matches an HD60 S+ capture at 1080p; fall back to 1280x720 if too slow); resolution scale **100%**; frame limit Auto and VSync on; every performance or notification overlay **off** (they contaminate frames).
R4. **Boot the XMB:** **File > Boot VSH/XMB** *(source: RPCS3 `bootVSHAct`, enabled only when `dev_flash\vsh\module\vsh.self` exists)*. Expect the PS3 logo, then the XMB. If it stays black or crashes: read the tail of `RPCS3.log`, try each renderer once, then log a **blocker** (log excerpt plus screenshot) and move on.
R5. **Make it comparable.** In the XMB open Settings > Theme Settings > Color Settings (*verify*) and note the setting. On a real PS3 the "Original" wave colour follows month and time of day, so record the host date and time and the colour setting for every capture, and prefer one fixed colour on both emulator and console (the user sets the console later). Do not change the system clock.
R6. **XMB idle capture.** Wait 10 s, then:
- 10 screenshots with **F12**, 3 s apart (default "Screenshot" shortcut *(source)*). They save as `screenshot_<date>_<time>.png` in `screenshots\` beside `rpcs3.exe` *(source)* and come from the emulated output, not the window.
- One 30 s recording with **F11** (default "Start/Stop Recording" *(source)*). It saves as `recordings\recording_<date>.mp4` (confirmed 9 Nov 2026). The recorder defaults are poor for measurement: 30 fps, 1280x720, 4 Mbps MPEG-4 *(source: `recording_config.h`)*.
  - Close RPCS3 first: it reads `config\recording.yml` **only at start-up**.
  - On 0.0.43 the file **must be nested** (confirmed 9 Nov 2026). A flat file is silently ignored. Working settings:

    ```yaml
    Video:
      Framerate: 60
      Width: 1920
      Height: 1080
      AVPixelFormat: 0
      Video Codec: mpeg4
      AVCodecID: 12
      Video Bitrate: 60000000
      Max B-Frames: 2
      Group of Pictures Size: 12
    Audio:
      Audio Codec: "aac"
      AVCodecID: 86018
      Audio Bitrate: 192000
    ```

  - The bundled encoders are only ffv1, h263, mjpeg and mpeg4; the FFV1 combinations failed (see `docs/STATUS.md`).
  - Expect some dropped frames. Take F12 stills and F11 recordings in **separate** passes.
- If the recorder fails: lossless `ffmpeg` capture (section 9).

R7. **Music visualisers.**
- **Result on 9 Nov 2026 (RPCS3 0.0.43-20574): use the HDD route.**
  1. With RPCS3 closed, copy the audio into `dev_hdd0\music\`. MP3 and AAC m4a both work.
  2. Move `dev_hdd0\mms\` aside: back it up, don't just delete it.
  3. Boot the XMB and accept "The database on the system storage will be rebuilt" (PS button, then OK).
  4. XMB > Music shows albums by tag. Play a track. Triangle opens the panel; "Visual Player" has the shortcut Square, which cycles **Canyon -> Gaia -> Waves**.
  - Use looped stimuli (`ffmpeg -stream_loop 23 -i x.mp3 -c copy x_x24.mp3`, 193 s) so one play covers all three modes. Hold keys for at least 150 ms.
  - The USB route (``dev_usb000`` is never listed) and DLNA ("An Ethernet cable is not connected", no VSH NIC) do **not** work.
- Original plan, kept for re-testing: first try an emulated USB drive (Manage > Virtual File System > `/dev_usb000`, MP3s in a `MUSIC` folder), else the internal HDD music folder (`dev_hdd0\music`). Copy the three MP3s from `Documents\psvl-audio\`. On a **real PS3**, `node tools/dlna_test_server.mjs` serves the same MP3s over the LAN (XMB > Music > Search for Media Servers > "psvl test tones").
- XMB > Music > play a stimulus > find the visualiser control (*verify*). Enumerate every visualiser reachable: name, order, the button that cycles. The docs expect Waves, Canyon and Gaia; record what is actually there.
- For each visualiser and each stimulus (`silence`, `75bpm_pulse`, `frequency_sweep`): wait 5 s, 5 screenshots (F12), one 30 s recording (F11).
- If the XMB cannot play music in RPCS3 (an experimental area), log it as a blocker with evidence and capture what is reachable.

R8. Save the last 200 lines of `RPCS3.log` and the final settings into `psvl-captures\rpcs3\`, then verify every file (section 9).


## 6a. What Session 2 learned (read before capturing again)

Details and source references: [`EMULATOR_ACCURACY.md`](EMULATOR_ACCURACY.md).

- **Keep emulator windows off the 30 Hz main screen.** It halves PPSSPP's speed (vsync) and worsens RPCS3's recorder. Put RPCS3 off-screen (it is driven with F12 look-frames) and PPSSPP on the 60 Hz side monitor. The captured picture is the emulated image whatever the window does.
- **RPCS3 settings:** use the `acc1` profile (`psvl-captures\rpcs3\backup-20261112\config_acc1.yml`). Check the log's "Used configuration" (`log\RPCS3.log`): this build silently ignores old-format keys in `config.yml`.
- **RPCS3 recordings must be checked.** The F11 recorder can silently keep only every other frame. Check each take's frame timestamps and retake (the session's `r3cap.ps1` did up to five and kept the best).
- **PS3 player facts:** the last visualiser is remembered across restarts (confirm the first look-frame is Waves); Square cycles Waves, Canyon, Gaia; L1 restarts the track; SELECT shows elapsed time; the "database will be rebuilt" prompt at every boot is normal and picks up new files in `dev_hdd0\music`; the emulated PS3 switches itself off after about 78 idle minutes.
- **Colours without touching the PC clock:** XMB Settings > Theme Settings > Colour for the 12 fixed colours; RPCS3 `System > Console time offset (s)` for other months and times of day. On the PSP the colour is a stored setting (Settings > Theme Settings).
- **PPSSPP settings:** `acc1` = software renderer, interpreter, function replacements off, anisotropy off (`psvl-captures\ppsspp\backup-20261112\ppsspp_acc1.ini`).

## 7. Native app on Windows (shell only)

1. `cd native`, `cargo test --workspace`: expect **35 pass**, with the 6 GPU tests running on the RTX (they fail loudly if no adapter is found).
2. `$env:WGPU_BACKEND="vulkan"; cargo run --release -p psvl-app -- --frames 600 --source pulse`, then again with `"dx12"`. A window opens on the desktop. Add the `psvl: ... summary ...` lines to a new table in `docs/STATUS.md` and to `RUNLOG.md`. FPS will be vsync-bound; say so rather than quoting it as headroom.

## 8. PPSSPP (PSP XMB)

P1. **Get a build.** `gh run list -R hrydgard/ppsspp -w Build -b master -s success -L 1`, then `gh run download <run-id> -R hrydgard/ppsspp -n "Windows x64 build" -D <new empty folder>`. From the Mac this Azure host crawled at about 32 KB/s; if the PC is also below about 200 KB/s, build from source instead (Visual Studio 2022 and CMake are installed; follow the PPSSPP wiki build instructions in a new folder `Documents\psvl-emulators\ppsspp-src`). Put the build in `Documents\psvl-emulators\ppsspp-<commit>\` and record the commit.
P2. **Model and firmware.** Settings > System: set the PSP model to **PSP-2000/3000** (matches the user's PSP-3000; the installed firmware is tied to the model *(source: "Firmware %1 was installed for a different PSP model...")*; *verify* the setting's name). Install firmware: Settings > Tools > PSP Firmware > "Install PSP firmware update", pointing at the 6.61 file the user placed *(source: PPSSPP docs)*. No other version: only 6.61 boots the XMB *(source)*.
P3. **Capture settings** (log old values): Settings > Graphics: rendering resolution **1x** (native 480x272), no post-processing shader, default display layout, frame rate 60. Fixed window size.
P4. **Launch the XMB:** **File > Load XMB (VSH)**, or Settings > Tools > PSP Firmware > Launch XMB *(source)*. Confirm 6.61 in the XMB's own System Information (*verify*).
P5. **XMB idle capture.** 10 screenshots with the Windows menu item **Take Screenshot** (under Debug, *verify*; there is also a mappable "Screenshot" control *(source)*), and one 30 s recording with **File > Record > Record Display** (toggle again to stop); optionally Record Audio *(source: menu names)*. "Use output buffer for video" chooses between the PSP's own framebuffer and the final output: record one clip each way and name them accordingly. Find the files by listing the memory-stick folder newest-first (screenshots probably under `PSP\SCREENSHOT`, *verify*).
P6. **Visual Player.** Copy the three MP3s into the memory stick's `MUSIC` or `PSP\MUSIC` *(source: PPSSPP docs)*. XMB > Music > a track > the Visual Player. Enumerate every mode (on-screen label, cycle order, the button that cycles); assume no count. For each mode and each stimulus: 5 screenshots and a 30 s recording.
P7. Save states do not work inside the XMB *(source)*. Save the logs and the config used.

## 9. Capture standards, naming, verification

- Everything lives under `C:\Users\Luke\Documents\psvl-captures\`, outside every git repo.
- Names: `yyyyMMdd_<source>-<build>_<effect>_<audio>_<kind><nn>.<ext>`, e.g. `20261109_rpcs3-0.0.43-20573_ps3-xmb-idle_silence_still03.png`. `audio` is one of `silence`, `75bpm_pulse`, `frequency_sweep` (the ids in `references/manifest-template.csv`).
- Every file gets a SHA-256 (`Get-FileHash`) and one row in `manifest.csv` using the columns of `references/manifest-template.csv`: `source_type` = `emulator`, `confidence` = `unverified-vs-hardware`, and `settings_notes` listing renderer, resolution, scale, XMB colour setting, host date and time, shortcuts used and the recorder config.
- After each batch, open two frames from it and check they show the intended scene before moving on.
- Contact sheets for the user: per effect, `ffmpeg -framerate 1 -i <name>_still%02d.png -vf "scale=480:-1,tile=4x3" -frames:v 1 contact-sheets\<effect>.png` (adapt to the real file names).
- **Fallback lossless capture** (only if an emulator's own capture fails; say so in `capture_method`): `ffmpeg -f lavfi -i "ddagrab=0:framerate=60:draw_mouse=0,hwdownload,format=bgra" -t 30 -c:v ffv1 out.mkv`. `ddagrab` works in physical pixels; at 125% scaling multiply window coordinates by 1.25 and crop with `offset_x`, `offset_y`, `video_size`. Output index 0 may not be the primary monitor (*verify*).

## 10. Stop conditions, logging, hand-off

- Time-box each goal as in section 5. On timeout: log the blocker (what was tried, evidence), move on.
- `RUNLOG.md`: timestamped entries (action, what you saw, result, file names).
- Update `docs/STATUS.md` with real results and blockers (replace "No emulator was run"); no fidelity percentages. Commit on a new branch `session-2-emulators`; push only if `gh auth` works. Never commit anything from `psvl-captures\`, any firmware or any music.
- Leave the emulators configured as used for capture; the backups in `psvl-captures\rpcs3\backup-<date>\` and the logged old values let the user revert.
- **Finish by posting the "Your hand-off checklist" from `docs/STATUS.md`**, filled in with what you produced and where it is.

## Appendix: if Computer use is not available on this Windows build

Not verified for Windows. Fallback: from an interactive PowerShell on the desktop, `(New-Object -ComObject WScript.Shell).AppActivate("RPCS3")` then `[System.Windows.Forms.SendKeys]::SendWait("{F12}")` to press the screenshot key, plus the emulators' own capture features. RPCS3 can also boot without its GUI: `rpcs3.exe --no-gui "<dev_flash>\vsh\module\vsh.self"` (the `--no-gui` flag is in RPCS3's option list *(source)*; booting `vsh.self` by path is *verify*). Menu navigation inside the XMB still needs key presses, so this route is slower and less reliable.
