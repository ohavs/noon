# What lies above what while a part of the screen is being chosen.
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Stop'; New-Item -ItemType Directory -Force $Out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null; Start-Sleep 2 } catch { }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int s);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  public static void Keys(params byte[] k) { foreach (byte b in k) keybd_event(b, 0, 0, IntPtr.Zero); Array.Reverse(k); foreach (byte b in k) keybd_event(b, 0, 2, IntPtr.Zero); }
  static string Cls(IntPtr h) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); return s.ToString(); }
  public static void Hide(string c) { ShowWindow(FindWindowW(c, "Noon"), 0); }
  public static string List() {
    var o = new StringBuilder("in front: " + Cls(GetForegroundWindow()) + "\n"); int n = 0;
    EnumWindows((h, l) => { n++; string c = Cls(h); if (!c.StartsWith("Noon")) return true; R r; GetWindowRect(h, out r); uint a = 99; bool ok = GetWindowDisplayAffinity(h, out a); var t = new StringBuilder(99); GetWindowTextW(h, t, 99); o.AppendFormat("  {0}. {1} '{2}' visible={3} {4},{5} {6}x{7} ex={8:x} affinity={9} {10}\n", n, c, t, IsWindowVisible(h), r.l, r.t, r.r - r.l, r.b - r.t, GetWindowLongW(h, -20), a, ok); return true; }, IntPtr.Zero);
    return o.ToString();
  }
}
'@
function Shot($name) { $i = New-Object System.Drawing.Bitmap 1920, 1080; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose() }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; [L]::SetCursorPos(900, 600) | Out-Null
$run = Start-Process $Exe -ArgumentList '--for', '60' -PassThru; Start-Sleep 7
'before'; [L]::List()
[L]::Keys(0x11, 0x12, 0x53)
foreach ($ms in 60, 200, 700, 1500) { Start-Sleep -Milliseconds $ms; "after $ms more ms"; [L]::List() }
Shot 'a-choosing'; [L]::Hide('NoonPick'); Start-Sleep -Milliseconds 300; Shot 'b-without-the-chooser'; [L]::List()
Get-Content "$env:LOCALAPPDATA\Noon\log.txt" -Tail 8
Stop-Process -Id $run.Id -ErrorAction SilentlyContinue
