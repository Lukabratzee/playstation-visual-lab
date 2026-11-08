# Project status — 8 November 2026

## Tested in this preparation environment

- v0.1 browser prototype retained without changes to its rendering or audio JavaScript.
- `npm test`: PASS (4 of 4 unit tests).
- `npm run check`: PASS (all listed JavaScript syntax checks).
- `python3 -m py_compile tools/generate_reference_audio.py`: PASS.
- `python3 tools/generate_reference_audio.py --output /tmp/psvl-test-signals`: PASS. Three original, stereo, 16-bit 44.1 kHz, 8-second WAV stimuli generated and inspected (silence, 75 BPM pulse, logarithmic frequency sweep).
- Updated user decisions, reference capture guidance, first Work execution plan, read-only macOS preflight, capture metadata template and provenance boundaries.
- v0.3: recorded PS3 Fat/Slim, PSP-1000/3000, user-confirmed **working PS3 HDMI -> Elgato** and PSP-3000 video-out cable. No console captures were performed by this project update.

## Not performed here

- No execution on an Apple Silicon Mac; Mac model and macOS version unknown.
- No local file playback or system audio API verified on a Mac.
- No physical PlayStation device attached during this project update. Console **models are known**; firmware versions and exact capture hardware interfaces remain unknown.
- RPCS3 and PPSSPP XMB have not been run in this planning update.
- Native Rust/wgpu binary has not been built. All browser visual studies are approximate, not console-verified.

## Next action

Run `docs/FIRST_WORK_SESSION.md` in Work mode with local user-approved access to the Mac and console hardware. Add actual test logs, filenames, capture hashes and backend information to this status page as work proceeds.
