# Close RPCS3 if running (WM_CLOSE on its windows), optionally swap in a config file, boot the XMB, wait for full speed,
# put a 960x540 window on DISPLAY2 and save a look-frame. Recordings and F12 stills stay 1920x1080 whatever the window size.
param([string]$Config = "", [string]$Look = "boot")
. "$PSScriptRoot\client.ps1"
$r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"
$p = Get-Process rpcs3 -ErrorAction SilentlyContinue
if ($p) { $p | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 2
  Get-Wins rpcs3 | ForEach-Object { }  # game window closes with the main one
  for ($i = 0; $i -lt 30 -and (Get-Process rpcs3 -ErrorAction SilentlyContinue); $i++) { Start-Sleep 1; Get-Process rpcs3 -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null } }
  if (Get-Process rpcs3 -ErrorAction SilentlyContinue) { throw "RPCS3 did not close" } }
if ($Config) { Copy-Item $Config "$r\config\config.yml" -Force; "config <- $Config" }
Start-Process "$r\rpcs3.exe" -ArgumentList "`"$r\dev_flash\vsh\module\vsh.self`"" -WorkingDirectory $r
$ok = 0
for ($i = 0; $i -lt 120 -and $ok -lt 3; $i++) { Start-Sleep 2; $w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1; if ($w -and $w.Title -match 'FPS: (5[89]|6[01])') { $ok++ } else { $ok = 0 } }
& "$PSScriptRoot\r3place.ps1" -X -1050 -Y 150 -CW 960 -CH 540
Start-Sleep 10
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1; $w.Title
Snap-Win $w "$PSScriptRoot\r3_$Look.png" 700
