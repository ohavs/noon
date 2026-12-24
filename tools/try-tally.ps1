# Cups of water and what was spent, on a real Windows: written, moved to another kind, taken back, kept, and put in a file.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Security
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/tally.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click; Start-Sleep -Milliseconds 700 }
# What is kept, opened with the key of this user as Noon itself does.
function Spent { if (!(Test-Path "$data\money.bin")) { return @() }; $b = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes("$data\money.bin"), $null, 'CurrentUser'); @([Text.Encoding]::UTF8.GetString($b).Split("`n") | Where-Object { $_ }) }
function Open { Point $mid 1; Start-Sleep 2; At ($mid - 70) 25; Start-Sleep 1 }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5
# In the settings: both of them on, and the island shows them at once.
Start-Process $noon; Start-Sleep 3; Page 'tally'; Shot 't-off'; Pref 63 122; Shot 't-water'; Pref 63 336; Start-Sleep 1; Shot 't-on'
foreach ($l in 'water on', 'expenses on') { if (!(Select-String "^$l`$" "$data\settings.txt" -Quiet)) { $bad += "'$l' was not chosen" } }
Keys 0x1B; Start-Sleep 5

# A cup, another, and one less.
Open; Shot 't-page'; Note 'With the page open' (Mem $run.Id)
At ($mid + 255) 272; At ($mid + 255) 272; At ($mid + 255) 272; At ($mid + 157) 272; Start-Sleep 1; Shot 't-cups'
Note 'Cups' (Get-Content "$data\water.txt"); if ((Get-Content "$data\water.txt").Split(' ')[1] -ne '2') { $bad += 'the cups are wrong' }

# What was spent.
At ($mid - 100) 86; Say 'coffee 18'; Shot 't-written'; Keys 0x0D; Start-Sleep -Milliseconds 700; Say 'gift for dana 120.50'; Keys 0x0D; Start-Sleep -Milliseconds 700; Say 'nothing'; Keys 0x0D; Start-Sleep -Milliseconds 500; Shot 't-spent'
Note 'Spent' ((Spent) -join ' | ')
if ((Spent).Count -ne 2) { $bad += "there are $((Spent).Count) expenses" }
if (!((Spent)[0] -match '^\d+ 0 1800 coffee$')) { $bad += 'the coffee is wrong' }
if (!((Spent)[1] -match '^\d+ 4 12050 gift for dana$')) { $bad += 'the gift is wrong' }
At ($mid - 100) 250; Shot 't-moved'; if (!((Spent)[1] -match '^\d+ 3 12050 gift for dana$')) { $bad += 'it was not moved to another kind' }
foreach ($f in Get-ChildItem $data -File) { $raw = [IO.File]::ReadAllBytes($f.FullName); foreach ($e in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) { if ($e.GetString($raw) -match 'coffee|dana') { $bad += "what was spent can be read in $($f.Name)" } } }
At ($mid - 268) 128; Shot 't-back'; if ((Spent).Count -ne 1) { $bad += 'the last one was not taken back' }
# Words that are not finished stay until one clicks elsewhere. After something was written down it leaves by itself.
At $mid 700; Start-Sleep 2; if (Dark $mid 30) { $bad += 'a click elsewhere did not close it' }
Open; At ($mid - 100) 86; Say 'tea 5'; Keys 0x0D; Start-Sleep -Milliseconds 700; At ($mid - 268) 128; if ((Spent).Count -ne 1) { $bad += 'the tea was not taken back' }
Point $mid 700; Start-Sleep 5; if (Dark $mid 30) { $bad += 'the island stayed open' }

# A file for Excel, and away with all of it: only by a second click.
Start-Process $noon; Start-Sleep 3; Page 'tally'; Pref 90 392; Start-Sleep 3; Shot 't-file'
$csv = Get-ChildItem ([Environment]::GetFolderPath('MyDocuments')) -Filter '*Noon*.csv' | Select-Object -First 1
if ($csv) { $t = [IO.File]::ReadAllText($csv.FullName); Note 'The file' ($t -replace "`r`n", ' / '); if ($t -notmatch 'coffee.*18[.,]00') { $bad += 'the file does not have it' }; $csv | Remove-Item } else { $bad += 'no file was saved' }
Get-Process explorer | ForEach-Object { if ($_.MainWindowTitle -match 'Documents') { $_.CloseMainWindow() | Out-Null } }; Start-Sleep 1
Start-Process $noon; Start-Sleep 2; Pref 80 448; Shot 't-sure'; if ((Spent).Count -ne 1) { $bad += 'one click deleted all' }; Pref 100 448; Shot 't-gone'; if (Test-Path "$data\money.bin") { $bad += 'the expenses are still there' }
Keys 0x1B; Start-Sleep 1; Point $mid 700

# A new start knows the cups.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 28; Note 'Resting after a new start' (Mem $run.Id); Open; Shot 't-again'; At ($mid + 255) 272; if ((Get-Content "$data\water.txt").Split(' ')[1] -ne '3') { $bad += 'the new start forgot the cups' }
Copy-Item "$data\log.txt" "$Out/tally-log.txt"; Get-Content "$data\log.txt"; if (Select-String 'coffee|dana' "$data\log.txt" -Quiet) { $bad += 'what was spent is in the log' }
Start-Process $noon '--uninstall', '--quiet' -Wait
foreach ($f in 'water.txt', 'money.bin') { if (Test-Path "$data\$f") { $bad += "$f stayed after uninstalling" } }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
