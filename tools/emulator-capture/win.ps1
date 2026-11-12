# Helpers for driving emulator windows from PowerShell (dot-source this file).
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
if (-not ("W32" -as [type])) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class W32 {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr p);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [DllImport("user32.dll")] public static extern void SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
}
"@
}
# Per-monitor v2 so window rects and CopyFromScreen agree on mixed-DPI monitors.
if (-not [W32]::SetProcessDpiAwarenessContext([IntPtr](-4))) { [W32]::SetProcessDPIAware() | Out-Null }

function Get-Wins([string]$proc) {
  $ids = @(Get-Process $proc -ErrorAction SilentlyContinue | ForEach-Object Id)
  $list = New-Object System.Collections.ArrayList
  [W32]::EnumWindows({ param($h, $p)
    $pid2 = 0; [W32]::GetWindowThreadProcessId($h, [ref]$pid2) | Out-Null
    if ($ids -contains $pid2 -and [W32]::IsWindowVisible($h)) {
      $sb = New-Object System.Text.StringBuilder 256; [W32]::GetWindowText($h, $sb, 256) | Out-Null
      $r = New-Object W32+RECT; [W32]::GetWindowRect($h, [ref]$r) | Out-Null
      [void]$list.Add([pscustomobject]@{ H = $h; Title = $sb.ToString(); X = $r.L; Y = $r.T; W = $r.R - $r.L; Hgt = $r.B - $r.T })
    }
    return $true }, [IntPtr]::Zero) | Out-Null
  $list
}

function Focus-Win($w) {
  # Never take focus from an app the user is working in: only from the emulators or the Claude window.
  $fg = [W32]::GetForegroundWindow(); $fp = 0; [W32]::GetWindowThreadProcessId($fg, [ref]$fp) | Out-Null
  $fname = (Get-Process -Id $fp -ErrorAction SilentlyContinue).Name
  if ($fg -ne $w.H -and $fname -notin @('rpcs3', 'PPSSPPWindows64', 'claude')) { $script:TargetH = $w.H; Write-Warning "user app '$fname' is in front; not taking focus"; return $false }
  if ($fg -eq $w.H) { $script:TargetH = $w.H; return $true }   # already in front: an Alt tap would open its menu bar
  # Alt tap lets SetForegroundWindow succeed from a background process.
  [W32]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [W32]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
  [W32]::SetForegroundWindow($w.H) | Out-Null; Start-Sleep -Milliseconds 300
  $script:TargetH = $w.H
  return ([W32]::GetForegroundWindow() -eq $w.H)
}

$VK = @{ Up=0x26; Down=0x28; Left=0x25; Right=0x27; Enter=0x0D; Esc=0x1B; Space=0x20; Back=0x08; Tab=0x09;
  F1=0x70; F2=0x71; F3=0x72; F4=0x73; F5=0x74; F6=0x75; F7=0x76; F8=0x77; F9=0x78; F10=0x79; F11=0x7A; F12=0x7B;
  Home=0x24; End=0x23; PgUp=0x21; PgDn=0x22; Del=0x2E; Alt=0x12; Ctrl=0x11; Shift=0x10 }

$script:TargetH = [IntPtr]::Zero   # set by Focus-Win; Send-Key refuses to type into any other window
function Send-Key([string]$k, [int]$holdMs = 120) {
  if ($script:TargetH -ne [IntPtr]::Zero -and [W32]::GetForegroundWindow() -ne $script:TargetH) { throw "Send-Key '$k' refused: target window is not in the foreground" }
  if ($VK.ContainsKey($k)) { $vk = $VK[$k] } else { $vk = [byte][char]$k.ToUpper() }
  $ext = @(0x26,0x28,0x25,0x27,0x24,0x23,0x21,0x22,0x2E) -contains $vk
  $scan = [byte][W32]::MapVirtualKey($vk, 0)
  $f = 0; if ($ext) { $f = 1 }
  [W32]::keybd_event([byte]$vk, $scan, $f, [UIntPtr]::Zero); Start-Sleep -Milliseconds $holdMs
  [W32]::keybd_event([byte]$vk, $scan, ($f -bor 2), [UIntPtr]::Zero); Start-Sleep -Milliseconds 150
}

function Snap-Win($w, [string]$out, [int]$maxW = 1400) {
  $r = New-Object W32+RECT; [W32]::GetWindowRect($w.H, [ref]$r) | Out-Null
  $bw = $r.R - $r.L; $bh = $r.B - $r.T
  $bmp = New-Object System.Drawing.Bitmap $bw, $bh
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size); $g.Dispose()
  if ($bw -gt $maxW) { $s = New-Object System.Drawing.Bitmap $bmp, $maxW, ([int]($bh * $maxW / $bw)); $bmp.Dispose(); $bmp = $s }
  $bmp.Save($out); $bmp.Dispose(); $out
}

function Click-Win($w, [double]$fx, [double]$fy) {
  # fx, fy: position as a fraction of the window's outer width/height (from a scaled snapshot).
  $r = New-Object W32+RECT; [W32]::GetWindowRect($w.H, [ref]$r) | Out-Null
  $x = [int]($r.L + $fx * ($r.R - $r.L)); $y = [int]($r.T + $fy * ($r.B - $r.T))
  [W32]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 120
  [W32]::mouse_event(0x02, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [W32]::mouse_event(0x04, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 200; [W32]::SetCursorPos(2560, 1400)
}
