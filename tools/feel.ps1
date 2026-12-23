# How long a window that lies in the desktop waits for its mouse while a version of Noon is busy: feel.ps1 LABEL EXE
param([string]$Label, [string]$Exe, [string]$Motion = 'off')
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
  static long[] at = new long[100000]; static List<double> wait = new List<double>(); static Proc keep;
  static IntPtr On(IntPtr h, uint m, IntPtr w, IntPtr l) { if (m == 0x200) { int i = (int)GetMessageExtraInfo(); if (i > 0 && i < at.Length) lock (wait) wait.Add((Stopwatch.GetTimestamp() - at[i]) * 1e6 / Stopwatch.Frequency); return IntPtr.Zero; } return DefWindowProcW(h, m, w, l); }
  static void Key(byte k, bool up) { keybd_event(k, 0, up ? 2u : 0u, IntPtr.Zero); }
  static string Say(string what, int sent) { lock (wait) { wait.Sort(); int n = wait.Count; int late = 0; foreach (double d in wait) if (d > 8000) late++; string s = n == 0 ? "nothing arrived" : string.Format("{0} of {1} arrived; waited mid {2:N0}  1% above {3:N0}  worst {4:N0} us; over 8 ms: {5}", n, sent, wait[n / 2], wait[n * 99 / 100], wait[n - 1], late); wait.Clear(); return what + ": " + s; } }
  public static List<string> Run(bool noon) {
    var o = new List<string>(); uint tid = 0; int err = 0; var ok = new ManualResetEvent(false);
    SetCursorPos(960, 760); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); Thread.Sleep(500);
    var t = new Thread(() => {
      keep = On; var c = new WC(); c.proc = keep; c.name = "FeelTest"; c.back = (IntPtr)6; RegisterClassW(ref c); tid = GetCurrentThreadId();
      IntPtr h = CreateWindowExW(0x08000000, "FeelTest", "", 0x50000000, 700, 640, 500, 200, FindWindow("Progman", null), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); err = h == IntPtr.Zero ? Marshal.GetLastWin32Error() : 0;
      SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x53); ok.Set();
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
    }); t.IsBackground = true; t.Start(); ok.WaitOne(); if (err != 0) { o.Add("no window: " + err); return o; } Thread.Sleep(600);
    int id = 1, sw = GetSystemMetrics(0), sh = GetSystemMetrics(1); var one = new IN[1];
    foreach (string what in noon ? new[] { "Noon at rest", "the island opens and closes", "Noon at rest again" } : new[] { "nothing else runs" }) {
      var k = Stopwatch.StartNew(); int n = 0, keys = 0;
      while (k.Elapsed.TotalSeconds < 5) {
        if (what[0] == 't' && k.Elapsed.TotalMilliseconds > keys * 450) { keys++; Key(0x11, false); Key(0x12, false); Key(0x20, false); Key(0x20, true); Key(0x12, true); Key(0x11, true); }
        int x = 760 + (int)(180 * (1 + Math.Sin(n * 0.05))), y = 700 + n % 60;
        one[0].flags = 0x8001; one[0].dx = (int)Math.Ceiling(x * 65536.0 / sw); one[0].dy = (int)Math.Ceiling(y * 65536.0 / sh); one[0].extra = (IntPtr)id;
        at[id] = Stopwatch.GetTimestamp(); SendInput(1, one, 40); id++; n++;
        while (k.Elapsed.TotalMilliseconds < n * 4) { if (k.Elapsed.TotalMilliseconds < n * 4 - 2) Thread.Sleep(1); }
      }
      Thread.Sleep(300); o.Add(Say(what, n));
    }
    PostThreadMessageW(tid, 0x12, IntPtr.Zero, IntPtr.Zero); t.Join(1000); return o;
  }
}
'@
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null; Start-Sleep 1 } catch { }
$data = "$env:LOCALAPPDATA\Noon"; $run = $null
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
if ($Exe) { New-Item -ItemType Directory -Force $data | Out-Null; Set-Content "$data\settings.txt" "motion $Motion"; $run = Start-Process $Exe -ArgumentList '--for', '60' -PassThru; Start-Sleep 8 }
[F]::Run([bool]$run) | ForEach-Object { "$Label | $_" }
if ($run) { Get-Content "$data\log.txt" -Tail 8 | ForEach-Object { "$Label | log: $_" }; Stop-Process -Id $run.Id -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-Item $data -Recurse -Force }
