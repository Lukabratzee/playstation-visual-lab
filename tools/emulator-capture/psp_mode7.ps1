# Mode 7 runs at about 42% speed in the software renderer, so its 30 s wall-clock takes held only 13 s of PSP time.
# Re-record it with 75 s takes (about 31 s of PSP time). List focus starts on item 1.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\win.ps1"
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front" }
function Step([string]$k) { Send-Key $k 150; Start-Sleep -Milliseconds 1500 }
function M7([string]$audio) { & "$PSScriptRoot\psp_vis_batch.ps1" -Audio $audio -Current 0 -Modes 7 -Stills 0 -Seconds 75 }
Step Z; Start-Sleep 3; M7 'music-underworld-dark-and-long-minus6db'
Step X; Step Down; Step Down; Step Z; Start-Sleep 3; M7 'music-underworld-dark-and-long'
Step X; Step Down; Step Down; Step Z; Start-Sleep 3; M7 '75bpm_pulse'
Step X; Step Down; Step Z; Start-Sleep 3; M7 'frequency_sweep'
Step X; Step Down; Step Z; Start-Sleep 3; M7 'silence'
Step X; "$(Get-Date -Format HH:mm:ss) mode 7 retakes done"
