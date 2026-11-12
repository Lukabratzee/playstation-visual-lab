# XMB idle background at other emulated times and dates, using RPCS3's "Console time offset (s)" (the PC clock is untouched).
# Theme colour = Original, so the month decides the colour and the hour the brightness. One RPCS3 restart per item.
$S = $PSScriptRoot; . "$S\win.ps1"
$Bk = "C:\Users\Luke\Documents\psvl-captures\rpcs3\backup-20261112"; $r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"
$dest = "C:\Users\Luke\Documents\psvl-captures\rpcs3"; $shotDir = "$r\screenshots"
$today = (Get-Date).Date
$items = @()
$items += [pscustomobject]@{ Name = 'now'; Target = $null }
foreach ($h in '00:30', '03:00', '06:00', '09:00', '12:00', '15:00', '21:00') { $items += [pscustomobject]@{ Name = "time$($h -replace ':', '')"; Target = $today + [timespan]$h } }
foreach ($m in 12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10) { $y = if ($m -eq 12) { 2026 } else { 2027 }; $items += [pscustomobject]@{ Name = ("month{0:D2}-day20-1300" -f $m); Target = (Get-Date -Year $y -Month $m -Day 20 -Hour 13 -Minute 0 -Second 0) } }
foreach ($it in $items) {
  if ($it.Name -in 'now', 'time0030') { continue }
  $off = if ($it.Target) { [int64][math]::Round(($it.Target - (Get-Date)).TotalSeconds) } else { 0 }
  & "$S\cfgset.ps1" -In "$Bk\config_acc1.yml" -Out "$Bk\config_acc1_timeoffset.yml" -Set @{ 'System|Console time offset (s)' = "$off" } | Out-Null
  & "$S\r3boot.ps1" -Config "$Bk\config_acc1_timeoffset.yml" -Look "c3_$($it.Name)" | Out-Null
  & "$S\r3keys.ps1" -Keys Back,sleep2,X,sleep45 -Name "c3_$($it.Name)_xmb" | Out-Null
  $w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
  if (-not (Focus-Win $w)) { "$($it.Name): RPCS3 not in front, skipped"; continue }
  if ($it.Name -eq 'now') {
    & "$S\r3place.ps1" -X 2700 -Y 120 | Out-Null
    & "$S\r3cap.ps1" -Effect 'ps3-xmb-idle' -Audio 'silence' -Tag '_acc1' -Stills 10 -Seconds 30 -MaxTries 4
    continue }
  $b = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
  foreach ($q in 1..3) { Send-Key F12 60; Start-Sleep -Milliseconds 1790 }
  Start-Sleep 1.5; $cnt = 0
  foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $b -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
    $cnt++; Move-Item $f.FullName ("$dest\20261112_rpcs3-0.0.43-20574_ps3-xmb-idle_silence_acc1-$($it.Name)_still{0:D2}.png" -f $cnt) -Force }
  "$(Get-Date -Format HH:mm:ss) $($it.Name): offset $off s, stills $cnt"
}
# back to the normal clock, RPCS3 closed
Get-Process rpcs3 -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 8
Copy-Item "$Bk\config_acc1.yml" "$r\config\config.yml" -Force; "config restored to acc1 (offset 0)"
