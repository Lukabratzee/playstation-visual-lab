# Run a PowerShell command line detached (no 10-minute tool limit); output goes to scratchpad\job_<name>.log, ending with JOBEND.
param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][string]$Command)
$log = "$PSScriptRoot\job_$Name.log"; Remove-Item $log -ErrorAction SilentlyContinue
$wrapped = "& { try { $Command } catch { 'JOBERROR: ' + `$_ } finally { 'JOBEND ' + (Get-Date -Format HH:mm:ss) } } *>&1 | ForEach-Object { `$_.ToString() | Add-Content -LiteralPath '$log' }"
$enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wrapped))
Start-Process pwsh -ArgumentList '-NoProfile', '-EncodedCommand', $enc -WindowStyle Hidden
"started job $Name -> $log"
