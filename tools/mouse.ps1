# How the mouse of the whole computer does while a version of Noon runs: mouse.ps1 LABEL EXE
param([string]$Label, [string]$Exe, [string]$Motion = 'off', [switch]$Covered)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Linq; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text;
public class M {
  [StructLayout(LayoutKind.Sequential)] public struct MI { public uint type; public int dx, dy; public uint data, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] public struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public int dx; [FieldOffset(12)] public int dy; [FieldOffset(16)] public uint data; [FieldOffset(20)] public uint flags; [FieldOffset(24)] public uint time; [FieldOffset(32)] public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct GUI { public int size; public uint flags; public IntPtr active, focus, capture, menu, move, caret; public R rc; }
  [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint t, ref GUI g);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Each f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  static string Cls(IntPtr h) { var s = new StringBuilder(99); GetClassName(h, s, 99); return s.ToString(); }
  static double Us(long t) { return t * 1e6 / Stopwatch.Frequency; }
  static string Say(List<double> v) { v.Sort(); return v.Count == 0 ? "-" : string.Format("mid {0:N0}  1% above {1:N0}  worst {2:N0} us", v[v.Count / 2], v[v.Count * 99 / 100], v[v.Count - 1]); }
  public static string Move(int x0, int y0, int w, int h, double secs) {
    int sw = GetSystemMetrics(0), sh = GetSystemMetrics(1);
    var send = new List<double>(); var seen = new List<double>(); int lost = 0, slow = 0;
    var one = new IN[1]; var t = Stopwatch.StartNew(); int n = 0;
    while (t.Elapsed.TotalSeconds < secs) {
      double a = n * 0.021; int x = x0 + (int)(w * (0.5 + 0.5 * Math.Sin(a))), y = y0 + (int)(h * (0.5 + 0.5 * Math.Sin(a * 0.7)));
      one[0].type = 0; one[0].flags = 0x8001; one[0].dx = (int)Math.Ceiling(x * 65536.0 / sw); one[0].dy = (int)Math.Ceiling(y * 65536.0 / sh);
      long b = Stopwatch.GetTimestamp(); SendInput(1, one, 40); long c = Stopwatch.GetTimestamp(); send.Add(Us(c - b)); if (Us(c - b) > 3000) slow++;
      P p; while (true) { GetCursorPos(out p); long d = Stopwatch.GetTimestamp(); if (Math.Abs(p.x - x) < 3 && Math.Abs(p.y - y) < 3) { seen.Add(Us(d - b)); break; } if (Us(d - b) > 30000) { lost++; break; } }
      n++; while (t.Elapsed.TotalMilliseconds < n) { }
    }
    return string.Format("{0} moves; sending: {1}; until it moved: {2}; never: {3}; held up for over 3 ms: {4}", send.Count, Say(send), Say(seen), lost, slow);
  }
  // Whether the mouse of a window of Noon is tied to the one of Explorer's desktop.
  public static string Tied(int pid) {
    var o = new StringBuilder(); IntPtr prog = FindWindow("Progman", null); uint q; uint ex = GetWindowThreadProcessId(prog, out q);
    var g = new GUI(); g.size = Marshal.SizeOf(typeof(GUI)); GetGUIThreadInfo(ex, ref g);
    o.AppendFormat("Explorer's desktop {0}: active {1:x} focus {2:x}\n", ex, (long)g.active, (long)g.focus);
    var seen = new Dictionary<uint, string>();
    Each f = (h, l) => { uint p; uint t = GetWindowThreadProcessId(h, out p); if (p == pid) { string v; seen.TryGetValue(t, out v); if (v == null || !v.Contains(Cls(h))) seen[t] = v + " " + Cls(h); } return true; };
    EnumWindows((h, l) => { f(h, l); EnumChildWindows(h, f, IntPtr.Zero); return true; }, IntPtr.Zero);
    foreach (var k in seen) { var i = new GUI(); i.size = g.size; bool ok = GetGUIThreadInfo(k.Key, ref i); o.AppendFormat("Noon's {0} ({1}): {4} active {2:x} focus {3:x} -> {5}\n", k.Key, k.Value.Trim(), (long)i.active, (long)i.focus, ok, i.active != IntPtr.Zero && i.active == g.active ? "TIED" : "free"); }
    return o.ToString();
  }
}
'@
function Cpu { $o = @{}; foreach ($n in 'noon', 'explorer', 'dwm', 'csrss') { $o[$n] = (Get-Process $n -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }; $o }
function Drive($what, $x, $y, $w, $h) {
  $a = Cpu; $r = [M]::Move($x, $y, $w, $h, 3); $b = Cpu
  "$Label | $what | $r"
  "$Label | $what | busy in 3 s: noon {0:N0} ms, explorer {1:N0} ms, dwm {2:N0} ms, csrss {3:N0} ms" -f ($b.noon - $a.noon), ($b.explorer - $a.explorer), ($b.dwm - $a.dwm), ($b.csrss - $a.csrss)
}
$run = $null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null; Start-Sleep 1 } catch { }
$data = "$env:LOCALAPPDATA\Noon"
$top = $null; if ($Covered) { $top = Start-Process notepad -WindowStyle Maximized -PassThru; Start-Sleep 2 }
if ($Exe) { New-Item -ItemType Directory -Force $data | Out-Null; Set-Content "$data\settings.txt" "motion $Motion"; $run = Start-Process $Exe -ArgumentList '--for', '60' -PassThru; Start-Sleep 9 }
$sw = [M]::GetSystemMetrics(0); $sh = [M]::GetSystemMetrics(1)
"$Label | screen $sw x $sh, Windows $([Environment]::OSVersion.Version)"
if ($Covered) {
  1..3 | ForEach-Object { Drive "covered by a window, $_" 100 150 ($sw - 200) ($sh - 300) }
  Stop-Process -Id $top.Id -ErrorAction SilentlyContinue
  if ($run) { Get-Content "$data\log.txt" -Tail 6 | ForEach-Object { "$Label | log: $_" }; Stop-Process -Id $run.Id; Start-Sleep 1; Remove-Item $data -Recurse -Force }
  exit
}
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
[M]::Click(960, 700); Start-Sleep -Milliseconds 900
if ($run) { [M]::Tied($run.Id) }
Drive 'over the desktop' 100 150 ($sw - 200) ($sh - 300)
Drive 'over the taskbar' 100 ($sh - 30) ($sw - 200) 20
$f = Start-Process notepad -PassThru; Start-Sleep 2
$i = [Diagnostics.Process]::GetProcessById($f.Id)
Drive 'with a program in front' 100 150 ($sw - 200) ($sh - 300)
Drive 'across the top' 100 0 ($sw - 200) 60
Stop-Process -Id $f.Id -ErrorAction SilentlyContinue
if ($run) { Get-Content "$data\log.txt" -Tail 12 -ErrorAction SilentlyContinue | ForEach-Object { "$Label | log: $_" }; Stop-Process -Id $run.Id -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue }
