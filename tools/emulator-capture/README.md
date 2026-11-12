# Emulator capture scripts (Session 2, as used)

PowerShell 7 scripts that drove RPCS3 and PPSSPP on the Windows PC on 12 Nov 2026. They are kept as a record of the method and as a starting point, not as a polished tool: paths to this PC's emulator and capture folders are written into them.

Background and findings: [`docs/EMULATOR_ACCURACY.md`](../../docs/EMULATOR_ACCURACY.md) and section 6a of [`docs/EMULATOR_RUNBOOK.md`](../../docs/EMULATOR_RUNBOOK.md).

Safety rules built in: keys are only sent to an emulator window that is confirmed to be in the foreground, and focus is never taken from any app other than the emulators or Claude (`win.ps1`).

| Script | What it does |
|---|---|
| `win.ps1`, `client.ps1` | Window helpers: find, focus (guarded), send keys, snapshot, client-area size |
| `job.ps1` | Run a long capture detached, logging to a file |
| `cfgset.ps1` | Copy an RPCS3 `config.yml` with chosen keys changed |
| `r3boot.ps1`, `r3place.ps1`, `r3keys.ps1`, `r3look.ps1` | Restart RPCS3 into the XMB, place its window, send pad keys, take an F12 look-frame |
| `r3cap.ps1` | One PS3 capture set: F12 stills and F11 recordings that are checked for lost frames and retaken (best of N kept) |
| `vis_batch2.ps1`, `r3run.ps1` | Waves, Canyon, Gaia for one track |
| `r3colours.ps1`, `chain3.ps1` | PS3 theme colours; months and times of day through `Console time offset (s)` |
| `r3diag.ps1`, `timerres.ps1` | Diagnostics used to find the recorder's frame loss |
| `pp_boot.ps1`, `cap_ppsspp.ps1`, `psp_vis_batch.ps1`, `psp_chain.ps1`, `psp_mode7.ps1`, `psp_colours.ps1` | PPSSPP: restart into the XMB, stills and lossless recordings, the 7 Visual Player modes, theme colours |
| `manifest_ps3_acc1.ps1`, `manifest_psp_acc1.ps1` | Append hashed rows to the local capture manifest |

PowerShell variable names are case-insensitive: two of these scripts were bitten by `$n`/`$N` and `$b`/`$B` clashes during the session. Watch for that when editing.
