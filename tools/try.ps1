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
Note 'Open' (Mem $run.Id); Start-Sleep 2; Note 'Open, once still' (Mem $run.Id)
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
Page 'island'; Spot 275 250; Start-Sleep 1; Shot '4-island'; Spot 275 74; Start-Sleep 1; Shot '4-island-open'; $r = Frame; if (!(Dark ($r.l + 283) ($r.t + 229))) { $bad += 'the island in the settings did not open when it was pointed at' }; Note 'Settings open, with the picture of the island' (Mem $run.Id); Start-Sleep 2; Note 'The same, once still' (Mem $run.Id)
# Turning an alert off and on shows it on the island.
Page 'alerts'; Pref 75 256; Pref 75 256; Shot '4-alerts'
if (!(Dark $mid 6)) { $bad += 'turning an alert on did not show it' }
Start-Sleep 3
Page 'pages'; Shot '4-pages'; Page 'day'; Shot '4-day'; Page 'todo'; Shot '4-todo'; Page 'messages'; Shot '4-messages'; Page 'shots'; Shot '4-shots'
foreach ($n in 'general', 'music', 'files', 'tools', 'notes', 'search', 'used', 'tally') { Page $n; Shot "4-$n" }; Note 'Settings open, after the pictures of all pages' (Mem $run.Id); Start-Sleep 2; Note 'The same, once still' (Mem $run.Id); $c = [U]::Busy($run, 4); Note 'Processor with the settings open' ('{0:N2}% of one core' -f $c); if ($c -gt 3) { $bad += "the settings take $c% while nobody does anything" }
# Only backgrounds: Windows' own first, the place for a new one, then ours. One press puts it on the desktop.
Page 'desktop'; Pref 445 162; Start-Sleep 2; Shot '4-own'; if (!(Chosen 'own')) { $bad += 'one press did not choose the picture of Windows' }
Pref 105 162; Start-Sleep 2; Shot '4-ours'; if (!(Chosen 'dawn')) { $bad += 'one press did not choose a background' }
Page 'widgets'; Shot '4-widgets'; Page 'game'; Shot '4-game'; Page 'about'; Shot '4-about'
Note 'Settings open' (Mem $run.Id)
Start-Sleep 2; Note 'The same, once still' (Mem $run.Id);
# As large as the screen.
Page 'desktop'; Keys 0x7A; Start-Sleep 2; Shot '4-large'; Note 'Settings, as large as the screen' (Mem $run.Id)
Point 700 700; foreach ($i in 0..24) { [U]::mouse_event(0x800, 0, 0, [uint32]4294967056, 0); Start-Sleep -Milliseconds 60 }; Start-Sleep 1; Shot '4-last'; Note 'Settings, after all backgrounds went by' (Mem $run.Id)
if (!(Wide 'NoonSettings')) { $bad += 'the settings did not get large' }
Keys 0x7A; Start-Sleep 1
if (Wide 'NoonSettings') { $bad += 'the settings did not get small again' }
$w = [U]::FindWindow('NoonSettings', 'Noon'); Spot 34 34; Start-Sleep -Milliseconds 300
$t = [Diagnostics.Stopwatch]::StartNew(); Click; while ([U]::IsWindowVisible($w) -and $t.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 5 }
Note 'Settings close in' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge 4000) { $bad += 'the X did not close the settings' }
Start-Sleep 1; Shot '4-closed'
# The background editor: a photo that has to be fetched, moving the clock by hand, a surprise, and always back to the settings.
function Open($class) { [U]::IsWindowVisible([U]::FindWindow($class, 'Noon')) }
function Back($what) { Start-Sleep -Milliseconds 1500; if ((Open 'NoonBackgrounds') -or !(Open 'NoonSettings')) { $script:bad += "$what did not lead back to the settings" } }
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 48 140; Start-Sleep 2; Shot '7-editor'
if (!(Open 'NoonBackgrounds')) { $bad += 'the background editor did not open' }
if (Open 'NoonSettings') { $bad += 'the settings stayed behind the background editor' }
if (!(Wide 'NoonBackgrounds')) { $bad += 'the background editor is not as large as the screen' }
Note 'Background editor open' (Mem $run.Id); Start-Sleep 2; Note 'Background editor, once still' (Mem $run.Id)
# The small pictures stand nine in a row, however many there are: 6 is the winter cliff.
function Small($i) { Point ([int](1832 - 137.5 * ($i % 9))) (808 + 82 * [math]::Floor($i / 9)); Start-Sleep -Milliseconds 200; Click }
Small 6; $t = [Diagnostics.Stopwatch]::StartNew()
# Save can be pressed as soon as the photo is there. Until then, and without it, the desktop stays.
Start-Sleep -Milliseconds 1200; if (Select-String '^picture dolomites$' "$data\settings.txt" -Quiet) { $bad += 'a background went to the desktop without saving' }
Point 73 34; while (!(Select-String '^picture dolomites$' "$data\settings.txt" -Quiet) -and $t.ElapsedMilliseconds -lt 20000) { Click; Start-Sleep -Milliseconds 700 }
if (!(Chosen 'dolomites')) { $bad += 'a background did not arrive' }
Note 'A background from the internet, saved in' ('{0:N1} s' -f ($t.ElapsedMilliseconds / 1000 - 2)); Back 'Save'; Shot '7-fetched'
# The pencil on the one that is on the desktop. Everything on the picture can be dragged.
Pref 388 340; Start-Sleep 2; $cpu = (Get-Process -Id $run.Id).CPU
Point 1120 300; Start-Sleep -Milliseconds 300; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($i in 0..60) { Point (1120 + $i) (300 + $i * 2); Start-Sleep -Milliseconds 16 }; Shot '7-moving'; [U]::mouse_event(4, 0, 0, 0, 0)
Note 'Processor for a second of moving the clock' ('{0:N0} ms' -f (((Get-Process -Id $run.Id).CPU - $cpu) * 1000))
Start-Sleep 1; Shot '7-moved'; Large 73 34; Back 'Save, the second time'; if (!(Chosen 'dolomites')) { $bad += 'the pencil opened another background' }; $kept = Get-Content "$data\desks\dolomites.txt" -Raw
if ($kept -notmatch '(?m)^clock \S+ \S+ \S+ \S+ \S+ 0\.') { $bad += 'the clock is not where it was dragged' }
# Leaving with work that was not saved asks, and "do not save" leaves the desktop as it was.
Pref 388 340; Start-Sleep 2; Large 583 977; Start-Sleep 1; Shot '7-surprise'; Note 'Background editor, after some use' (Mem $run.Id); Large 1850 34; Shot '7-asks'
if (!(Open 'NoonBackgrounds')) { $bad += 'the background editor closed without asking' }
Large 960 564; Back 'Do not save'; Shot '7-desktop'
if ((Get-Content "$data\desks\dolomites.txt" -Raw) -ne $kept) { $bad += 'it saved although it was told not to' }
Keys 0x1B; Start-Sleep 1; if (Open 'NoonSettings') { $bad += 'the settings did not close' }
Note 'Most at any time' ('{0:N1} MB' -f ((Get-Process -Id $run.Id).PeakPagedMemorySize64 / 1MB))
# The keys open it too: an arrow moves the clock, Esc asks, Enter saves.
Keys 0x11, 0x12, 0x45; Start-Sleep 3; Shot '5-edit'; Keys 0x25; Start-Sleep 1; Keys 0x1B; Start-Sleep 1; Shot '5-asks'; Keys 0x0D; Back 'Enter'; Shot '5-after'; Keys 0x1B; Start-Sleep 1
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
