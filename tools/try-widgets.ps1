# The widgets on the desktop of a real Windows: shown, pressed, dragged, still there after Win+D and after Explorer started again, gone in game mode.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public class W {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string c, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint how);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  static string Name(IntPtr h) { var s = new StringBuilder(99); GetClassName(h, s, 99); return s.ToString(); }
  // Everyone that shows, from the right to the left: left, top, width, height.
  public static List<int[]> All() {
    var o = new List<int[]>(); IntPtr h = IntPtr.Zero;
    while ((h = FindWindowEx(IntPtr.Zero, h, "NoonWidget", null)) != IntPtr.Zero) { int gone; DwmGetWindowAttribute(h, 14, out gone, 4); R r; GetWindowRect(h, out r); if (IsWindowVisible(h) && gone == 0) o.Add(new[] { r.l, r.t, r.r - r.l, r.b - r.t }); }
    o.Sort((a, b) => (b[0] + b[2]).CompareTo(a[0] + a[2])); return o;
  }
  // What shows between the lowest widget and the desktop, and what lies below the highest one.
  public static string Below() {
    IntPtr h = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "NoonWidget", null); var o = new List<string>();
    while (h != IntPtr.Zero && (h = GetWindow(h, 2)) != IntPtr.Zero) { string n = Name(h); if (n == "Progman" || n == "WorkerW") return "desktop" + string.Join("", o); if (n != "NoonWidget" && IsWindowVisible(h)) o.Add(" " + n); }
    return "no desktop below";
  }
}
'@
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/widgets.txt" -Append }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 30 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Count { [W]::All().Count }
function Where-They($name) { "$name $(([W]::All() | ForEach-Object { $_ -join ',' }) -join ' | ')" | Tee-Object "$Out/widgets.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
function Cpu($what, $seconds) { $a = (Get-Process -Id $run.Id).CPU; Start-Sleep $seconds; Note $what ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $a) / $seconds * 100)) }
function Kept($line) { [bool](Select-String $line "$data\widgets.txt" -Quiet -ErrorAction SilentlyContinue) }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
New-Item -ItemType Directory -Force $data | Out-Null; Set-Content "$data\tasks.txt" "1`t-`t-`t-`tdrink water`n2`t-`t-`t-`tcall the garage" -Encoding utf8NoBOM
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 30; Note 'Resting without them' (Mem $run.Id); if (Count) { $bad += 'they show without being asked' }

# On, from the settings.
Start-Process $noon; Start-Sleep 2; Page 'widgets'; Shot 'w-page'; Pref 63 106; Await 'Shown after' 5 { (Count) -eq 5 }; Start-Sleep 1; Shot 'w-page-on'; Keys 0x1B; Start-Sleep 1; Shot 'w-all'; Where-They 'At first:'
$a = [W]::All(); if ($a.Count -lt 5) { "FAILED: $($bad -join ', ')"; Get-Content "$data\log.txt"; exit 1 }
if ([W]::Below() -ne 'desktop') { $bad += "between them and the desktop: $([W]::Below())" }
$date, $sky, $next, $todo, $song = $a

# A task, and the size.
At ($todo[0] + $todo[2] - 28) ($todo[1] + 52); Await 'A task done after' 3 { @(Get-Content "$data\tasks.txt" | Where-Object { $_ -match "^\d+`t-`t-`t\d+`t" }).Count -eq 1 }; Start-Sleep 1; Shot 'w-task'
At ($next[0] + 75) ($next[1] + 14); Await 'Larger after' 3 { [W]::All()[2][2] -gt 300 }; Start-Sleep 1; Shot 'w-large'; Where-They 'One larger:'
At ([W]::All()[2][0] + 75) ($next[1] + 14); Await 'Small again after' 3 { [W]::All()[2][2] -lt 200 }; Start-Sleep 1

# Dragging one to the corner above, the last bit by the magnet.
$x = $date[0] + 75; $y = $date[1] + 60; $cpu = (Get-Process -Id $run.Id).CPU
Point $x $y; Start-Sleep -Milliseconds 200; [U]::mouse_event(2, 0, 0, 0, 0)
foreach ($i in 1..90) { Point ([int]($x + 5 * $i / 90)) ([int]($y - ($date[1] - 30) * $i / 90)); Start-Sleep -Milliseconds 11 }
Start-Sleep -Milliseconds 200; Shot 'w-drag'; Where-They 'While dragging:'; [U]::mouse_event(4, 0, 0, 0, 0); Note 'Processor for dragging' ('{0:N2} s' -f ((Get-Process -Id $run.Id).CPU - $cpu)); Start-Sleep 1; Shot 'w-dropped'
if (!(Kept '^date on small right 24 top 24')) { $bad += 'the place was not kept' }; Get-Content "$data\widgets.txt" | Add-Content "$Out/widgets.txt"

# The menu: hiding one.
$b = [W]::All() | Where-Object { $_[0] -eq $song[0] }; Point ($song[0] + 40) ($song[1] + 30); [U]::mouse_event(8, 0, 0, 0, 0); [U]::mouse_event(16, 0, 0, 0, 0); Start-Sleep 1; Shot 'w-menu'
Keys 0x28; Keys 0x28; Keys 0x0D; Await 'Hidden after' 3 { (Count) -eq 4 }; if (!(Kept '^music off')) { $bad += 'the hidden one was not kept' }

