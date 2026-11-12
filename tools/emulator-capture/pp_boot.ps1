# Close PPSSPP if running (answering its exit prompt), optionally set ini keys, start it and load the XMB (File > Load XMB (VSH)).
param([hashtable]$Set = @{}, [int]$Wait = 25)
. "$PSScriptRoot\win.ps1"
$d = "C:\Users\Luke\Documents\psvl-emulators\ppsspp-bf11170ed407"; $iniPath = "$d\memstick\PSP\SYSTEM\ppsspp.ini"
$p = Get-Process PPSSPPWindows64 -ErrorAction SilentlyContinue
if ($p) {
  $w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
  $p.CloseMainWindow() | Out-Null; Start-Sleep 2
  if (Get-Process PPSSPPWindows64 -ErrorAction SilentlyContinue) {   # "not saved your progress" prompt: Yes
    $dlg = Get-Wins PPSSPPWindows64 | Where-Object { $_.H -ne $w.H } | Select-Object -First 1
    if ($dlg -and (Focus-Win $dlg)) { [System.Windows.Forms.SendKeys]::SendWait("y"); Start-Sleep 1; if (Get-Process PPSSPPWindows64 -ErrorAction SilentlyContinue) { [System.Windows.Forms.SendKeys]::SendWait("{ENTER}") } }
    elseif (Focus-Win $w) { [System.Windows.Forms.SendKeys]::SendWait("{ENTER}") } }
  for ($i = 0; $i -lt 20 -and (Get-Process PPSSPPWindows64 -ErrorAction SilentlyContinue); $i++) { Start-Sleep 1 }
  if (Get-Process PPSSPPWindows64 -ErrorAction SilentlyContinue) { throw "PPSSPP did not close" } }
if ($Set.Count) { $t = Get-Content $iniPath; foreach ($k in $Set.Keys) { $t = $t -replace ("^" + [regex]::Escape($k) + " = .*$"), "$k = $($Set[$k])" }; Set-Content $iniPath $t -Encoding utf8BOM; ($Set.Keys | ForEach-Object { "$_ = $($Set[$_])" }) -join '; ' }
Start-Process "$d\PPSSPPWindows64.exe" -WorkingDirectory $d; Start-Sleep 8
$w = Get-Wins PPSSPPWindows64 | Where-Object Title -like 'PPSSPP*' | Select-Object -First 1
if (-not (Focus-Win $w)) { throw "PPSSPP not in front" }
[System.Windows.Forms.SendKeys]::SendWait("%f"); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{DOWN 5}"); Start-Sleep -Milliseconds 400; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
Start-Sleep $Wait; $w = Get-Wins PPSSPPWindows64 | Select-Object -First 1; $w.Title; Snap-Win $w "$PSScriptRoot\pp_boot.png" 700
