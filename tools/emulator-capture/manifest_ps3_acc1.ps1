# Append manifest rows for the 12 Nov acc1 PS3 captures (files with "_acc1" in the name) that are not listed yet.
$man = "C:\Users\Luke\Documents\psvl-captures\manifest.csv"; $dir = "C:\Users\Luke\Documents\psvl-captures\rpcs3"
$have = @{}; Import-Csv $man | ForEach-Object { $have[$_.local_capture_path] = 1 }
$stats = @{}; Get-Content "$dir\recording-stats_acc1.txt" | ForEach-Object { $n = ($_ -split ' \| ')[0].Trim(); $stats[$n] = ($_ -split ' \| ', 2)[1] }
$labels = @{ 'ps3-xmb-idle' = 'XMB background, idle (Original theme)'; 'ps3-vis-waves' = 'PS3 music Visual Player: Waves'; 'ps3-vis-canyon' = 'PS3 music Visual Player: Canyon (scene loop, about 155 s)'; 'ps3-vis-gaia' = 'PS3 music Visual Player: Gaia (Earth rising into close orbit)' }
$base = "RPCS3 0.0.43-20574-8183f6e3 Vulkan on RTX PRO 4500 (driver 596.36); accuracy profile acc1 (psvl-captures\rpcs3\backup-20261112\config_acc1.yml; docs/EMULATOR_ACCURACY.md): 1920x1080, scale 100, Frame limit Auto, VSync Mode Disabled, Vblank NTSC Fixup true, Shader Mode Legacy Recompiler, Shader Precision Ultra, Strict Rendering Mode, SPU XFloat Accurate, PPU accuracy flags on, Sleep Timers All Timers, full RGB range, RSXAudio; XMB Original theme; window off-screen or on the 60 Hz side monitor (does not affect the 1920x1080 output); music from dev_hdd0\music; stimuli = bit-exact 60x loops (psvl-audio\looped-482s); music = the user's own tracks, not committed"
$cols = 'source_type,platform,model,firmware,emulator_build,graphics_backend,effect_id,effect_label,capture_date_utc,audio_test_id,output_resolution,fps,colour_range,capture_method,settings_notes,sha256,confidence,local_capture_path' -split ','
$rows = foreach ($f in Get-ChildItem $dir -File -Filter '20261112_*_acc1*' | Where-Object { $_.Extension -in '.png', '.mp4' } | Sort-Object Name) {
  if ($have.ContainsKey($f.FullName)) { continue }
  $parts = $f.BaseName -split '_'
  $effect = $parts[2]; $audio = if ($parts[3] -eq '75bpm') { '75bpm_pulse' } elseif ($parts[3] -eq 'frequency') { 'frequency_sweep' } else { $parts[3] }
  $tag = ($parts | Where-Object { $_ -like 'acc1*' }) | Select-Object -First 1
  $note = switch -Regex ($tag) {
    'colour(\d+)' { $names = 'silver', 'gold', 'light green', 'pink', 'green', 'violet', 'teal', 'blue', 'purple', 'amber', 'brown', 'red'; "Theme Settings > Colour = fixed colour $($Matches[1]) of 12 ($($names[[int]$Matches[1] - 1])); taken inside the Theme Settings menu at about 13:35 GMT"; break }
    'time(\d\d)(\d\d)' { "Colour = Original; emulated clock set to $($Matches[1]):$($Matches[2]) on 12 Nov 2026 with RPCS3 Console time offset (PC clock untouched)"; break }
    'month(\d\d)-day20' { "Colour = Original; emulated date set to the 20th of month $($Matches[1]) at 13:00 with RPCS3 Console time offset (PC clock untouched)"; break }
    'long-startedOnCanyon' { "single 235 s take; Canyon in its soft pastel look (session began with Canyon already selected)"; break }
    'startedOnCanyon' { "Canyon in its soft pastel look (session began with Canyon already selected)"; break }
    'long' { "single 235 s take from one selection: shows the whole scene loop (crisp look)"; break }
    'washed' { "Canyon in its soft pastel look (cause not understood; see EMULATOR_ACCURACY.md)"; break }
    default { if ($effect -eq 'ps3-vis-canyon') { "Canyon as a Waves-started session gave it (crisp or pastel varies by track; see EMULATOR_ACCURACY.md)" } else { '' } } }
  $info = ffprobe -v error -select_streams v:0 -show_entries stream=width,height -of csv=p=0 $f.FullName; $w, $h = $info -split ','
  $o = [ordered]@{}; foreach ($c in $cols) { $o[$c] = '' }
  $o.source_type = 'emulator'; $o.platform = 'PS3'; $o.model = 'RPCS3 (emulated CECH)'; $o.firmware = '4.90 (dev_flash version.txt release:04.9000)'
  $o.emulator_build = '0.0.43-20574-8183f6e3'; $o.graphics_backend = 'Vulkan'; $o.effect_id = $effect; $o.effect_label = $labels[$effect]
  $o.capture_date_utc = $f.LastWriteTimeUtc.ToString('yyyy-MM-ddTHH:mm:ssZ'); $o.audio_test_id = $audio; $o.output_resolution = "${w}x${h}"
  $o.colour_range = 'full (RPCS3 Use full RGB output range: true)'
  if ($f.Extension -eq '.png') { $o.capture_method = 'RPCS3 F12 screenshot (emulated output, lossless PNG)' }
  else { $o.fps = '60'; $o.capture_method = "RPCS3 F11 recorder (mpeg4 4:2:0 lossy, wall-clock 60/s grid; aac audio). Take checked from timestamps: $($stats[$f.Name])" }
  $o.settings_notes = if ($note) { "$base; $note" } else { $base }
  $o.sha256 = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower(); $o.confidence = 'unverified-vs-hardware'; $o.local_capture_path = $f.FullName
  [pscustomobject]$o }
if ($rows) { $rows | Export-Csv $man -Append -NoTypeInformation -Encoding utf8; "added $(@($rows).Count) rows" } else { "nothing new" }
"total rows: " + (Import-Csv $man).Count
