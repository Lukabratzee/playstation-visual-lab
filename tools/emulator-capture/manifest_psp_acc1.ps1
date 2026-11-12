# Append manifest rows for the 12 Nov acc1 PSP captures (PPSSPP software renderer) that are not listed yet.
$man = "C:\Users\Luke\Documents\psvl-captures\manifest.csv"; $dir = "C:\Users\Luke\Documents\psvl-captures\ppsspp"
$have = @{}; Import-Csv $man | ForEach-Object { $have[$_.local_capture_path] = 1 }
$labels = @{ 'psp-xmb-idle' = 'PSP XMB background, idle'; 'psp-vis-1-wave-blue' = 'PSP Visual Player mode 1 (XMB-style wave in the theme colour)'; 'psp-vis-2-spectrum-dots' = 'PSP Visual Player mode 2 (dot spectrum)'; 'psp-vis-3-nebula' = 'PSP Visual Player mode 3 (nebula of rings)'; 'psp-vis-4-oscilloscope' = 'PSP Visual Player mode 4 (oscilloscope lines)'; 'psp-vis-5-bars-pink' = 'PSP Visual Player mode 5 (block bars)'; 'psp-vis-6-green-curve' = 'PSP Visual Player mode 6 (dashed curve on green)'; 'psp-vis-7-texture-brown' = 'PSP Visual Player mode 7 (brown texture)' }
$base = "PPSSPP master bf11170ed407 (v1.20.4-4728), accuracy profile acc1 (psvl-captures\ppsspp\backup-20261112\ppsspp_acc1.ini; docs/EMULATOR_ACCURACY.md): SoftwareRenderer True, CPUCore 0 (interpreter), FunctionReplacements False, AnisotropyLevel 0, 1x resolution, PSP-2000/3000 model, firmware 6.61 from Sony; window on the 60 Hz monitor; ScreenshotMode 1 (game image), PNG; music on the emulated Memory Stick; stimuli = bit-exact 60x loops (psvl-audio\looped-482s); music = the user's own tracks, not committed; XMB theme Original, colour By Month unless noted"
$cols = 'source_type,platform,model,firmware,emulator_build,graphics_backend,effect_id,effect_label,capture_date_utc,audio_test_id,output_resolution,fps,colour_range,capture_method,settings_notes,sha256,confidence,local_capture_path' -split ','
$rows = foreach ($f in Get-ChildItem $dir -File -Filter '20261112_*_acc1*' | Where-Object { $_.Extension -in '.png', '.avi' } | Sort-Object Name) {
  if ($have.ContainsKey($f.FullName)) { continue }
  $parts = $f.BaseName -split '_'
  $effect = $parts[2]; $audio = if ($parts[3] -eq '75bpm') { '75bpm_pulse' } elseif ($parts[3] -eq 'frequency') { 'frequency_sweep' } else { $parts[3] }
  $tag = ($parts | Where-Object { $_ -like 'acc1*' }) | Select-Object -First 1
  $note = if ($tag -match 'colour(\d+)') { "Settings > Theme Settings > Color = fixed colour $($Matches[1]) of 34 (23-34 are the twelve monthly colours); taken inside the Theme Settings menu" } else { '' }
  $o = [ordered]@{}; foreach ($c in $cols) { $o[$c] = '' }
  $o.source_type = 'emulator'; $o.platform = 'PSP'; $o.model = 'PPSSPP (emulated PSP-2000/3000)'; $o.firmware = '6.61'
  $o.emulator_build = 'master bf11170ed407'; $o.graphics_backend = 'Software renderer'; $o.effect_id = $effect; $o.effect_label = $labels[$effect]
  $o.capture_date_utc = $f.LastWriteTimeUtc.ToString('yyyy-MM-ddTHH:mm:ssZ'); $o.audio_test_id = $audio; $o.output_resolution = '480x272'; $o.colour_range = 'full'
  if ($f.Extension -eq '.png') { $o.capture_method = 'PPSSPP Debug > Take screenshot (game image, lossless PNG)' }
  else { $fr = ffprobe -v error -count_frames -select_streams v -show_entries stream=nb_read_frames,duration -of csv=p=0 $f.FullName; $dur, $nf = $fr -split ','
    $o.fps = '59.94'; $o.capture_method = "PPSSPP File > Record > Record display (lossless FFV1 BGRA, one frame per emulated frame, no audio): $nf frames = $([math]::Round([double]$dur, 2)) s of PSP time" }
  $o.settings_notes = if ($note) { "$base; $note" } else { $base }
  $o.sha256 = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower(); $o.confidence = 'unverified-vs-hardware'; $o.local_capture_path = $f.FullName
  [pscustomobject]$o }
if ($rows) { $rows | Export-Csv $man -Append -NoTypeInformation -Encoding utf8; "added $(@($rows).Count) rows" } else { "nothing new" }
$m = Import-Csv $man; "total rows: $($m.Count); missing files: " + @($m | Where-Object { -not (Test-Path $_.local_capture_path) }).Count
$m | Where-Object { $_.local_capture_path -like '*ppsspp\20261112*_acc1*' } | Group-Object { $_.local_capture_path -replace '.*\.', '' } | ForEach-Object { "$($_.Name): $($_.Count)" }
