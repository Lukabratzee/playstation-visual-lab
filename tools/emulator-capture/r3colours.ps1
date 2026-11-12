# In Settings > Theme Settings with "Colour" focused and the picker closed (current choice = Original, the top entry).
# For each step: open the picker, move down one swatch, snapshot the picker, confirm, wait, take 3 F12 stills.
param([int]$N = 14, [int]$From = 1)
. "$PSScriptRoot\win.ps1"
$r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"; $dest = "C:\Users\Luke\Documents\psvl-captures\rpcs3"; $shotDir = "$r\screenshots"
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front" }
for ($i = $From; $i -lt $From + $N; $i++) {
  Send-Key X 150; Start-Sleep 1.5; Send-Key Down 150; Start-Sleep 1.2
  Snap-Win $w "$PSScriptRoot\col_pick_$i.png" 700 | Out-Null
  Send-Key X 150; Start-Sleep 5
  $b = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
  foreach ($q in 1..3) { Send-Key F12 60; Start-Sleep -Milliseconds 1790 }
  Start-Sleep 1.5; $cnt = 0
  foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $b -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
    $cnt++; Move-Item $f.FullName ("$dest\20261112_rpcs3-0.0.43-20574_ps3-xmb-idle_silence_acc1-colour{0:D2}_still{1:D2}.png" -f $i, $cnt) -Force }
  "colour step $i stills $cnt"
}