# What Windows does to a desktop.
Point $mid 500; Start-Sleep 1; Keys 0x5B, 0x44; Start-Sleep 2; Shot 'w-win-d'; if ((Count) -ne 4) { $bad += 'Win+D took them away' }
Keys 0x5B, 0x44; Start-Sleep 1; At $mid 500; Start-Sleep 1; if ((Count) -ne 4 -or [W]::Below() -ne 'desktop') { $bad += "after a click on the desktop: $(Count), $([W]::Below())" }
$film = Start-Process 'notepad.exe' -PassThru; Start-Sleep 3; $h = [U]::GetForegroundWindow(); [U]::MoveWindow($h, 700, 500, 1200, 520, $true) | Out-Null; Start-Sleep 1; Shot 'w-under'; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1

# At rest, and while the mouse goes over them.
Start-Sleep 22; Note 'Resting with four' (Mem $run.Id); Cpu 'Processor at rest' 8; Cpu 'A whole minute at rest, the clock and four widgets with it' 60
$cpu = (Get-Process -Id $run.Id).CPU; foreach ($i in 1..250) { Point ([int](1300 + 280 * [Math]::Sin($i / 9))) ([int]($sky[1] + 40 + $i % 80)); Start-Sleep -Milliseconds 8 }
Note 'Processor while the mouse goes over them' ('{0:N2} s in 4 s' -f ((Get-Process -Id $run.Id).CPU - $cpu)); Point $mid 500

# The timer, running, from the settings on.
Start-Process $noon; Start-Sleep 2; Page 'widgets'; Pref 211 302; Start-Sleep 1; Keys 0x1B; Start-Sleep 1; Where-They 'With the timer:'
$f = [W]::All()[-1]; At ($f[0] + 75) ($f[1] + 121); Start-Sleep 2; Shot 'w-timer'; Start-Sleep 16; Shot 'w-timer-later'; Note 'While the timer runs' (Mem $run.Id); Cpu 'Processor while the timer runs' 6; At ($f[0] + 75) ($f[1] + 121)

# The colour of the wallpaper: Windows' own, another one, and none.
Add-Type 'using System; using System.Runtime.InteropServices; public class P { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d); }'
function Card { $d = [W]::All()[0]; $i = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($d[0] + 12, $d[1] + 75, 0, 0, $i.Size); $c = $i.GetPixel(0, 0); $g.Dispose(); $i.Dispose(); $c }
function Paper($name, $r, $g, $b) {
  $i = New-Object System.Drawing.Bitmap 1920, 1080; $p = [System.Drawing.Graphics]::FromImage($i); $p.Clear([System.Drawing.Color]::FromArgb($r, $g, $b)); $p.Dispose(); $i.Save("$env:TEMP\$name.png"); $i.Dispose()
  [P]::SystemParametersInfo(20, 0, "$env:TEMP\$name.png", 3) | Out-Null
}
Note 'The card on our background' (Card)
Paper 'red' 190 50 40; Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 445 162; Await 'Red after' 10 { $c = Card; $c.R -gt $c.B + 25 -and $c.R -gt $c.G + 25 }; Page 'widgets'; Pref 63 444; Start-Sleep 1; Keys 0x1B; Start-Sleep 1; Note 'The card on red' (Card); Shot 'w-red'
Point $mid 1; Start-Sleep 2; Shot 'w-red-island'; Point $mid 500
Paper 'green' 40 150 60; Await 'Green after' 70 { $c = Card; $c.G -gt $c.R + 15 -and $c.G -gt $c.B + 15 }; Start-Sleep 1; Note 'The card on green' (Card); Shot 'w-green'
Start-Process $noon; Start-Sleep 2; Page 'widgets'; Pref 63 388; Start-Sleep 1; Keys 0x1B; Start-Sleep 1; $c = Card; Note 'The card without colour' $c; if ([Math]::Abs($c.R - $c.G) -gt 20) { $bad += 'the colour stayed' }

# Explorer starts again.
$n = Count; Get-Process explorer | Stop-Process -Force; Start-Sleep 1; if (!(Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Await 'Back with Explorer after' 25 { (Count) -eq $n }; Start-Sleep 2; Shot 'w-explorer'; Where-They 'With the new Explorer:'

# Game mode.
Keys 0x11, 0x12, 0x47; Await 'Gone for the game after' 8 { (Count) -eq 0 }; Start-Sleep 4; $g = (Get-Process Noon).Id; Note 'In game mode' (Mem $g)
Keys 0x11, 0x12, 0x47; Await 'Back after the game' 8 { (Count) -eq $n }; Start-Sleep 1; Shot 'w-back'
$run = Get-Process Noon; Start-Process $noon; Start-Sleep 2; Page 'widgets'; Pref 63 106; Await 'Turned off after' 3 { (Count) -eq 0 }; Keys 0x1B; Start-Sleep 26; Note 'Resting, turned off' (Mem $run.Id)
Start-Process $noon; Start-Sleep 2; Page 'widgets'; Pref 63 106; Await 'Turned on again after' 3 { (Count) -eq $n }; Keys 0x1B
if ($run.HasExited) { $bad += 'it ended by itself' }
Copy-Item "$data\log.txt" "$Out/widgets-log.txt"; Get-Content "$data\log.txt"
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
