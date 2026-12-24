# Notes, on a real Windows: written from the shortcut, chosen by keys and by the mouse, kept in a file that says nothing, there again after a new start.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/note.txt" -Append }
function Say($words) { foreach ($c in $words.ToUpper().ToCharArray()) { Keys ([byte]$c); Start-Sleep -Milliseconds 25 } }
# The arrows and their neighbours, alone or with others held.
function Go($key, [byte[]]$with = @(), $times = 1) {
  foreach ($k in $with) { [U]::keybd_event($k, 0, 0, 0) }
  foreach ($i in 1..$times) { [U]::keybd_event($key, 0, 1, 0); [U]::keybd_event($key, 0, 3, 0); Start-Sleep -Milliseconds 30 }
  foreach ($k in $with) { [U]::keybd_event($k, 0, 2, 0) }
}
$left, $up, $right, $down, $home1, $end1, $shift, $ctrl, $enter = 0x25, 0x26, 0x27, 0x28, 0x24, 0x23, 0x10, 0x11, 0x0D
function Text { [System.Windows.Forms.Clipboard]::GetText().Replace("`r`n", '/') }
function Whole { Keys $ctrl, 0x41; Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; Text }
function Is($what, $got, $want) { Note $what $got; if ($got -ne $want) { $script:bad += "${what}: $got, not $want" } }
function New { Keys $ctrl, 0x12, 0x4E; Start-Sleep -Milliseconds 900 }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting, no notes yet' (Mem $run.Id)
$other = Start-Process notepad -PassThru; Start-Sleep 3; $was = [U]::GetForegroundWindow()

$t = [Diagnostics.Stopwatch]::StartNew(); Keys $ctrl, 0x12, 0x4E; while (!(Dark $mid 6) -and $t.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 10 }; Note 'Open after' "$($t.ElapsedMilliseconds) ms"
Start-Sleep -Milliseconds 800; Shot 'p-clean'
Say 'first line'; Keys $enter; Say 'second line'; Keys $enter; Say 'third'; Start-Sleep -Milliseconds 300; Shot 'p-written'
# Every key, by what is written where it leads.
Go $home1; Say 'a'; Go $up; Go $end1; Say 'b'; Go $home1 @($ctrl); Say 'c'; Go $down; Go $right @($ctrl); Say 'd'; Go $end1 @($ctrl); Say 'e'
Is 'By the keys' (Whole) 'cfirst line/second dlineb/athirde'
Go $left @($shift, $ctrl); Start-Sleep -Milliseconds 100
Go $home1 @($ctrl); Go $down @($shift); Go $right @($shift) 6; Start-Sleep -Milliseconds 300; Shot 'p-chosen'; Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; Is 'Chosen by the keys' (Text) 'cfirst line/second'
Keys $ctrl, 0x58; Start-Sleep -Milliseconds 200; Is 'After cutting' (Whole) ' dlineb/athirde'
Keys $ctrl, 0x5A; Start-Sleep -Milliseconds 200; Is 'Back again' (Whole) 'cfirst line/second dlineb/athirde'
Keys $ctrl, 0x59; Start-Sleep -Milliseconds 200; Is 'And on again' (Whole) ' dlineb/athirde'; Keys $ctrl, 0x5A

# The mouse. The paper begins at the left of the island.
$px = $mid - 320 + 18 + 18; $py = 54 + 14 + 12
Point ($px + 300) $py; Start-Sleep -Milliseconds 200; Click; Start-Sleep -Milliseconds 600; Say 'z'; Is 'Where one clicks' (Whole) 'cfirst linez/second dlineb/athirde'
Point ($px + 12) ($py + 26); Start-Sleep -Milliseconds 600; Click; Start-Sleep -Milliseconds 60; Click; Start-Sleep -Milliseconds 200; Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; Is 'Two clicks' (Text) 'second'
Point ($px - 4) $py; Start-Sleep -Milliseconds 600; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($i in 1..20) { Point ($px - 4 + $i * 10) ($py + $i * 2.6); Start-Sleep -Milliseconds 15 }; Start-Sleep -Milliseconds 200; Shot 'p-dragged'; [U]::mouse_event(4, 0, 0, 0, 0); Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; Is 'Dragged over' (Text) 'cfirst linez/second dlineb/athirde'

