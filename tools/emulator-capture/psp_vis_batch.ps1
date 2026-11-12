# A stimulus is playing in the PSP music player with Visual Player mode $Current active (0 = OFF, 1..7 = strip order).
# For each target mode: Square opens the picker at the current item, step Left/Right, Cross confirms; then 5 stills + 30 s recording.
param([Parameter(Mandatory)][string]$Audio, [Parameter(Mandatory)][int]$Current, [int[]]$Modes = @(1, 2, 3, 4, 5, 6, 7),
      [int]$Stills = 5, [int]$Seconds = 30, [double]$Interval = 2, [string]$Tag = "_acc1", [string]$Date = "20261112")
. "$PSScriptRoot\win.ps1"
$names = @('off', 'wave-blue', 'spectrum-dots', 'nebula', 'oscilloscope', 'bars-pink', 'green-curve', 'texture-brown')
$ms = "C:\Users\Luke\Documents\psvl-emulators\ppsspp-bf11170ed407\memstick"
$dest = "C:\Users\Luke\Documents\psvl-captures\ppsspp"; $looks = "$dest\look-frames"; New-Item -ItemType Directory -Force $dest, $looks | Out-Null
$shotDir = "$ms\PSP\SCREENSHOT"; $vidDir = "$ms\PSP\VIDEO"; New-Item -ItemType Directory -Force $shotDir, $vidDir | Out-Null
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front; stopping without sending input" }
[W32]::SetCursorPos(2560, 1400)
function Keys([string]$k) { if ([W32]::GetForegroundWindow() -ne $w.H) { throw "PPSSPP lost focus; refusing '$k'" }; [System.Windows.Forms.SendKeys]::SendWait($k) }
foreach ($m in $Modes) {
  $effect = "psp-vis-$m-$($names[$m])"; $prefix = "${Date}_ppsspp-bf11170ed407_${effect}_${Audio}$Tag"
  Send-Key A 150; Start-Sleep 1.2
  for ($q = 0; $q -lt 9; $q++) { Send-Key Left 150; Start-Sleep 0.35 }   # clamps at OFF (checked)
  for ($q = 0; $q -lt $m; $q++) { Send-Key Right 150; Start-Sleep 0.6 }
  Start-Sleep 0.8; Snap-Win $w "$looks\${prefix}_picker.png" 650 | Out-Null
  Send-Key Z 150; $Current = $m
  Start-Sleep 4
  $b = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
  for ($i = 1; $i -le $Stills; $i++) { Keys "%d"; Start-Sleep -Milliseconds 300; Keys "t"; Start-Sleep -Milliseconds ([int]($Interval * 1000) - 300) }
  Start-Sleep 1; $n = 0
  foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $b -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
    $n++; Move-Item $f.FullName ("$dest\${prefix}_still{0:D2}{1}" -f $n, $f.Extension) }
  $bv = @(Get-ChildItem $vidDir -File | ForEach-Object FullName)
  Keys "%f"; Start-Sleep -Milliseconds 300; Keys "r"; Start-Sleep -Milliseconds 300; Keys "d"
  Start-Sleep $Seconds
  Keys "%f"; Start-Sleep -Milliseconds 300; Keys "r"; Start-Sleep -Milliseconds 300; Keys "d"; Start-Sleep 3
  $rec = ''
  foreach ($f in @(Get-ChildItem $vidDir -File | Where-Object { $bv -notcontains $_.FullName })) {
    $to = "$dest\${prefix}_rec01$($f.Extension)"
    for ($t = 0; $t -lt 20 -and -not (Test-Path $to); $t++) { try { Move-Item $f.FullName $to -ErrorAction Stop } catch { Start-Sleep 1 } }
    $rec = (ffprobe -v error -count_frames -select_streams v -show_entries stream=width,height,nb_read_frames,duration -of csv=p=0 $to) }
  "$(Get-Date -Format HH:mm:ss) mode $m $($names[$m]): stills=$n rec=[$rec]"
}

