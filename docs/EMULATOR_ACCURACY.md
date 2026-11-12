# Emulator accuracy notes (from the emulators' source)

Session 2, 12 Nov 2026. What RPCS3 and PPSSPP actually do, read from their public source at the exact commits of the builds used, and the settings that follow from it. The source was read to configure and understand the emulators; none of it is copied into this project (both are GPL; see `DECISIONS_V0.2.md`).

Source checkouts (outside the repo): `Documents\psvl-emulators\src\rpcs3` at `8183f6e3` (build 0.0.43-20574) and `src\ppsspp` at `bf11170ed407`.

Emulator output is still a secondary reference: every capture stays `confidence=unverified-vs-hardware` until compared with the real consoles.

## RPCS3 (PS3)

### The settings file was half ignored

`config\config.yml` on this PC was written by a 2023 build. The current build silently ignores keys it no longer knows and uses its defaults instead. The log's "Used configuration" block is the only reliable record of what ran (`log\RPCS3.log`, not the stale `RPCS3.log` beside the exe).

| What I had set (old key) | What actually ran on 9-12 Nov |
|---|---|
| `VSync: true` | `VSync Mode: Disabled` (key renamed; present mode IMMEDIATE) |
| `Shader Mode: Async Shader Recompiler` | `Async Recompiler with Shader Interpreter` (value renamed, default used) |
| `Audio Provider: CellAudio` | `RSXAudio` (default; the right one for the VSH) |
| `Vblank NTSC Fixup: false` (old default) | false, although this build's default is **true** |

### Accuracy profile "acc1"

Applied with the current key names (`psvl-captures\rpcs3\backup-20261112\config_acc1.yml`; the previous file is `config.yml` in the same folder).

| Setting | Before | acc1 | Why (source) |
|---|---|---|---|
| Vblank NTSC Fixup | false | true | Vblank period becomes 1.001 s per 60 (59.94 Hz), as on a real PS3 at 720p/1080p (`RSXDisplayEngine.cpp`, vblank thread). It is this build's default. |
| Shader Mode | Async + interpreter | Legacy Recompiler (single-threaded) | No frame is ever drawn with the generic interpreter fallback while a shader compiles. |
| Shader Precision | High | Ultra | Uses the precise dot-product path for full-precision fragment ops (`FragmentProgramDecompiler.cpp`). |
| Strict Rendering Mode | false | true | "Enforces strict compliance to the API specification" (tooltip). |
| SPU XFloat Accuracy | Approximate | Accurate | SPU float vectors as hardware. |
| PPU Accurate Vector NaN Values, Set FPCC Bits, Set Saturation Bit, Accurate Non-Java Mode, Accurate Vector Estimates | false | true | Marked "Accuracy" in `system_config.h`; the estimates one is "hardware exact vrefp and vrsqrtefp". Changing these recompiles all PPU modules once (about 8 min). |
| Sleep Timers Accuracy | Usleep Only | All Timers | Tighter emulated sleep timing. |
| VSync Mode | Disabled | Disabled | Kept off: the PC's main screen is 30 Hz and must not pace the emulator. |

Unchanged: Vulkan, 1920x1080, resolution scale 100, Frame limit Auto, MSAA Auto, full-range RGB, RSXAudio.

Timing facts from the source:

- **Frame limit Auto = the Vblank Rate (60), not the display.** The limiter waits `1000000 / 60 = 16666 us` per flip (integer), so the VSH free-runs at about 60.002 fps regardless of the NTSC fixup. RPCS3 does not hold a flip until the next vblank unless Frame limit is "PS3 Native".
- **The emulated clock can be shifted without touching the PC clock:** `System > Console time offset (s)` is added in `sys_time.cpp`. This is how month colours and time-of-day brightness can be captured.
- **The per-frame log is a timing source.** During Canyon the RSX thread logs a line per frame with microsecond stamps: frames are evenly spaced (16-17 ms), so the emulator's pacing is good even when a recording is not.
- The VSH powered itself off after about 78 minutes of uptime with nothing playing (`SceVshForceShutdown` in the log). Restart RPCS3 for long sessions.
- The "database will be rebuilt" prompt appears at every boot, because RPCS3 is closed without a PS3 shutdown. It also picks up new files in `dev_hdd0\music`, so deleting `mms` by hand is not needed.



