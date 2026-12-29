# The settings as a window of Windows: held by the top, large by two presses, at the side of the screen, away and back, wider by an edge. And how soon they answer to a press.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$tall = $false
$Out = (Resolve-Path $Out).Path; $env:NOON_TIMES = '1'
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/prefs.txt" -Append }
$names = 'general', 'presets', 'island', 'pages', 'day', 'todo', 'music', 'alerts', 'messages', 'shots', 'files', 'tools', 'notes', 'search', 'used', 'tally', 'desktop', 'widgets', 'idle', 'game', 'about'
# What the log says about the presses since the last time.
$script:read = 0
function Heard($where) {
  Start-Sleep -Milliseconds 600
  $l = @(Select-String '^.*press: (.+), seen after (\d+) ms, then still for (\d+) ms' "$data\log.txt")
  foreach ($m in $l | Select-Object -Skip $script:read) { $g = $m.Matches[0].Groups; $script:all += [pscustomobject]@{ Where = $where; What = $g[1].Value; Seen = [int]$g[2].Value; Still = [int]$g[3].Value } }
  $script:read = $l.Count
}
$script:all = @()
[U]::Animations($true)
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 6
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Z { [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r); }
'@
Start-Process $noon; Start-Sleep 3
$win = [U]::FindWindow('NoonSettings', 'Noon')
function Box { $r = New-Object U+R; [U]::GetWindowRect($win, [ref]$r) | Out-Null; $r }
function Say2($r) { "$($r.l) $($r.t) $($r.r) $($r.b)" }
# Holds something and pulls it there, step by step.
function Pull($x, $y, $tx, $ty, [scriptblock]$held) {
  Point $x $y; Start-Sleep -Milliseconds 300; [U]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 120
  foreach ($i in 1..15) { [U]::mouse_event(0x8001, [int][Math]::Ceiling(($x + ($tx - $x) * $i / 15) * 65536 / [U]::GetSystemMetrics(0)), [int][Math]::Ceiling(($y + ($ty - $y) * $i / 15) * 65536 / [U]::GetSystemMetrics(1)), 0, 0); Start-Sleep -Milliseconds 25 }
  if ($held) { & $held }; Start-Sleep -Milliseconds 200; [U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 700
}
$w = [U]::GetSystemMetrics(0); $h = [U]::GetSystemMetrics(1)
$a = Box; Note 'The window' (Say2 $a); Shot 'prefs-window'
# By its top, and it is where the mouse went. Meanwhile all the rest goes on.
$top = [int]($a.t + 40); Pull ($mid - 60) $top ($mid - 260) ($top + 90) { Shot 'prefs-held' }
$b = Box; Note 'After pulling it by the top' (Say2 $b); if ([Math]::Abs($a.l - 200 - $b.l) -gt 4 -or [Math]::Abs($a.t + 90 - $b.t) -gt 4) { $bad += 'the top does not hold the window' }
# Two presses there: large, and back to where it was.
Point ($mid - 260) ($top + 90); Start-Sleep 1; Click; Start-Sleep -Milliseconds 60; Click; Start-Sleep 1; Shot 'prefs-double'; if (![Z]::IsZoomed($win) -or !(Wide 'NoonSettings')) { $bad += 'two presses on the top did not make it large' }
if (!(Select-String '^large on$' "$data\settings.txt" -Quiet -ErrorAction SilentlyContinue)) { $bad += 'that it is large is not kept' }
Point ($mid - 260) 60; Start-Sleep 1; Click; Start-Sleep -Milliseconds 60; Click; Start-Sleep 1; $c = Box; if ([Z]::IsZoomed($win) -or (Say2 $c) -ne (Say2 $b)) { $bad += "two presses more did not bring it back: $(Say2 $c)" }
# Large, and pulled down by its top: small again, under the mouse.
Point ($mid - 260) ($top + 90); Start-Sleep 1; Click; Start-Sleep -Milliseconds 60; Click; Start-Sleep 1; Pull $mid 50 ($mid - 100) 330; $c = Box; Note 'Pulled out of large' (Say2 $c); if ([Z]::IsZoomed($win) -or ($c.r - $c.l) -ne ($a.r - $a.l) -or $c.l -gt $mid - 100 -or $c.r -lt $mid - 100) { $bad += 'pulling it down from large did not work' }
# To the left side of the screen, as Windows does it.
Keys 0x5B, 0x25; Start-Sleep 2; $c = Box; Note 'At the left side' (Say2 $c); Shot 'prefs-side'; Keys 0x1B; Start-Sleep 1; if (![U]::IsWindowVisible($win)) { Start-Process $noon; Start-Sleep 2; $win = [U]::FindWindow('NoonSettings', 'Noon') } elseif ([Math]::Abs(($c.r - $c.l) - $w / 2) -gt 40) { $bad += 'it does not go to the side' }
Keys 0x1B; Start-Sleep 1; Start-Process $noon; Start-Sleep 2; $win = [U]::FindWindow('NoonSettings', 'Noon'); $a = Box
# Wider by its right edge, and by the lower one.
Pull ($a.r - 5) ($a.t + 300) ($a.r + 295) ($a.t + 300); $b = Box; Note 'Wider' (Say2 $b); if ([Math]::Abs($b.r - $a.r - 300) -gt 6) { $bad += 'its edge does not make it wider' }
Pull ($a.l + 300) ($b.b - 4) ($a.l + 300) ($b.b + 96); Shot 'prefs-wider'; $b = Box; if ($b.b -le $a.b + 60) { $bad += 'its edge does not make it higher' }
# Over the button for large: the ways of Windows to lay out windows.
Point ($a.l + 8 + 18 + 34 + 16) ($a.t + 34); Start-Sleep 2; Shot 'prefs-layouts'
# Away by its button, and back.
Point ($a.l + 8 + 18 + 68 + 16) ($a.t + 34); Start-Sleep -Milliseconds 500; Click; Start-Sleep 1; if (![Z]::IsIconic($win)) { $bad += 'the button did not put it away' }; Start-Sleep 4; Note 'Put away' (Mem $run.Id); Start-Process $noon; Start-Sleep 2; if ([Z]::IsIconic($win)) { $bad += 'it did not come back' }; Shot 'prefs-back'
Keys 0x1B; Start-Sleep 1; Start-Process $noon; Start-Sleep 2
foreach ($n in $names) { Page $n }; Heard 'small'; Shot 'prefs-small'
# A page of the island comes and goes, and with it the island itself.
Page 'tools'; Pref 60 100; Pref 60 100; Heard 'small, a page of the island'
Page 'alerts'; Pref 300 130; Pref 300 130; Heard 'small, an alert'
Page 'desktop'; Pref 270 341; Start-Sleep 5; Heard 'small, a background'; Shot 'prefs-desk'
# The picture of the island over the lines: a press on it changes what it shows, and a sign is dragged to another place.
Page 'music'; Press 350 150; Shot 'prefs-cassette'; if (!(Select-String '^music-look cassette$' "$data\settings.txt" -Quiet)) { $bad += 'a press on the picture did not change the player' }; Press 350 150
# A few times more: nothing else moves then, so a window that waits for its next look around would be found out.
foreach ($i in 1..6) { Press 350 150 }
Page 'pages'; $was = Select-String '^pages ' "$data\settings.txt"; Press 399 86; if ("$(Select-String '^pages ' "$data\settings.txt")" -eq "$was") { $bad += 'a press on a sign did not put its page away' }; Press 399 86
$r = Frame; Pull ($r.l + 8 + 449) ($r.t + 86) ($r.l + 8 + 335) ($r.t + 86) { Shot 'prefs-sign' }; $now = "$((Select-String '^pages ' "$data\settings.txt").Line)"; Note 'The order after dragging a sign' $now; if ($now -match '^pages home music') { $bad += 'a sign could not be dragged' }; Shot 'prefs-order'
Heard 'small, on the picture'
# Nobody touches it for a while: it takes next to nothing, and still answers at once.
Page 'general'; Note 'Settings open' (Mem $run.Id); Start-Sleep 23; Note 'Nobody touches them' (Mem $run.Id); Page 'music'; Press 350 150; Press 350 150; Page 'general'; Heard 'small, after a rest'; Note 'Touched again' (Mem $run.Id)
Page 'desktop'
# The pencil: the editor, and back.
Pref 215 278; Start-Sleep 2; Heard 'small, the editor'; Shot 'prefs-editor'; if (!(Wide 'NoonBackgrounds')) { $bad += 'the pencil opened no editor' }; Keys 0x1B; Start-Sleep 2
if (![U]::IsWindowVisible([U]::FindWindow('NoonSettings', 'Noon'))) { $bad += 'the way back from the editor closed the settings' }
Keys 0x7A; Start-Sleep 2; Shot 'prefs-large'; if (!(Wide 'NoonSettings')) { $bad += 'F11 did not make it large' }
# The large one: its list is spread over the height of the screen.
$h = [U]::GetSystemMetrics(1)
foreach ($k in 1..20) { Keys 0x28; Start-Sleep -Milliseconds 700 }; Shot 'prefs-large-2'
Keys 0x7A; Start-Sleep 1; Keys 0x1B; Start-Sleep 1
$all | Sort-Object { -[Math]::Max($_.Seen, $_.Still) } | Format-Table -AutoSize | Out-String -Width 160 | Tee-Object "$Out/prefs.txt" -Append
Note 'Presses' $all.Count
if ($all.Count -lt 24) { $bad += "only $($all.Count) presses were heard" }
foreach ($p in $all) { if ($p.Seen -gt 150) { $bad += "$($p.What) ($($p.Where)) was seen after $($p.Seen) ms" }; if ($p.Still -gt 200) { $bad += "$($p.What) ($($p.Where)) stood still for $($p.Still) ms" } }
Copy-Item "$data\log.txt" "$Out/prefs-log.txt"; Get-Content "$data\log.txt" | Select-Object -Last 60
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
