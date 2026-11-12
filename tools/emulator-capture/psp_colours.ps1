# PSP Settings > Theme Settings with the Color picker OPEN on the current choice ("By Month", the top entry).
# Each step: Down one swatch, snapshot the picker, Cross to confirm, 2 stills, Cross to reopen the picker.
param([int]$Steps = 32, [int]$From = 1)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\win.ps1"
$ms = "C:\Users\Luke\Documents\psvl-emulators\ppsspp-bf11170ed407\memstick"; $shotDir = "$ms\PSP\SCREENSHOT"; $dest = "C:\Users\Luke\Documents\psvl-captures\ppsspp"
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front" }
function Keys([string]$k) { if ([W32]::GetForegroundWindow() -ne $w.H) { throw "PPSSPP lost focus; refusing '$k'" }; [System.Windows.Forms.SendKeys]::SendWait($k) }
for ($step = $From; $step -lt $From + $Steps; $step++) {
  Send-Key Down 150; Start-Sleep 1
  Snap-Win $w ("$PSScriptRoot\pspcol_pick_{0:D2}.png" -f $step) 500 | Out-Null
  Send-Key Z 150; Start-Sleep 3.5
  $before = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
  foreach ($q in 1, 2) { Keys "%d"; Start-Sleep -Milliseconds 300; Keys "t"; Start-Sleep -Milliseconds 1500 }
  Start-Sleep 1; $cnt = 0
  foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $before -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
    $cnt++; Move-Item $f.FullName ("$dest\20261112_ppsspp-bf11170ed407_psp-xmb-idle_silence_acc1-colour{0:D2}_still{1:D2}.png" -f $step, $cnt) -Force }
  "colour step $step stills $cnt"
  Send-Key Z 150; Start-Sleep 1.5
}
