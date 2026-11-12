# One capture set from RPCS3 (window may be off-screen): N F12 stills and an F11 recording.
# RPCS3's recorder stamps frames by wall clock on a 60/s grid and discards a frame whose slot is taken, so a take can
# silently lose every other frame. Each take is therefore checked (gap histogram) and repeated until it is clean.
param([Parameter(Mandatory)][string]$Effect, [Parameter(Mandatory)][string]$Audio, [string]$Tag = "_acc1",
      [int]$Stills = 5, [int]$Seconds = 30, [int]$FirstStill = 1, [string]$RecNo = "01", [switch]$NoRec, [switch]$RecFirst,
      [string[]]$RetryKeys = @(), [int]$MaxTries = 5, [int]$MaxLost = 2, [string]$Date = "20261112")
. "$PSScriptRoot\win.ps1"
$r = "C:\Users\Luke\Documents\rpcs3-v0.0.18-12915-9afa9609_win64"; $dest = "C:\Users\Luke\Documents\psvl-captures\rpcs3"
$shotDir = "$r\screenshots"; $recDir = "$r\recordings"; New-Item -ItemType Directory -Force $shotDir, $recDir | Out-Null
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front; nothing sent" }
$prefix = "${Date}_rpcs3-0.0.43-20574_${Effect}_${Audio}$Tag"
function Ensure-Time([int]$need) {
  if ($global:PsvlTrackEnd -and (Get-Date).AddSeconds($need) -gt $global:PsvlTrackEnd) {
    Send-Key Q 150; Start-Sleep 3; $global:PsvlTrackEnd = (Get-Date).AddSeconds($global:PsvlTrackLen - 5); "  track restarted (L1) at $(Get-Date -Format HH:mm:ss)" }
}
function Take-Stills {
  if ($Stills -le 0) { return }
  Ensure-Time ($Stills * 2 + 4)
  $b = @(Get-ChildItem $shotDir -File | ForEach-Object FullName)
  for ($n = 1; $n -le $Stills; $n++) { Send-Key F12 60; Start-Sleep -Milliseconds 1790 }
  Start-Sleep 2; $n = $FirstStill - 1
  foreach ($f in @(Get-ChildItem $shotDir -File | Where-Object { $b -notcontains $_.FullName } | Sort-Object LastWriteTime)) {
    $n++; Move-Item $f.FullName ("$dest\${prefix}_still{0:D2}{1}" -f $n, $f.Extension) -Force }
  "$(Get-Date -Format HH:mm:ss) $Effect ${Audio}: stills to $n"
}
function Take-Rec {
  # Keeps the best take (fewest lost frames); stops early once a take is clean.
  $best = $null; $bestLost = [int]::MaxValue; $bestLine = ''
  for ($try = 1; $try -le $MaxTries; $try++) {
    if ($try -gt 1) { foreach ($k in $RetryKeys) { Send-Key $k 150; Start-Sleep 1.2 } }
    Ensure-Time ($Seconds + 6)
    $br = @(Get-ChildItem $recDir -File | ForEach-Object FullName)
    Send-Key F11 60; Start-Sleep $Seconds; Send-Key F11 60; Start-Sleep 3
    $f = Get-ChildItem $recDir -File | Where-Object { $br -notcontains $_.FullName } | Select-Object -First 1
    if (-not $f) { "  try ${try}: no recording file"; continue }
    $tmp = "$recDir\_take$try.mp4"; for ($t = 0; $t -lt 120; $t++) { try { Move-Item $f.FullName $tmp -Force -ErrorAction Stop; break } catch { Start-Sleep 1 } }
    $pts = @(ffprobe -v error -select_streams v -show_entries packet=pts_time -of csv=p=0 $tmp | ForEach-Object { [double]($_ -replace ',', '') } | Sort-Object)
    $gaps = for ($i = 1; $i -lt $pts.Count; $i++) { [int][math]::Round(($pts[$i] - $pts[$i - 1]) * 60) }
    $lost = 0; $gaps | Where-Object { $_ -in 2, 3 } | ForEach-Object { $lost += $_ - 1 }; $stalls = @($gaps | Where-Object { $_ -ge 4 }).Count
    $hist = (($gaps | Group-Object | Sort-Object { [int]$_.Name } | ForEach-Object { "$($_.Name)x$($_.Count)" }) -join ' ')
    $line = "${prefix}_rec$RecNo.mp4 | try $try | frames $($pts.Count) in {0:N2} s | lost frames $lost | stalls $stalls | gaps $hist" -f ($pts[-1] - $pts[0])
    "  $line"
    if ($lost -lt $bestLost) { if ($best) { Remove-Item $best -Force }; $best = $tmp; $bestLost = $lost; $bestLine = $line } else { Remove-Item $tmp -Force }
    if ($bestLost -le $MaxLost) { break }
  }
  if ($best) { Move-Item $best "$dest\${prefix}_rec$RecNo.mp4" -Force; $bestLine += " | KEPT (best of $([math]::Min($try, $MaxTries)))"; $bestLine; Add-Content "$dest\recording-stats_acc1.txt" $bestLine }
}
if ($RecFirst) { if (-not $NoRec) { Take-Rec }; Take-Stills } else { Take-Stills; if (-not $NoRec) { Take-Rec } }
