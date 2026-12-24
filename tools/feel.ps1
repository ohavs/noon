# How long a window that lies in the desktop waits for its mouse, without Noon and while it rests and works.
param([string]$Exe, [string]$Motion = 'off')
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public class F {
  [StructLayout(LayoutKind.Explicit, Size = 40)] public struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public int dx; [FieldOffset(12)] public int dy; [FieldOffset(16)] public uint data; [FieldOffset(20)] public uint flags; [FieldOffset(24)] public uint time; [FieldOffset(32)] public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, back; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] public struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  public delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr menu, IntPtr i, IntPtr o);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern bool PostThreadMessageW(uint t, uint m, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern IntPtr GetMessageExtraInfo();
  [DllImport("user32.dll")] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  static bool[] got = new bool[100000]; static int[] ys = new int[100000]; static int id = 1;
  // Of the moves that were sent one by one, and not in a bunch after a late wake of the sender, how many got lost.
  static string Alone(int from, int to) { double f = 1000.0 / Stopwatch.Frequency; int alone = 0, lost = 0, bunch = 0; string first = ""; for (int i = from + 1; i < to - 1; i++) { double a = (at[i] - at[i - 1]) * f, b = (at[i + 1] - at[i]) * f; if (a < 1 || b < 1) { bunch++; continue; } alone++; if (!got[i]) { lost++; if (lost < 9) first += string.Format("{0}ms ", (int)((at[i] - at[from]) * f)); } } return string.Format("   sent alone {0}, of them lost {1}; in a bunch {2}; lost at {3}", alone, lost, bunch, first); }
  static string Missed(int from, int to, Dictionary<string, int> under) { int n = 0, lo = 9999, hi = 0, run = 0, most = 0; for (int i = from; i < to; i++) { if (got[i]) { run = 0; continue; } n++; run++; if (run > most) most = run; if (ys[i] < lo) lo = ys[i]; if (ys[i] > hi) hi = ys[i]; } string u = ""; foreach (var k in under) u += k.Key + " " + k.Value + ", "; return string.Format("   missed {0}, between y {1} and {2}, most in a row {3}; under the mouse: {4}", n, lo, hi, most, u); }
  static long[] at = new long[100000]; static List<double> wait = new List<double>(); static Proc keep;
  static IntPtr On(IntPtr h, uint m, IntPtr w, IntPtr l) { if (m == 0x200) { int i = (int)GetMessageExtraInfo(); if (i > 0 && i < at.Length) got[i] = true; if (i > 0 && i < at.Length) lock (wait) wait.Add((Stopwatch.GetTimestamp() - at[i]) * 1e6 / Stopwatch.Frequency); return IntPtr.Zero; } return DefWindowProcW(h, m, w, l); }
  static void Key(byte k, bool up) { keybd_event(k, 0, up ? 2u : 0u, IntPtr.Zero); }
  static string Say(string what, int sent) { lock (wait) { wait.Sort(); int n = wait.Count; int late = 0; foreach (double d in wait) if (d > 8000) late++; string s = n == 0 ? "nothing arrived" : string.Format("{0} of {1} arrived; waited mid {2:N0}  1% above {3:N0}  worst {4:N0} us; over 8 ms: {5}", n, sent, wait[n / 2], wait[n * 99 / 100], wait[n - 1], late); wait.Clear(); return what + ": " + s; } }
  public static string Exe;
  // The short second Noon, as the search starts it, and its end soon after.
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
  [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  // Two windows that have nothing to do with Noon give the keyboard to each other: what that costs is the price of Windows.
  static uint two = 0; static Proc keep2;
  static void Two() {
    var ok = new ManualResetEvent(false);
    var t = new Thread(() => {
      keep2 = (h, m, w, l) => DefWindowProcW(h, m, w, l); var c = new WC(); c.proc = keep2; c.name = "FeelOther"; c.back = (IntPtr)6; RegisterClassW(ref c); two = GetCurrentThreadId();
      IntPtr a = CreateWindowExW(0x80, "FeelOther", "", 0x90000000, 40, 40, 200, 80, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero), was = IntPtr.Zero;
      RegisterHotKey(IntPtr.Zero, 1, 3, 0x4A); ok.Set();
      MSG m2; while (GetMessageW(out m2, IntPtr.Zero, 0, 0) > 0) { if (m2.m == 0x312) { IntPtr f = GetForegroundWindow(); if (f != a) { was = f; SetForegroundWindow(a); } else SetForegroundWindow(was); } else DispatchMessageW(ref m2); }
      UnregisterHotKey(IntPtr.Zero, 1);
    }); t.IsBackground = true; t.Start(); ok.WaitOne();
  }
  static void Second() { ThreadPool.QueueUserWorkItem(_ => { var i = new ProcessStartInfo(Exe, "--find") { RedirectStandardInput = true, RedirectStandardOutput = true, UseShellExecute = false, CreateNoWindow = true }; var p = Process.Start(i); p.PriorityClass = ProcessPriorityClass.BelowNormal; Thread.Sleep(400); try { p.Kill(); } catch { } }); }
  public static List<string> Run(bool noon, string plain) {
    var o = new List<string>(); uint tid = 0; int err = 0; var ok = new ManualResetEvent(false);
    SetCursorPos(960, 760); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); Thread.Sleep(500);
    var t = new Thread(() => {
      keep = On; var c = new WC(); c.proc = keep; c.name = "FeelTest"; c.back = (IntPtr)6; RegisterClassW(ref c); tid = GetCurrentThreadId();
      IntPtr h = CreateWindowExW(0x08000000, "FeelTest", "", 0x50000000, 700, 640, 500, 200, FindWindow("Progman", null), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); err = h == IntPtr.Zero ? Marshal.GetLastWin32Error() : 0;
      SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x53); ok.Set();
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
    }); t.IsBackground = true; t.Start(); ok.WaitOne(); if (err != 0) { o.Add("no window: " + err); return o; } Thread.Sleep(600);
    int sw = GetSystemMetrics(0), sh = GetSystemMetrics(1); var one = new IN[1];
    foreach (string what in plain.Split('|')) {
      if (what.Contains("two other")) Two();
      var k = Stopwatch.StartNew(); int n = 0, keys = 0, first = id; var under = new Dictionary<string, int>();
      while (k.Elapsed.TotalSeconds < 5) {
        if (what[0] == 't' && k.Elapsed.TotalMilliseconds > keys * 450) { keys++; byte c1 = (byte)(what.Contains("note") ? 0x4E : what.Contains("two other") ? 0x4A : 0x20); Key(0x11, false); Key(0x12, false); Key(c1, false); Key(c1, true); Key(0x12, true); Key(0x11, true); }
        if (what[0] == 'o' && k.Elapsed.TotalMilliseconds > keys * 900) { keys++; Second(); }
        int x = 760 + (int)(180 * (1 + Math.Sin(n * 0.05))), y = 700 + n % 60;
        one[0].flags = 0x8001; one[0].dx = (int)Math.Ceiling(x * 65536.0 / sw); one[0].dy = (int)Math.Ceiling(y * 65536.0 / sh); one[0].extra = (IntPtr)id;
        at[id] = Stopwatch.GetTimestamp(); ys[id] = y; SendInput(1, one, 40); id++; n++; if (n % 4 == 0) { P p; GetCursorPos(out p); var c = new System.Text.StringBuilder(99); GetClassNameW(WindowFromPoint(p), c, 99); int v; under.TryGetValue(c.ToString(), out v); under[c.ToString()] = v + 1; }
        while (k.Elapsed.TotalMilliseconds < n * 4) { if (k.Elapsed.TotalMilliseconds < n * 4 - 2) Thread.Sleep(1); }
      }
      if (two != 0) { PostThreadMessageW(two, 0x12, IntPtr.Zero, IntPtr.Zero); two = 0; }
      Thread.Sleep(300); o.Add(Say(what, n)); o.Add(Missed(first, id, under)); o.Add(Alone(first, id));
    }
    PostThreadMessageW(tid, 0x12, IntPtr.Zero, IntPtr.Zero); t.Join(1000); return o;
  }
}
'@
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null; Start-Sleep 1 } catch { }
$data = "$env:LOCALAPPDATA\Noon"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
[F]::Exe = (Resolve-Path $Exe).Path
$plain = [F]::Run($false, 'nothing else runs'); $plain; [F]::Run($false, 'nothing else runs, once more')
$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
foreach ($k in $k, "$k\NonPackaged") { New-Item $k -Force -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty $k Value 'Allow' }
New-Item -ItemType Directory -Force $data | Out-Null
# The shortcut opens the first page, or the search when there is one: that also takes the keyboard and looks for the programs.
$with = foreach ($s in @('off', 'Noon at rest|the island opens and closes|Noon at rest again'), @('on', 'the search opens and closes|the notes open and close|only a second Noon starts and ends')) {
  Set-Content "$data\settings.txt" "motion $Motion`nwidgets on`nsearch $($s[0])"
  $run = Start-Process $Exe -ArgumentList '--for', '60' -PassThru; Start-Sleep 8; [F]::Run($true, $s[1]); Stop-Process -Id $run.Id -ErrorAction SilentlyContinue; Start-Sleep 2
}
$with; $two = [F]::Run($false, 'the keyboard moves between two other windows'); $two; [F]::Run($false, 'after Noon ended'); Remove-Item $data -Recurse -Force
# One in a hundred moves may wait this long, in millionths of a second, more than without Noon.
function Slow($lines) { ($lines | Select-String '1% above ([\d,.]+)' | ForEach-Object { [double]($_.Matches[0].Groups[1].Value -replace '[,.]', '') } | Measure-Object -Maximum).Maximum }
$a = Slow $plain; $b = Slow @($with | Where-Object { $_ -notmatch 'second' }); $c = Slow @($with | Where-Object { $_ -notmatch 'search|notes|second' }); "One move in a hundred waits: $a without Noon, $c with it, $b while the search or the notes open, $(Slow $two) while other programs do the same without Noon (millionths of a second)"
if ($null -eq $b -or $b -gt $a + 12000) { 'FAILED: the mouse waits for Noon'; exit 1 } else { 'All good.' }
