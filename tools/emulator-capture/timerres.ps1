# Sample the Windows system timer resolution (ms). 15.6 = nobody's high-resolution request is being honoured.
param([int]$Samples = 20, [int]$Ms = 500)
if (-not ("NtT" -as [type])) { Add-Type 'using System; using System.Runtime.InteropServices; public class NtT { [DllImport("ntdll.dll")] public static extern int NtQueryTimerResolution(out uint min, out uint max, out uint cur); }' }
$o = for ($i = 0; $i -lt $Samples; $i++) { $a = 0; $b = 0; $c = 0; [NtT]::NtQueryTimerResolution([ref]$a, [ref]$b, [ref]$c) | Out-Null; "{0:N1}" -f ($c / 10000); Start-Sleep -Milliseconds $Ms }
"timer resolution ms: " + ($o -join ' ')
