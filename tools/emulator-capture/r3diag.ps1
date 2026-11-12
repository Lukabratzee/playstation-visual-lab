# Diagnostic recording: per second, frames kept by the recorder, RPCS3 CPU cores used, and which app is in the foreground.
param([int]$Seconds = 60, [string]$Name = "diag", [string]$Tap = "", [int]$Every = 4)
. "$PSScriptRoot\win.ps1"
$r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"; $t = "C:\Users\Luke\Documents\psvl-captures\rpcs3\recorder-tests"
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front" }
$p = Get-Process rpcs3; $b = @(Get-ChildItem "$r\recordings" -File | ForEach-Object FullName)
Send-Key F11 60; $last = $p.TotalProcessorTime.TotalSeconds; $sw = [Diagnostics.Stopwatch]::StartNew(); $lt = 0.0
$rows = for ($i = 0; $i -lt $Seconds; $i++) { Start-Sleep -Milliseconds 1000; $p.Refresh(); $now = $p.TotalProcessorTime.TotalSeconds; $el = $sw.Elapsed.TotalSeconds
  if ($Tap -and ($i % $Every) -eq ($Every - 1)) { Send-Key $Tap 40 }
  $fg = [W32]::GetForegroundWindow(); $fp = 0; [W32]::GetWindowThreadProcessId($fg, [ref]$fp) | Out-Null
  [pscustomobject]@{ T = [math]::Round($el, 1); Cpu = [math]::Round(($now - $last) / ($el - $lt), 2); Fg = (Get-Process -Id $fp -ErrorAction SilentlyContinue).Name }; $last = $now; $lt = $el }
if ([W32]::GetForegroundWindow() -ne $w.H) { Focus-Win $w | Out-Null }
Send-Key F11 60; Start-Sleep 4
$f = Get-ChildItem "$r\recordings" -File | Where-Object { $b -notcontains $_.FullName } | Select-Object -First 1
$to = "$t\20261112_$Name.mp4"; for ($q = 0; $q -lt 15; $q++) { try { Move-Item $f.FullName $to -Force -ErrorAction Stop; break } catch { Start-Sleep 1 } }
$c = @{}; ffprobe -v error -select_streams v -show_entries packet=pts_time -of csv=p=0 $to | ForEach-Object { $s = [int][math]::Floor([double]($_ -replace ',', '')); $c[$s] = 1 + [int]$c[$s] }
"kept/s : " + ((0..($Seconds - 1) | ForEach-Object { [int]$c[$_] }) -join ' ')
"cpu    : " + (($rows | ForEach-Object Cpu) -join ' ')
"fg     : " + (($rows | Group-Object Fg | ForEach-Object { "$($_.Name)x$($_.Count)" }) -join ' ')