### Canyon: what was learned, and what is still not understood (12 Nov)

- **The accuracy profile does not change how the visualisers look.** Canyon looks the same under acc1, the old settings and two partial profiles when the session and track are handled the same way (controlled restarts, including a plain-old-settings control).
- **Canyon is a scene loop, not one scene.** A 235 s recording from one selection runs through about a dozen scenes in roughly 155 s and then repeats: blue canyon, snow, shards on a pale sky, pale sky with stars, green aurora, teal valleys, teal ribbons on black, white ridges, sand under a grey sky, olive and green hills, blue ocean. Contact sheet: `ps3-vis-canyon_..._acc1_timeline_every-10s_music-dark-and-long.png`. Re-selecting Canyon does not restart the loop.
- **It also has a soft pastel look:** the same kind of terrain under a bright blurred fog whose colour varies (purple, blue-purple, orange and pink, salmon, beige with red squares, grey with lavender dots). A 235 s recording in this look stayed purple throughout.
- **What decides crisp or pastel is not understood.** Observations:
  - Five sessions in which playback began with Canyon already selected (the VSH remembers the last visualiser across restarts) were purple pastel from the first frame, on four different tracks.
  - Sessions that began on Waves gave crisp Canyon on the first track every time (five sessions).
  - Later tracks in a Waves-started session were mixed: on 9 Nov four tracks in a row were crisp; on 12 Nov "Dark & Long (-6 dB)" was salmon pastel in two separate sessions, the sweep was orange pastel once and lavender-grey once, silence and the pulse were crisp once and pastel once.
  - A rule I tried ("pastel starts when a track begins while Canyon is active, and lasts until restart") was disproved by the next session.
- So the pastel look may be real firmware behaviour (for example a palette chosen per track or from the audio), an RPCS3 fault, or both. **The real PS3 has to settle it.** Until then both looks are kept and labelled: the files tagged `acc1` are whatever a Waves-started session gave; `acc1-washed` and `acc1-startedOnCanyon` are earlier pastel sets.
- Capture rules used: leave the player on Waves before closing RPCS3; confirm the first look-frame of a session is Waves; step back to Waves before changing track; restart the track (L1) before it can run out mid-take.
- Gaia is a timeline too (Earth rises for about 30 s, then a close orbit), which is why earlier runs seemed to have "different camera paths".

### The recorder loses frames by design

This explains the "10-25% dropped frames" in the 9 Nov captures. It is not the GPU, the settings or (mainly) the screen.

- `video_provider.cpp` stamps each frame with the **wall-clock** time, converts it to a slot on a fixed grid (`round(ms * Framerate / 1000)`) and **discards the frame if that slot is not later than the last one used**. `Framerate` is capped at 60 (`recording_config.h`).
- The VSH delivers about 60.002 frames a second onto a 60-slot grid, so everything depends on where the frames sit inside the slots. That phase is set by the first frame's readback delay and drifts slowly. In a good phase every frame is kept; in a bad phase exactly every other frame is discarded (30 fps) while the title bar still says 60.
- A short emulator stall (about 115-125 ms, a few per minute, cause not found in the log) re-randomises the phase, so a take can flip from 60 to 30 partway through.
- A window on a slow screen makes it worse (the present call adds delay): on the 30 Hz main screen the first test ran at 30 fps throughout. Off-screen is best. Window size does not matter: stills and recordings are always the emulated 1920x1080 image.

Mitigation used: record with the window off-screen, check every take's frame timestamps, retake up to five times and keep the best. `recording-stats_acc1.txt` (beside the captures) lists frames, lost frames and stalls for every kept take. Lost frames show as a two-slot gap in the file's timestamps, so analysis can see exactly where they are. Frame-exact motion still needs the real console or a patched recorder.

Other recorder facts: `recording.yml` is nested (`Video:` / `Audio:`) and read at start-up; bitrate is capped at 60 Mbps; the picture goes through swscale to yuv420p MPEG-4, so recordings are lossy and stills (F12, PNG) are the colour reference.

