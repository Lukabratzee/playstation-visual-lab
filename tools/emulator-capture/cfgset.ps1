# Copy an RPCS3 config file, changing the given "Section|Key" = value pairs (key is added if absent).
param([Parameter(Mandatory)][string]$In, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][hashtable]$Set)
$lines = [System.Collections.Generic.List[string]](Get-Content $In)
foreach ($sk in $Set.Keys) {
  $sec, $k = $sk -split '\|', 2
  $s = $lines.IndexOf("${sec}:"); if ($s -lt 0) { throw "no section $sec" }
  $e = $s + 1; while ($e -lt $lines.Count -and $lines[$e] -match '^\s') { $e++ }
  $i = -1; for ($j = $s + 1; $j -lt $e; $j++) { if ($lines[$j] -match ("^  " + [regex]::Escape($k) + ":")) { $i = $j; break } }
  $new = "  ${k}: $($Set[$sk])"; if ($i -ge 0) { $lines[$i] = $new } else { $lines.Insert($s + 1, $new) }
}
[System.IO.File]::WriteAllLines($Out, $lines); "wrote $Out"