# Longer than the paper, in both alphabets.
Keys $ctrl, 0x41
[System.Windows.Forms.Clipboard]::SetText("$([char]0x05E9)$([char]0x05DC)$([char]0x05D5)$([char]0x05DD) 12:30 Noon`r`n" + ((1..14 | ForEach-Object { "$([char]0x05DE)$([char]0x05D9)$([char]0x05DC)$([char]0x05D4) $_" }) -join ' ') + "`r`nEnglish in between`r`n`r`n" + (((1..9) | ForEach-Object { "$([char]0x05E9)$([char]0x05D5)$([char]0x05E8)$([char]0x05D4) $_" }) -join "`r`n"))
$long = Text; Keys $ctrl, 0x56; Start-Sleep -Milliseconds 400; Shot 'p-long'
# A line that ends with a number, and one that goes on below: the end of it is the end of it.
Go $home1; Go $end1 @($shift); Start-Sleep -Milliseconds 200; Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; Is 'A line with a number' (Text) "$([char]0x05E9)$([char]0x05D5)$([char]0x05E8)$([char]0x05D4) 9"
Go $home1 @($ctrl); Go $down; Start-Sleep -Milliseconds 300; Go $end1 @($shift); Start-Sleep -Milliseconds 300; Shot 'p-line'
Keys $ctrl, 0x43; Start-Sleep -Milliseconds 200; $line = Text; Note 'A line that goes on' $line; if ($line -notmatch '6' -or $line -match '\s$|/|8') { $bad += "the line that goes on: $line" }
Go $down; Go $home1; Go $down @($shift) 2; Start-Sleep -Milliseconds 300; Shot 'p-mixed'; Is 'The long one' (Whole) $long
Point $px ($py + 60); Start-Sleep -Milliseconds 200; [U]::mouse_event(0x800, 0, 0, 360, 0); Start-Sleep -Milliseconds 700; Shot 'p-rolled'
Note 'While it is open' (Mem $run.Id)
Point $mid 700; Start-Sleep -Milliseconds 300; Keys 0x1B; Start-Sleep 1; if (Dark $mid 60) { $bad += 'Escape did not close it' }; if ([U]::GetForegroundWindow() -ne $was) { $bad += 'the keyboard did not go back' }

# What is in the file cannot be read, and is there again after a new start.
$file = "$data\notes.bin"; if (!(Test-Path $file)) { $bad += 'no file' } else { $raw = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($file)); Note 'The file' "$((Get-Item $file).Length) bytes"; if ($raw -match 'English|note 0') { $bad += 'the file can be read by anyone' } }
New; Say 'the second one'; Start-Sleep -Milliseconds 200
Stop-Process -Id $run.Id -Force; Start-Sleep 1
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5
New; Start-Sleep -Milliseconds 300; Shot 'p-again'
# The names are at the right: the long one is the third of them, if what was written just before the end was kept.
Point ($mid + 200) (54 + 26); Start-Sleep -Milliseconds 300; Point ($mid + 200) (54 + 56 + 26); Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 500; Point ($px + 300) $py; Click; Start-Sleep -Milliseconds 300; Shot 'p-turned'; $got = Whole; Note 'After a new start' $got
if ($got -ne $long -and $got -ne 'the second one') { $bad += 'the notes did not come back' }
# Away with it, and back.
$x = $mid - 320 + 16 + 81 + 8 + 15; Point $x 25; Start-Sleep -Milliseconds 300; Shot 'p-over'; Click; Start-Sleep -Milliseconds 700; Shot 'p-gone'; Point ($x + 20) 25; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 700; Shot 'p-back'
Point ($px + 300) $py; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 300; Is 'Back from the bin' (Whole) $got
Point ($mid - 320 + 18 + 26 + 30) (302 - 24); Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 500; Shot 'p-green'
Point $mid 700; Start-Sleep -Milliseconds 300; Keys 0x1B; Start-Sleep 1

# Turned off in the settings, the shortcut does nothing.
Start-Process $noon; Start-Sleep 3; Page 'tools'; Shot 'p-page'; [System.Windows.Forms.Clipboard]::Clear()
Keys 0x1B; Start-Sleep 1
Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 5; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 5 * 100))
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
# The last words are kept too: when Windows is about to end, and when Noon is.
Add-Type -AssemblyName System.Security
function Kept($w) { $b = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes("$data\notes.bin"), $null, 'CurrentUser'); [Text.Encoding]::UTF8.GetString($b).Contains($w) }
$feel = [U]::FindWindow('Noon', 'Noon input')
New; Say 'before Windows ends'; [U]::PostMessage($feel, 0x11, 0, 0) | Out-Null; Start-Sleep -Milliseconds 300; if (!(Kept 'before Windows ends')) { $bad += 'the last words were lost when Windows ended' }
Say ' and Noon'; [U]::PostMessage($feel, 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }; if (!(Kept 'before Windows ends and Noon')) { $bad += 'the last words were lost when Noon ended' }
Copy-Item "$data\log.txt" "$Out/note-log.txt"; Get-Content "$data\log.txt"
if (Select-String 'line|English|second' "$data\log.txt" -Quiet) { $bad += 'what was written is in the log' }
if ($bad.Count) { "FAILED: $($bad -join '; ')"; exit 1 } else { 'All good.' }
