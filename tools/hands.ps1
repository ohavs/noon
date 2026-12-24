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
}
'@
function Shot($name) {
  $w = [U]::GetSystemMetrics(0); $h = [U]::GetSystemMetrics(1)
  $i = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose()
}
function Keys([byte[]]$k) { foreach ($x in $k) { [U]::keybd_event($x, 0, 0, 0) }; [array]::Reverse($k); foreach ($x in $k) { [U]::keybd_event($x, 0, 2, 0) } }
function Point($x, $y) { [U]::SetCursorPos($x, $y) | Out-Null }
# Private memory in use, as Task Manager counts it, and all private memory including what Windows put aside.
function Mem($id) {
  $w = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id" -ErrorAction SilentlyContinue).WorkingSetPrivate
  $p = Get-Process -Id $id
  '{0:N1} MB (all {1:N1} MB, with shared parts {2:N1} MB)' -f ($w / 1MB), ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB)
}
# Where something in the settings window is on screen.
function Pref($x, $y) { Point ([int]($mid - 405 + 40 + $x)) ([int]([U]::GetSystemMetrics(1) / 2 - 316 + 40 + $y)); Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 900 }
# A page of the settings, by its line in the list.
function Page($name) { Pref 640 (91.5 + 28 * [array]::IndexOf(@('general', 'island', 'pages', 'day', 'music', 'alerts', 'messages', 'shots', 'files', 'tools', 'search', 'desktop', 'widgets', 'game', 'about'), $name)) }
# The same for the background editor.
function Easel($x, $y) { Point ([int]($mid - 602 + $x)) ([int]([U]::GetSystemMetrics(1) / 2 - 328 + $y)); Start-Sleep -Milliseconds 200 }
function Easel2($x, $y) { Point ([int]($mid - 602 + $x)) ([int]([U]::GetSystemMetrics(1) / 2 - 328 + $y)); Start-Sleep -Milliseconds 16 }
# The enlarged windows lie in the upper left corner of the screen. Their first line, from the corner on: close, smaller, the three sizes, save.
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
