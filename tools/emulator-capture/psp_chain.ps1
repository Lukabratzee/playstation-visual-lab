# PSP Visual Player, accuracy profile (software renderer + interpreter), 7 modes per stimulus.
# Starts in the Memory Stick list with the focus on item 4. List: 1 Dark & Long (-6 dB), 2 Dark & Long (MP3 320k), 3 Dark & Long,
# 4 Alberto Balsalm, 5 pulse x60, 6 sweep x60, 7 silence x60. Every key is refused unless PPSSPP is in front.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\win.ps1"
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front" }
function Step([string]$k) { Send-Key $k 150; Start-Sleep -Milliseconds 1500 }
function Restart-Track([string]$away, [string]$back) { Step X; Step $away; Step Z; Start-Sleep 2; Step X; Step $back; Step Z; Start-Sleep 3 }
function Batch([string]$audio, [int[]]$modes) { & "$PSScriptRoot\psp_vis_batch.ps1" -Audio $audio -Current 0 -Modes $modes }
"$(Get-Date -Format HH:mm:ss) silence";  Step Down; Step Down; Step Down; Step Z; Start-Sleep 3; Batch 'silence' @(1, 2, 3, 4, 5, 6, 7)
"$(Get-Date -Format HH:mm:ss) sweep";    Step X; Step Up; Step Z; Start-Sleep 3; Batch 'frequency_sweep' @(1, 2, 3, 4, 5, 6, 7)
"$(Get-Date -Format HH:mm:ss) pulse";    Step X; Step Up; Step Z; Start-Sleep 3; Batch '75bpm_pulse' @(1, 2, 3, 4, 5, 6, 7)
$D = 'music-underworld-dark-and-long'
"$(Get-Date -Format HH:mm:ss) run D";    Step X; Step Up; Step Up; Step Z; Start-Sleep 3; Batch $D @(1, 2, 3)
Restart-Track Down Up; Batch $D @(4, 5, 6); Restart-Track Down Up; Batch $D @(7)
$E = 'music-underworld-dark-and-long-minus6db'
"$(Get-Date -Format HH:mm:ss) run E";    Step X; Step Up; Step Up; Step Z; Start-Sleep 3; Batch $E @(1, 2, 3)
Restart-Track Down Up; Batch $E @(4, 5, 6); Restart-Track Down Up; Batch $E @(7)
"$(Get-Date -Format HH:mm:ss) MP3 copy"; Step X; Step Down; Step Z; Start-Sleep 3; Batch 'music-underworld-dark-and-long-mp3-320k' @(2, 5)
"$(Get-Date -Format HH:mm:ss) all done"
