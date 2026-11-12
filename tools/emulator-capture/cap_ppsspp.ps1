# PPSSPP capture batch: $Stills screenshots (Debug > Take screenshot) then a separate $Seconds Record display.
param([Parameter(Mandatory)][string]$Effect, [Parameter(Mandatory)][string]$Audio,
      [int]$Stills = 5, [int]$Seconds = 30, [double]$Interval = 2, [int]$FirstStill = 1, [string]$RecNo = "01", [string]$Tag = "_acc1", [string]$Date = "20261112")
. "$PSScriptRoot\win.ps1"
$ms = "C:\Users\Luke\Documents\psvl-emulators\ppsspp-bf11170ed407\memstick"
$dest = "C:\Users\Luke\Documents\psvl-captures\ppsspp"; New-Item -ItemType Directory -Force $dest | Out-Null
$prefix = "${Date}_ppsspp-bf11170ed407_${Effect}_${Audio}$Tag"
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front; stopping without sending input" }
[W32]::SetCursorPos(2560, 1400)
function Keys([string]$k) {
  if ([W32]::GetForegroundWindow() -ne $w.H) { throw "PPSSPP lost focus; refusing to send '$k'" }
  [System.Windows.Forms.SendKeys]::SendWait($k)
}
$shotDir = "$ms\PSP\SCREENSHOT"; $vidDir = "$ms\PSP\VIDEO"; New-Item -ItemType Directory -Force $shotDir, $vidDir | Out-Null
$b = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
for ($i = 1; $i -le $Stills; $i++) { Keys "%d"; Start-Sleep -Milliseconds 300; Keys "t"; Start-Sleep -Milliseconds ([int]($Interval * 1000) - 300) }
Start-Sleep 1
$n = $FirstStill - 1
foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $b -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
  $n++; Move-Item $f.FullName ("$dest\${prefix}_still{0:D2}{1}" -f $n, $f.Extension) -Force }
"$(Get-Date -Format HH:mm:ss) stills to $n"
if ($Seconds -gt 0) {
  $bv = @(Get-ChildItem $vidDir -File | ForEach-Object FullName)
  Keys "%f"; Start-Sleep -Milliseconds 300; Keys "r"; Start-Sleep -Milliseconds 300; Keys "d"
  "$(Get-Date -Format HH:mm:ss) recording " + (Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*').Title
  Start-Sleep $Seconds
  Keys "%f"; Start-Sleep -Milliseconds 300; Keys "r"; Start-Sleep -Milliseconds 300; Keys "d"; Start-Sleep 3
  foreach ($f in @(Get-ChildItem $vidDir -File | Where-Object { $bv -notcontains $_.FullName })) {
    $to = "$dest\${prefix}_rec$RecNo$($f.Extension)"
    for ($t = 0; $t -lt 20 -and -not (Test-Path $to); $t++) { try { Move-Item $f.FullName $to -ErrorAction Stop } catch { Start-Sleep 1 } }
    "  rec: $(Split-Path $to -Leaf) $((Get-Item $to -ErrorAction SilentlyContinue).Length) bytes"
    ffprobe -v error -count_frames -show_entries stream=codec_name,width,height,pix_fmt,r_frame_rate,nb_read_frames,duration -of compact $to }
}
