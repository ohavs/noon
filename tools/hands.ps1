# Eyes and hands for the checks on a real Windows. Dot-source it with $Out already set.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 2 } catch { "The screen stays as it is: $_" }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class U {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern bool SystemParametersInfo(uint a, uint n, IntPtr v, uint f);
  // The animations of Windows: off on such a machine, on with nearly everybody.
  public static void Animations(bool on) { SystemParametersInfo(0x1043, 0, (IntPtr)(on ? 1 : 0), 0); }
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  // What a window is: its kind, its title, how it is made.
  public static string What(IntPtr h) { var c = new System.Text.StringBuilder(200); var t = new System.Text.StringBuilder(200); GetClassName(h, c, 200); GetWindowText(h, t, 200); return c + " '" + t + "' " + GetWindowLong(h, -20).ToString("x") + " " + h; }
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayout(string id, uint f);
  [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr p, out ulong c);
  [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr t, out ulong c);
  [DllImport("kernel32.dll")] static extern IntPtr GetCurrentThread();
  static double each;
  // What a process takes of one core, in per cent, counted in cycles. The times that Windows gives are only samples, 64 in a second: short work between two of them is not seen, or counts too much.
  public static double Busy(System.Diagnostics.Process p, double seconds) {
    ulong a, b; var t = System.Diagnostics.Stopwatch.StartNew();
    for (int i = 0; i < 5 && each == 0 || i > 0 && i < 5; i++) { QueryThreadCycleTime(GetCurrentThread(), out a); t.Restart(); while (t.Elapsed.TotalSeconds < 0.08) { } QueryThreadCycleTime(GetCurrentThread(), out b); each = Math.Max(each, (b - a) / t.Elapsed.TotalSeconds); }
    QueryProcessCycleTime(p.Handle, out a); t.Restart(); System.Threading.Thread.Sleep((int)(seconds * 1000)); QueryProcessCycleTime(p.Handle, out b);
    return (b - a) / t.Elapsed.TotalSeconds / each * 100;
  }
}
'@
# Pictures of one place in a row: how many differ from the one before.
function Changes($x, $y, $w, $h, $n) {
  $i = New-Object System.Drawing.Bitmap $w, $h; $g = [System.Drawing.Graphics]::FromImage($i); $was = ''; $c = -1
  foreach ($k in 1..$n) { $g.CopyFromScreen($x, $y, 0, 0, $i.Size); $m = New-Object IO.MemoryStream; $i.Save($m, [System.Drawing.Imaging.ImageFormat]::Bmp); $s = [Convert]::ToBase64String([Security.Cryptography.MD5]::Create().ComputeHash($m.ToArray())); if ($s -ne $was) { $c++; $was = $s }; Start-Sleep -Milliseconds 23 }
  $g.Dispose(); $i.Dispose(); $c
}
function Shot($name) {
  $w = [U]::GetSystemMetrics(0); $h = [U]::GetSystemMetrics(1)
  $i = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose()
}
function Keys([byte[]]$k) { foreach ($x in $k) { [U]::keybd_event($x, 0, 0, 0) }; [array]::Reverse($k); foreach ($x in $k) { [U]::keybd_event($x, 0, 2, 0) } }
# Writes words with small letters, digits, spaces and dots, one key after the other.
function Say($words) { foreach ($c in $words.ToUpper().ToCharArray()) { Keys ([byte]$(if ($c -eq '.') { 0xBE } else { $c })); Start-Sleep -Milliseconds 25 } }
function Point($x, $y) { [U]::SetCursorPos($x, $y) | Out-Null }
# Private memory in use, as Task Manager counts it, and all private memory including what Windows put aside.
function Mem($id) {
  $w = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id" -ErrorAction SilentlyContinue).WorkingSetPrivate
  $p = Get-Process -Id $id
  '{0:N1} MB (all {1:N1} MB, with shared parts {2:N1} MB)' -f ($w / 1MB), ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB)
}
# The settings, as they are on screen. They are made higher first, so that all lines of a page can be pressed; not with $tall = $false.
$tall = $true
function Frame { $r = New-Object U+R; $h = [U]::FindWindow('NoonSettings', 'Noon'); [U]::GetWindowRect($h, [ref]$r) | Out-Null; if ($tall -and $r.b - $r.t -ne 990) { [U]::MoveWindow($h, $r.l, 40, $r.r - $r.l, 990, $true) | Out-Null; Start-Sleep -Milliseconds 500; [U]::GetWindowRect($h, [ref]$r) | Out-Null }; $r }
# Something in them, by its place in the window: pointed at, and pressed.
function Spot($x, $y) { $r = Frame; Point ([int]($r.l + 8 + $x)) ([int]($r.t + $y)) }
function Press($x, $y) { Spot $x $y; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 900 }
# A line of the page, by its place without the picture of the island over the lines. With -End by its place in a window 656 high, once all is scrolled down.
# How much lower they stand, page by page, is what the program writes into lower.txt beside its own pictures of the settings.
$lower = 224, 0, 224, 224, 278, 294, 294, 190, 174, 184, 294, 280, 294, 294, 260, 286, 0, 292, 0, 162, 0
$script:page = 0
function Pref($x, $y, [switch]$End) { $r = Frame; Press $x $(if ($End) { $y + $r.b - $r.t - 8 - 656 } elseif ($y -gt 66) { $y + $lower[$script:page] } else { $y }) }
# A page of the settings, by its line in the list. The parts of the island stand under it, and only while one of them is open.
function Line($i, $open) { $r = Frame; $k = [Math]::Max(0.7, [Math]::Min(1.25, ($r.b - $r.t - 8 - 129) / 527)); $main = 28.5 * $k; $sub = 23 * $k; if ($open) { Press 640 (78 + 3 * $main + ($i - 3) * $sub + ($sub - 2) / 2) } else { Press 640 (78 + $(if ($i -gt 15) { $i - 13 } else { $i }) * $main + ($main - 3) / 2) } }
function Page($name) {
  $i = [array]::IndexOf(@('general', 'presets', 'island', 'pages', 'day', 'todo', 'music', 'alerts', 'messages', 'shots', 'files', 'tools', 'notes', 'search', 'used', 'tally', 'desktop', 'widgets', 'idle', 'game', 'about'), $name)
  if ($i -ge 3 -and $i -le 15) { Line 2; Line $i $true } else { if ($i -gt 15) { Line 0 }; Line $i }
  $script:page = $i
}
# The background editor is as large as the screen.
function Large($x, $y) { Point $x $y; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 1500 }
function Wide($class) { $r = New-Object U+R; [U]::GetWindowRect([U]::FindWindow($class, 'Noon'), [ref]$r) | Out-Null; ($r.r - $r.l) -ge [U]::GetSystemMetrics(0) - 4 }
# Waits for a line in the settings file.
function Chosen($id) { $t = [Diagnostics.Stopwatch]::StartNew(); while (!(Select-String "^picture $id`$" "$data\settings.txt" -Quiet) -and $t.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 100 }; Start-Sleep 2; $t.ElapsedMilliseconds -lt 20000 }
# Whether the screen is almost black there.
function Dark($x, $y) {
  $i = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x, $y, 0, 0, $i.Size)
  $c = $i.GetPixel(0, 0); $g.Dispose(); $i.Dispose(); ($c.R + $c.G + $c.B) -lt 120
}
# Waits for something to come down at the top of the screen, and says how long it took.
function Alert($what) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(Dark $mid 6) -and $t.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 20 }
  Note "Alert for $what after" "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge 3000) { $script:bad += "no alert for $what" }
  Start-Sleep -Milliseconds 500; Shot "3-$what"
}
function Click { [U]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 80; [U]::mouse_event(4, 0, 0, 0, 0) }
$mid = [int]([U]::GetSystemMetrics(0) / 2)
$noon = "$env:LOCALAPPDATA\Programs\Noon\Noon.exe"
$data = "$env:LOCALAPPDATA\Noon"
$bad = @()
# The build machine greets with a message about its paging file.
$m = [U]::FindWindow('#32770', 'System Properties'); if ($m -ne [IntPtr]::Zero) { [U]::PostMessage($m, 0x10, 0, 0) | Out-Null }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Point $mid 600
