# Installs, runs and removes the program on a real Windows and keeps pictures and the report.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"

$card = Start-Process $Exe -PassThru; Start-Sleep 4; Shot '1-card'; if (!$card.HasExited) { $card.Kill() }
$p = Start-Process $Exe '--install', '--quiet' -PassThru -Wait
if ($p.ExitCode -ne 0 -or !(Test-Path $noon)) { $bad += 'install' }
if (!(Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Noon.lnk")) { $bad += 'Start menu' }
if (!(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').Noon) { $bad += 'start with Windows' }

function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/rest.txt" -Append }
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 7; Shot '2-desktop'
Note 'Resting, never opened' (Mem $run.Id)
# Opening and closing a few times, without pictures in between: they would slow the screen down.
$cpu = (Get-Process -Id $run.Id).CPU
foreach ($i in 1..5) { Point $mid 1; Start-Sleep -Milliseconds 1500; Point $mid 600; Start-Sleep -Milliseconds 1300 }
Note 'Processor for one opening and closing' ('{0:N0} ms' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 5 * 1000))
Point $mid 1; Start-Sleep -Milliseconds 350; Shot '3-coming'; Start-Sleep 2; Shot '3-open'
if (!(Dark ($mid - 250) 12)) { $bad += 'the notch did not open under the mouse' }
Note 'Open' (Mem $run.Id)
Point $mid 600; Start-Sleep 2; Shot '3-closed'
if (Dark ($mid - 250) 12) { $bad += 'the notch did not leave with the mouse' }
Start-Sleep 14; Note 'Resting, opened once' (Mem $run.Id)
# The lamps of the keyboard, and its language.
foreach ($k in @(0x14, 'caps'), @(0x90, 'num')) {
  Keys $k[0]; Alert $k[1]; Keys $k[0]; Start-Sleep 4
}
# A second start opens the settings of the one that runs.
$pad = Start-Process notepad -PassThru; Start-Sleep 3; Shot '3-beside'
if (!(Dark $mid 1)) { $bad += 'the line is gone beside an ordinary window' }
[U]::PostMessage([U]::GetForegroundWindow(), 0x50, 0, [U]::LoadKeyboardLayout('0000040d', 0)) | Out-Null; Alert 'language'
$pad.Kill(); Start-Sleep 1
Start-Process $noon; Start-Sleep 3; Shot '4-settings'
if (!(Dark $mid 1)) { $bad += 'the line is gone while the settings are open' }
Page 'island'; Shot '4-island'
# Turning an alert off and on shows it on the island.
Page 'alerts'; Pref 75 256; Pref 75 256; Shot '4-alerts'
if (!(Dark $mid 6)) { $bad += 'turning an alert on did not show it' }
Start-Sleep 3
Page 'pages'; Shot '4-pages'; Page 'day'; Shot '4-day'; Page 'messages'; Shot '4-messages'; Page 'shots'; Shot '4-shots'
Page 'desktop'; Pref 75 200; Start-Sleep 2; Shot '4-own'; Pref 440 200; Start-Sleep 2; Shot '4-ours'
Page 'widgets'; Shot '4-widgets'; Page 'game'; Shot '4-game'; Page 'about'; Shot '4-about'
Note 'Settings open' (Mem $run.Id)
# As large as the screen, with every page at once.
Keys 0x7A; Start-Sleep 2; Shot '4-large'; Note 'Settings, as large as the screen' (Mem $run.Id)
if (!(Wide 'NoonSettings')) { $bad += 'the settings did not get large' }
Keys 0x7A; Start-Sleep 1
if (Wide 'NoonSettings') { $bad += 'the settings did not get small again' }
$w = [U]::FindWindow('NoonSettings', 'Noon'); Point ($mid - 331) ([int]([U]::GetSystemMetrics(1) / 2 - 242)); Start-Sleep -Milliseconds 300
$t = [Diagnostics.Stopwatch]::StartNew(); Click; while ([U]::IsWindowVisible($w) -and $t.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 5 }
Note 'Settings close in' "$($t.ElapsedMilliseconds) ms"
Start-Sleep 1; Shot '4-closed'
# The background editor: a photo that has to be fetched, moving the clock by hand, a surprise, and what stays on the desktop.
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 272 231; Start-Sleep 2; Shot '7-backgrounds'
if ([U]::FindWindow('NoonBackgrounds', 'Noon') -eq [IntPtr]::Zero) { $bad += 'the background editor did not open' }
Note 'Backgrounds open' (Mem $run.Id)
Easel 540 585; Click; $t = [Diagnostics.Stopwatch]::StartNew()
# Save can be pressed as soon as the photo is there. Until then, and without it, the desktop stays.
Start-Sleep -Milliseconds 1200; if (Select-String '^picture dolomites$' "$data\settings.txt" -Quiet) { $bad += 'a background went to the desktop without saving' }
Easel 267 34; while (!(Select-String '^picture dolomites$' "$data\settings.txt" -Quiet) -and $t.ElapsedMilliseconds -lt 20000) { Click; Start-Sleep -Milliseconds 700 }
if (!(Chosen 'dolomites')) { $bad += 'a background did not arrive' }
Note 'A background from the internet, saved in' ('{0:N1} s' -f ($t.ElapsedMilliseconds / 1000 - 2)); Shot '7-fetched'
if (Wide 'NoonBackgrounds') { $bad += 'pressing save again made the window large' }
$cpu = (Get-Process -Id $run.Id).CPU
Easel 766 260; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($i in 0..60) { Easel2 (766 + $i) (260 + $i / 2) }; Shot '7-moving'; [U]::mouse_event(4, 0, 0, 0, 0)
Note 'Processor for a second of moving the clock' ('{0:N0} ms' -f (((Get-Process -Id $run.Id).CPU - $cpu) * 1000))
Start-Sleep 3; Shot '7-moved'
Easel 280 601; Click; Start-Sleep 4; Shot '7-surprise'; Note 'Backgrounds, after some use' (Mem $run.Id)
Easel 267 34; Click; Start-Sleep 2; $kept = Get-Content "$data\desks\dolomites.txt" -Raw
# The other two ways to look at them, then all three as large as the screen.
Easel 152 34; Click; Start-Sleep 1; Shot '7-middle'; Easel 117 34; Click; Start-Sleep 1; Shot '7-large'
Easel 67 34; Click; Start-Sleep 2; Shot '8-middle'; Note 'Backgrounds, as large as the screen' (Mem $run.Id)
if (!(Wide 'NoonBackgrounds')) { $bad += 'the background editor did not get large' }
Large 186 34; Shot '8-small'; Note 'The same, all in small' (Mem $run.Id)
Large 118 34; Shot '8-large'; Note 'The same, in large' (Mem $run.Id)
Point 900 600; Start-Sleep -Milliseconds 300; [U]::mouse_event(0x800, 0, 0, [uint32]4294966336, 0); Start-Sleep 1; Shot '8-scrolled'
Large 152 34; Keys 0x7A; Start-Sleep 2
if (Wide 'NoonBackgrounds') { $bad += 'the background editor did not get small again' }
# Leaving with work that was not saved asks, and "do not save" leaves the desktop as it was.
Easel 186 34; Click; Start-Sleep 1; Easel 280 601; Click; Start-Sleep 2; Easel 34 34; Click; Start-Sleep 1; Shot '7-asks'
if ([U]::FindWindow('NoonBackgrounds', 'Noon') -eq [IntPtr]::Zero) { $bad += 'the background editor closed without asking' }
Easel 602 382; Click; Start-Sleep 2; Shot '7-desktop'
if ((Get-Content "$data\desks\dolomites.txt" -Raw) -ne $kept) { $bad += 'it saved although it was told not to' }
if ([U]::FindWindow('NoonBackgrounds', 'Noon') -ne [IntPtr]::Zero) { $bad += 'the background editor did not close' }
Note 'Most at any time' ('{0:N1} MB' -f ((Get-Process -Id $run.Id).PeakPagedMemorySize64 / 1MB))
Keys 0x11, 0x12, 0x45; Start-Sleep 3; Shot '5-edit'; Keys 0x25; Start-Sleep 1; Keys 0x1B; Start-Sleep 1; Shot '5-asks'; Keys 0x0D; Start-Sleep 2; Shot '5-after'
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
# Long enough for it to let everything go.
Start-Sleep 15
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 5
Note 'Resting again' (Mem $run.Id)
Note 'Processor at rest' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 5 * 100))
Start-Sleep 5
if (!(Select-String 'Desktop layer: Still' "$data\report.txt" -Quiet)) { $bad += 'the light desktop layer does not show' }
# Once more with the picture that follows the mouse.
function Leave { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $script:bad += 'it did not close' } }
Leave; foreach ($f in 'report', 'log') { Copy-Item "$data\$f.txt" "$Out/still-$f.txt"; "--- $f"; Get-Content "$data\$f.txt" }
(Get-Content "$data\settings.txt") -replace 'motion off', 'motion on' | Set-Content "$data\settings.txt"
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 9; Shot '6-moving'
Note 'Resting, picture follows the mouse' (Mem $run.Id)
Leave

$p = Start-Process $noon '--uninstall', '--quiet' -PassThru -Wait
if (Test-Path "$env:LOCALAPPDATA\Programs\Noon") { $bad += 'removal left files' }
if ((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').Noon) { $bad += 'removal left the start entry' }
foreach ($f in 'report.txt', 'log.txt') { if (Test-Path "$data\$f") { Copy-Item "$data\$f" $Out; "--- $f"; Get-Content "$data\$f" } }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
