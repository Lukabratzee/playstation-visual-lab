# Client-area geometry of a window, relative to its monitor, in physical pixels.
. "$PSScriptRoot\win.ps1"
if (-not ("W32b" -as [type])) {
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W32b {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref PT p);
}
"@
}
function Get-ClientGeom($w) {
  $cr = New-Object W32b+RECT; [W32b]::GetClientRect($w.H, [ref]$cr) | Out-Null
  $p = New-Object W32b+PT; [W32b]::ClientToScreen($w.H, [ref]$p) | Out-Null
  $scr = [System.Windows.Forms.Screen]::FromHandle($w.H)
  [pscustomobject]@{ X = $p.X; Y = $p.Y; W = $cr.R; H = $cr.B; Mon = $scr.DeviceName; MonX = $scr.Bounds.X; MonY = $scr.Bounds.Y; MonW = $scr.Bounds.Width; MonH = $scr.Bounds.Height; RelX = $p.X - $scr.Bounds.X; RelY = $p.Y - $scr.Bounds.Y }
}
