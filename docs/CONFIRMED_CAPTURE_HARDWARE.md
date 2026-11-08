# Confirmed physical hardware and capture chain (ADR-003)

**Recorded:** 8 November 2026  
**Source:** User-confirmed hardware and working setup. No capture was performed during this update.

| Device | In user's possession | Current capture route | Work-session action |
|---|---|---|---|
| PS3 Fat | Yes | User reports successful PS3-to-Elgato HDMI recording | Keep existing working HDMI capture workflow. Document console firmware, exact capture device, output resolution/frame rate, colours and any intermediate equipment **without assuming any particular HDCP handling**. |
| PS3 Slim | Yes | User reports successful direct PS3 HDMI capture with Elgato; console used for the test not yet identified | Verify which model(s) the existing workflow works with; use the same settings for a paired comparison. |
| PSP-3000 | Yes | Has a model-specific video-out cable | Identify whether cable carries composite or component, and whether present capture equipment accepts that signal. Test real capture including aspect/cropping and audio. |
| PSP-1000 | Yes | Standard external video output unavailable | Use direct observation or filmed screen as secondary physical reference; compare against PSP-3000 and PPSSPP where applicable. |

## Capture priority

1. **PS3:** Use the *already working* Elgato HDMI chain. Make a short native capture of the PS3 XMB idle wave and at least one built-in music visualiser, with firmware and display settings recorded. Do not purchase replacement cabling just because generic PS3 capture articles warn about HDCP. HDMI/HDCP behavior can depend on the complete existing capture chain; do not speculate about how user's chain works or document any workaround unless user elects to describe it.
2. **PSP-3000:** Determine output connector type and verify Elgato/adapter compatibility. If supported, record the XMB idle background and enumerate all Visual Player modes on the actual PSP firmware; record the cycle order and test silence vs pulse/tone stimulus.
3. **Cross-model checks:** Compare PS3 Fat and Slim under matching firmware/settings when possible. Use PSP-1000 to observe any firmware-dependent differences; record the display with a fixed camera if needed. Do not assume two consoles with different firmware produce identical output.
4. **Emulator counterparts:** After an original capture exists, reproduce equivalent conditions in RPCS3 or an XMB-capable PPSSPP build. Treat emulator output as an additional reference, not more authoritative than the original device.

## Answers recorded during session 1 (8 Nov 2026, user-reported)

- Capture card: **Elgato HD60 S+** (HDMI in, USB 3.0 out).
- PS3 Fat and Slim: both on the latest system software (exact version numbers still to be read from Settings > System Settings > System Information).
- PSP-3000 cable: **component**. The HD60 S+ takes HDMI only, so the PSP-3000 cannot be captured with the current equipment (a component-to-HDMI converter would be needed). Decision: use PPSSPP with an XMB-capable build as the PSP reference; filmed observation of the PSP-1000/3000 stays optional.
- Planned PS3 workflow: PS3 -> HD60 S+ -> the Mac. Frames are grabbed from the capture device while the user drives the PS3 menus and music player.

## Still unknown (collect during Work; not blockers for scaffolding)

- Exact PS3 and PSP firmware version numbers, and which PS3 model(s) produced usable HDMI recordings.
- Mac capture compatibility: the HD60 S+ was not attached to the Mac when checked (absent from the USB and AVFoundation device lists), so resolution, frame rate, colour range and audio path are unmeasured.

**Data hygiene:** Captures, console software, copyrighted music and extracted firmware shaders stay in user-controlled local folders outside the distributable repository. Record only metadata and content hashes in `references/manifest-template.csv`.