## PPSSPP (PSP)

### Accuracy profile "acc1"

`ppsspp.ini` before and after are in `psvl-captures\ppsspp\backup-20261112\`.

| Setting | Before | acc1 | Why (source) |
|---|---|---|---|
| SoftwareRenderer | False | True | Labelled "Software rendering (slow, accurate)" in the UI strings. It implements the GE per pixel, including the PSP's 4x4 dither matrix (`GPU/Software/DrawPixel.cpp`); the Vulkan backend has no dithering path. |
| CPUCore | 1 (JIT) | 0 (Interpreter) | The reference CPU implementation. |
| FunctionReplacements | True | False | No host-side substitutes for guest functions. |
| AnisotropyLevel | 4 (16x) | 0 (off) | The PSP has no anisotropic filtering. |

Unchanged: PSP-2000/3000 model, 1x resolution (480x272), frame skip off, buffer effects on.

Facts from the source:

- **PPSSPP's video dump has no pacing problem.** `Core/AVIDump.cpp` adds one frame per emulated frame with a fixed 1001/60000 time base, so the lossless FFV1 recordings are frame-exact (confirmed: about 1845 frames per 30.78 s in every take).
- **Theme colour is a stored registry value, not the clock.** `Core/HLE/sceReg.cpp` maps `/CONFIG/SYSTEM/XMB/THEME/color_mode` and `system_color` to `XmbThemeColorMode` and `XmbThemeSystemColor` in `ppsspp.ini`. The XMB's own Settings > Theme Settings > Colour writes them.
- PPSSPP has no clock-offset setting: `sceRtc` follows the PC clock.

### What the accurate path changes, and what it costs (measured 12 Nov)

- **Picture:** visually the same scenes, but the software renderer shows the PSP's 16-bit colour steps. In the same patch of the idle XMB gradient it produced 30 distinct levels where Vulkan produced 71. A recreation that wants the authentic look should band (and dither) like the software renderer, not like Vulkan.
- **Speed:** full speed for the XMB and Visual Player modes 1, 2, 4 and 5; about 90% for mode 3 (nebula), 97-99% for mode 6, and about 42% for mode 7 (full-screen texture). Slow emulation does not harm the recordings (one frame per emulated frame), it only makes a take cover less PSP time, so mode 7 was recorded with 75 s takes.
- **The monitor matters:** with the window on the 30 Hz main screen PPSSPP ran at exactly half speed whatever the CPU core (its vsync follows the monitor). On the 60 Hz monitor it runs at full speed.

## PS3 theme colours (RPCS3, 12 Nov)

- Settings > Theme Settings > Colour offers "Original" and **12 fixed colours** (silver, gold, light green, pink, green, violet, teal, blue, purple, amber, brown, red). They apply at once, with no restart.
- With "Original" the colour follows the month and the brightness follows the hour. Shifting the emulated clock (`Console time offset (s)`) showed: near black at 21:00, 00:30 and 03:00, full colour from 06:00 to 17:00; and a different colour for each month. **The monthly colours are not the 12 fixed ones**: they are softer (January khaki, February yellow-green, March taupe, April green, May slate, June blue, July teal, August violet, September peach, October olive-gold, November brown, December rose).
- Not measured: the exact day the month colour changes and the exact hours of the brightness steps (only the 20th of each month and eight times of day were sampled).

## PSP theme colours (PPSSPP, 12 Nov)

- Settings > Theme Settings > Color offers "By Month" and **34 fixed colours**. Entries 23-34 are silver, yellow, lime, pink, green, violet, cyan, blue, purple, amber, brown and red: the twelve monthly colours, in the same order as the PS3's fixed list. Entries 1-22 are extra shades (pinks, magentas, lavenders, greens, greys, a violet-to-pink and a red-to-pink gradient).
- Choosing "By Month" shows "The color will change each month." PPSSPP stores the result as `XmbThemeColorMode = 0`, `XmbThemeSystemColor = 11` in November.
- Visual Player mode 1 draws the XMB wave in the theme colour, so these colours apply to it too.
