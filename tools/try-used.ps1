# How long one sits in front of what, and how busy the computer is, on a real Windows.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Security
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/used.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
# What is kept, opened with the key of this user as Noon itself does.
function Kept { if (!(Test-Path "$data\screen.bin")) { return @() }; $b = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes("$data\screen.bin"), $null, 'CurrentUser'); @([Text.Encoding]::UTF8.GetString($b).Split("`n") | Where-Object { $_ }) }
function Seconds { $d = Kept | Where-Object { $_ -like 'd *' } | Select-Object -Last 1; if ($d) { ($d.Split(' ')[2].Split(',') | Measure-Object -Sum).Sum } else { 0 } }
# Somebody who writes a letter every second.
function Work($n) { foreach ($i in 1..$n) { Keys 0x41; Start-Sleep 1 } }
function Page9 { Point $mid 1; Start-Sleep 2; At ($mid - 36) 25; Start-Sleep 2 }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$since = [Diagnostics.Stopwatch]::StartNew(); $run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5
$board = Start-Process powershell.exe '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$PSScriptRoot\board.ps1", '-Out', $Out, '-From', $Out -PassThru
$t = [Diagnostics.Stopwatch]::StartNew(); while (![U]::IsWindowVisible([U]::FindWindow([NullString]::Value, 'Board')) -and $t.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 50 }; Start-Sleep 1
Point 520 740; Start-Sleep -Milliseconds 300; Click; Work 62
$pad = Start-Process notepad.exe -PassThru; Start-Sleep 3; Work 12
Note 'Resting, while it counts' (Mem $run.Id)

# The page: what was in front, and for how long.
Page9; Start-Sleep 2; Shot 'q-time'; Note 'With the page open' (Mem $run.Id)
Point ($mid + 160) 220; Start-Sleep 1; Shot 'q-hour'
$were = (Get-Process -Id $run.Id).Threads.Count
# The other side of it, with something for it to measure: a processor at work, and a disk.
$busy = Start-Process powershell.exe '-NoProfile', '-Command', "`$e = [DateTime]::Now.AddSeconds(8); while ([DateTime]::Now -lt `$e) {}; [IO.File]::WriteAllBytes('$Out\big.tmp', [byte[]]::new(200MB)); Remove-Item '$Out\big.tmp'" -WindowStyle Hidden -PassThru
At ($mid - 293) 25; Start-Sleep 11; Shot 'q-load'; Note 'With the load open' (Mem $run.Id); Note 'Threads' "$were, then $((Get-Process -Id $run.Id).Threads.Count)"
Point ($mid - 200) 160; Start-Sleep 1; Shot 'q-before'
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 8; Note 'Processor with the load open' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 8 * 100))
Point $mid 700; Start-Sleep 3
if ((Get-Process -Id $run.Id).Modules.ModuleName -contains 'pdh.dll') { $bad += 'the counters of Windows were loaded' }

# What is kept: the right time, and nothing anyone else can read.
$s = Seconds; Note 'Seconds counted' "$s, of $([int]$since.Elapsed.TotalSeconds)"; Note 'What is kept' ((Kept) -join ' | ')
if ($s -lt 74 -or $s -gt $since.Elapsed.TotalSeconds + 2) { $bad += "$s seconds were counted" }
if (!((Kept) -match 'powershell')) { $bad += 'the first program was not counted' }
if (!((Kept) -match 'notepad')) { $bad += 'the second program was not counted' }
foreach ($f in Get-ChildItem $data -File) { $raw = [IO.File]::ReadAllBytes($f.FullName); foreach ($e in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) { if ($e.GetString($raw) -match 'notepad') { $bad += "what was used can be read in $($f.Name)" } } }

# A computer nobody touches is not counted.
Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 30; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 30 * 100))

# In the settings: a word about a rest shows what it looks like; then all of it goes.
# The other window is always in front, so it goes aside.
[U]::MoveWindow([U]::FindWindow([NullString]::Value, 'Board'), -90, 460, 656, 399, $true) | Out-Null
Start-Process $noon; Start-Sleep 3; Page 'used'; Shot 'q-page'; Pref 170 178; Start-Sleep 1; Shot 'q-tired'
if (!(Select-String '^rest-after \d+$' "$data\settings.txt" -Quiet)) { $bad += 'the word about a rest was not chosen' }
Start-Sleep 6; Pref 90 234; Start-Sleep 1; Shot 'q-gone'; if ((Seconds) -gt 20) { $bad += 'what was counted is still there' }
Keys 0x1B; Start-Sleep 1

# A new start goes on where it was.
Point 520 740; Start-Sleep -Milliseconds 300; Click; Work 12
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
$s = Seconds; Note 'Seconds before the new start' $s; if ($s -lt 8) { $bad += 'the last seconds were lost' }
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 4; Page9; Shot 'q-again'; Point $mid 700; Start-Sleep 2; if ((Seconds) -lt $s) { $bad += 'the new start forgot' }
Copy-Item "$data\log.txt" "$Out/used-log.txt"; Get-Content "$data\log.txt"
if (Select-String 'notepad|powershell' "$data\log.txt" -Quiet) { $bad += 'what was used is in the log' }
Start-Process $noon '--uninstall', '--quiet' -Wait
if (Test-Path "$data\screen.bin") { $bad += 'screen.bin stayed after uninstalling' }
Stop-Process -Id $board.Id, $pad.Id -ErrorAction SilentlyContinue; Remove-Item "$Out/typed.txt" -ErrorAction SilentlyContinue
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
