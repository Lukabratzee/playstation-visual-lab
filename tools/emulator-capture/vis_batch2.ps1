# A track is playing full-screen in RPCS3 with the visualiser on the first of $Modes. Square (Z) steps Waves -> Canyon -> Gaia -> Waves.
# The session must have STARTED playback on Waves: if the VSH starts on a remembered Canyon, Canyon renders as a purple haze all session.
# Canyon and Gaia evolve from the moment they are selected, so they are recorded first (from selection) and stills come after;
# a retake re-selects the mode (three Square presses go round the cycle).
param([Parameter(Mandatory)][string]$Audio, [string[]]$Modes = @('waves', 'canyon', 'gaia'), [string]$Tag = "_acc1", [int]$Seconds = 30)
. "$PSScriptRoot\win.ps1"
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front; nothing sent" }
foreach ($vis in $Modes) {
  if ($vis -in 'gaia', 'canyon') { Start-Sleep 1; & "$PSScriptRoot\r3cap.ps1" -Effect "ps3-vis-$vis" -Audio $Audio -Tag $Tag -Seconds $Seconds -RecFirst -Stills 10 -RetryKeys Z, Z, Z }
  else { Start-Sleep 4; & "$PSScriptRoot\r3cap.ps1" -Effect "ps3-vis-$vis" -Audio $Audio -Tag $Tag -Seconds $Seconds }
  Send-Key Z 150; Start-Sleep 1
}
"done $Audio $(Get-Date -Format HH:mm:ss)"
