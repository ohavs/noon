# The calendar, tasks and the weather, on a real Windows: a calendar of this computer, a public one of Google, and the real weather.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/day.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 50 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Hidden($file, $more, $with = 'powershell.exe') {
  # Without a console, and not as a hidden process: Windows would hide its first window too.
  $s = [Diagnostics.ProcessStartInfo]::new($with, "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\$file`" -Out `"$Out`" $more"); $s.CreateNoWindow = $true; $s.UseShellExecute = $false; [Diagnostics.Process]::Start($s)
}
function Typed { try { [IO.File]::ReadAllText("$Out/typed.txt") } catch { '' } }
function Size($f) { if (Test-Path "$data\$f") { (Get-Item "$data\$f").Length } else { 0 } }
function Tasks { @(Get-Content "$data\tasks.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { $_ }) }
function Down10 { foreach ($i in 1..12) { [U]::mouse_event(0x800, 0, 0, [uint32]4294966936, 0); Start-Sleep -Milliseconds 40 }; Start-Sleep 1 }

$starts = [DateTime]::UtcNow.AddSeconds(30); $starts = $starts.AddSeconds(-$starts.Second).AddMinutes(9)
$server = Hidden 'calendar.ps1' "-Starts $($starts.ToString("yyyy-MM-ddTHH:mm:00Z"))" 'pwsh.exe'
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting, nothing connected' (Mem $run.Id)
Await 'The calendar to connect to, after' 30 { Test-Path "$Out/calendar.txt" }
try { Note 'It answers' (Invoke-WebRequest 'https://noon.test:8443/private-try/basic.ics' -TimeoutSec 10).StatusCode } catch { Note 'It answers' "$_"; Get-Content "$Out/calendar.txt" }
Point $mid 1; Start-Sleep 1; Shot 'g-home-empty'; Point $mid 700; Start-Sleep 1

# Connecting: copy the link, press the button.
Start-Process $noon; Start-Sleep 3; Page 'pages'; Shot 'g-pages'; Page 'day'; Shot 'g-day'
[System.Windows.Forms.Clipboard]::SetText('https://noon.test:8443/private-try/basic.ics'); Pref 90 160; Await 'A calendar read after' 15 { (Size 'meetings.bin') -gt 500 }; Start-Sleep 1; Shot 'g-connected'
$was = Size 'meetings.bin'; [System.Windows.Forms.Clipboard]::SetText('https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics'); Pref 90 216; Await 'A calendar of Google read after' 20 { (Size 'meetings.bin') -gt $was + 100 }; Start-Sleep 1; Shot 'g-both'
[System.Windows.Forms.Clipboard]::SetText('no link at all'); Pref 90 272; Start-Sleep 1; Shot 'g-wrong'
foreach ($f in Get-ChildItem $data -File) { $raw = [IO.File]::ReadAllBytes($f.FullName); foreach ($e in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) { if ($e.GetString($raw) -match 'private-try|Design review') { $bad += "the calendar can be read in $($f.Name)" } } }
# The city, by its name.
Page 'todo'; Pref 300 417; Say 'haifa'; Start-Sleep -Milliseconds 400; Keys 0x0D; Start-Sleep 4; Shot 'g-city'; Pref 300 473; Await 'The city chosen after' 5 { (Size 'city.txt') -gt 5 }; Await 'The weather read after' 20 { (Size 'weather.txt') -gt 100 }; Start-Sleep 1; Shot 'g-city-chosen'
# The word before a day of rest is the last line of the calendar's page. Turning it on shows it.
Page 'day'; Point ($mid - 60) 700; Down10; Shot 'g-rests'; Pref 63 578; Shot 'g-eve'; Point $mid 700; Start-Sleep 8; if (!(Select-String '^rest-word on$' "$data\settings.txt" -Quiet)) { $bad += 'the word before Shabbat was not turned on' }
Note 'With the settings open' (Mem $run.Id); Keys 0x1B; Start-Sleep 1

# The pages.
Point $mid 1; Start-Sleep 2; Shot 'g-home'; At ($mid + 168) 25; Start-Sleep 2; Shot 'g-month'; Note 'With the calendar open' (Mem $run.Id)
# The next feast is a press away, and the week is of today again.
At ($mid - 285) 310; Start-Sleep 2; Shot 'g-feast'; At ($mid - 340) 25; Start-Sleep 2; Shot 'g-week'
At ($mid - 352) 25; Start-Sleep 4; if (!(Dark ($mid + 48) 200)) { $bad += 'it closed when the month came back' }; At ($mid + 146) 25; Start-Sleep 2; Shot 'g-weather'; $c = (Get-Process -Id $run.Id).CPU; Start-Sleep 5; Note 'Processor with the weather open' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $c) / 5 * 100))
Point $mid 700; Start-Sleep 1

