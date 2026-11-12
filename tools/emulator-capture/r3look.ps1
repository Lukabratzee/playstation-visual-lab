# Look at RPCS3's emulated output while its window is off-screen: optional key presses, then an F12 shot moved to a look folder.
param([string[]]$Keys = @(), [double]$Wait = 1.5, [string]$Name = "look")
. "$PSScriptRoot\win.ps1"
$r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"; $shots = "$r\screenshots"
$lookDir = "C:\Users\Luke\Documents\psvl-captures\rpcs3\look-frames"; New-Item -ItemType Directory -Force $lookDir, $shots | Out-Null
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front; no input sent" }
foreach ($k in $Keys) { Send-Key $k 150; Start-Sleep -Milliseconds 700 }
Start-Sleep $Wait
$b = @(Get-ChildItem $shots -File | ForEach-Object FullName)
Send-Key F12 60; Start-Sleep 1.5
$f = Get-ChildItem $shots -File | Where-Object { $b -notcontains $_.FullName } | Select-Object -First 1
if (-not $f) { throw "no F12 shot appeared" }
$to = "$lookDir\$(Get-Date -Format HHmmss)_$Name.png"; Move-Item $f.FullName $to
$small = "$PSScriptRoot\r3look_$Name.png"; ffmpeg -hide_banner -loglevel error -y -i $to -vf scale=640:-1 $small; $small
