# Send pad keys to RPCS3 (guarded), then save a look-frame by window snapshot (window must be on-screen).
param([string[]]$Keys = @(), [double]$Gap = 0.9, [double]$Wait = 2, [string]$Name = "k")
. "$PSScriptRoot\win.ps1"
$w = Get-Wins rpcs3 | Where-Object Title -like 'FPS*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "RPCS3 not in front; nothing sent" }
foreach ($k in $Keys) { if ($k -match '^sleep(\d+)$') { Start-Sleep ([int]$Matches[1]) } else { Send-Key $k 150; Start-Sleep $Gap } }
Start-Sleep $Wait; Snap-Win $w "$PSScriptRoot\r3_$Name.png" 700
