# Navigate to a track (keys), start it, then capture Waves, Canyon, Gaia. $Length = track length in seconds.
param([Parameter(Mandatory)][string]$Audio, [string[]]$Nav = @(), [Parameter(Mandatory)][int]$Length, [string[]]$Modes = @('waves', 'canyon', 'gaia'))
. "$PSScriptRoot\win.ps1"
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front; nothing sent" }
foreach ($k in $Nav) { if ($k -match '^sleep(\d+)$') { Start-Sleep ([int]$Matches[1]) } else { Send-Key $k 150; Start-Sleep 1.3 } }
$global:PsvlTrackLen = $Length; $global:PsvlTrackEnd = (Get-Date).AddSeconds($Length - 6)
Start-Sleep 5
& "$PSScriptRoot\r3look.ps1" -Name "run_$Audio" | Out-Null
& "$PSScriptRoot\vis_batch2.ps1" -Audio $Audio -Modes $Modes