# A task from anywhere: the shortcut, free words, Enter, and the keyboard goes back.
$mine = "$env:USERPROFILE\Documents\Noon try"; New-Item -ItemType Directory -Force $mine | Out-Null; $board = Hidden 'board.ps1' "-From `"$mine`""
Await 'The board after' 20 { [U]::IsWindowVisible([U]::FindWindow([NullString]::Value, 'Board')) }; Start-Sleep 1
At 520 740; Start-Sleep -Milliseconds 400; Keys 0x11, 0x12, 0x54; Await 'The tasks after the shortcut' 3 { Dark $mid 30 }; Start-Sleep -Milliseconds 700; Shot 'g-new'
Say 'drink water in 2 minutes'; Start-Sleep -Milliseconds 400; Shot 'g-typed'; Keys 0x0D; Await 'The task kept after' 3 { (Tasks).Count -eq 1 }; Start-Sleep -Milliseconds 800; Shot 'g-kept'; Note 'Tasks' ((Tasks) -join ' | ')
Keys 0x1B; Start-Sleep 1; $was = Typed; Keys 0x5A; Start-Sleep -Milliseconds 500; if ((Typed) -eq $was) { $bad += 'the program did not get the keyboard back' }
if ("$(Tasks)" -match 'minutes' -or "$(Tasks)" -notmatch 'drink water') { $bad += "the words were not understood: $(Tasks)" }
Point $mid 700; Await 'The reminder came down after' 150 { Dark $mid 30 }; Start-Sleep 1; Shot 'g-reminder'; Note 'Now' ([DateTime]::Now.ToString('HH:mm:ss'))
At ($mid - 203) 41; Start-Sleep 2; Shot 'g-done'; Note 'Tasks' ((Tasks) -join ' | '); Point $mid 700; Start-Sleep 5; if (Dark $mid 30) { $bad += 'the reminder stayed'; Shot 'g-stayed' }

# Five minutes before the meeting.
$left = ($starts - [DateTime]::UtcNow).TotalSeconds; Note 'Seconds left to the meeting' ([int]$left)
Await 'The meeting came down after' ([Math]::Max(5, $left - 285)) { Dark $mid 30 }; Start-Sleep 1; Shot 'g-meeting'; Note 'Minutes before the meeting' ('{0:N1}' -f ($starts - [DateTime]::UtcNow).TotalMinutes)
At ($mid - 196) 41; Await 'The browser opens the meeting after' 15 { @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'meet\.google\.com/abc-defg-hij' }).Count -gt 0 }
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'meet\.google\.com/abc-defg-hij' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Point $mid 700; Start-Sleep 3

# Long after.
Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 30; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 30 * 100)); Note 'Threads' (Get-Process -Id $run.Id).Threads.Count
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
# A new start without the calendar: what was read before is still shown.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
[U]::Animations($true); $server.Kill(); $run = Start-Process $noon '--startup' -PassThru; Start-Sleep 14; Note 'Resting after a new start' (Mem $run.Id)
Point $mid 1; Start-Sleep 2; Shot 'g-again'
# With the animations of Windows on, as nearly everybody has them, the sky of the weather lives.
At ($mid + 168) 25; Start-Sleep 2; At ($mid + 146) 25; Start-Sleep 3; Shot 'g-living'; $c = (Get-Process -Id $run.Id).CPU; Start-Sleep 5; Note 'Processor with a living sky' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $c) / 5 * 100))
$c = Changes ($mid - 300) 4 600 270 60; Note 'The sky changed in 60 pictures' "$c times"; if ($c -lt 5) { $bad += 'the sky does not live' }
Point $mid 700; Start-Sleep 4; $c = (Get-Process -Id $run.Id).CPU; Start-Sleep 10; Note 'And when the mouse has left' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $c) / 10 * 100)); [U]::Animations($false)
Copy-Item "$data\log.txt" "$Out/day-log.txt"; Get-Content "$data\log.txt"; Get-Content "$Out/calendar.txt"
if (Select-String 'private-try|google.com/calendar' "$data\log.txt" -Quiet) { $bad += 'the link of a calendar is in the log' }
Start-Process $noon '--uninstall', '--quiet' -Wait
foreach ($p in 'meetings.bin', 'weather.txt') { if (Test-Path "$data\$p") { $bad += "$p stayed after uninstalling" } }
Stop-Process -Id $board.Id -ErrorAction SilentlyContinue; Remove-Item "$Out/typed.txt" -ErrorAction SilentlyContinue
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
