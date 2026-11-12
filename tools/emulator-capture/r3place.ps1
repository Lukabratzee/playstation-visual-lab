# Put the RPCS3 game window at (X,Y) and make its client area exactly 1920x1080 physical pixels.
param([int]$X = 300, [int]$Y = 120, [int]$CW = 1920, [int]$CH = 1080)
. "$PSScriptRoot\client.ps1"
for ($i = 0; $i -lt 5; $i++) {
  $w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1; $g = Get-ClientGeom $w
  if ($g.W -eq $CW -and $g.H -eq $CH -and $w.X -eq $X -and $w.Y -eq $Y) { break }
  [W32]::MoveWindow($w.H, $X, $Y, $w.W + $CW - $g.W, $w.Hgt + $CH - $g.H, $true) | Out-Null; Start-Sleep 1 }
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1; $g = Get-ClientGeom $w
"window $($w.X),$($w.Y) client $($g.W)x$($g.H) on $($g.Mon)"

