# The teleprompter on a real Windows: words from the clipboard and from a note, going and stopping, and that whoever sees the screen from elsewhere does not see them.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Security, System.Windows.Forms
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/read.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click; Start-Sleep -Milliseconds 700 }
function Set-Set($k, $v) { $f = "$data\settings.txt"; $t = @(Get-Content $f | Where-Object { $_ -notlike "$k *" }) + "$k $v"; Set-Content $f $t }
# How much the part of the screen with the words changes in a moment.
function Changes($ms) {
  $pics = foreach ($i in 0, 1) { $b = New-Object System.Drawing.Bitmap 500, 100; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($mid - 250, 60, 0, 0, $b.Size); $g.Dispose(); $b; if (!$i) { Start-Sleep -Milliseconds $ms } }
  $n = 0; for ($x = 0; $x -lt 500; $x += 5) { for ($y = 0; $y -lt 100; $y += 5) { if ([Math]::Abs($pics[0].GetPixel($x, $y).G - $pics[1].GetPixel($x, $y).G) -gt 40) { $n++ } } }; $pics | ForEach-Object { $_.Dispose() }; $n
}
function Stop-Noon { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $script:bad += 'it did not close' } }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5
# In the settings: turned on, the island shows it.
Start-Process $noon; Start-Sleep 3; Page 'notes'; Shot 'w-off'; Pref 63 280; Start-Sleep 1; Shot 'w-on'
foreach ($l in 'teleprompter on', 'teleprompter-unseen on', 'teleprompter-key on') { if (!(Select-String "^$l`$" "$data\settings.txt" -Quiet)) { $bad += "'$l' is not in the settings" } }
Keys 0x1B; Start-Sleep 1; Stop-Noon

# What others see can only be looked at with pictures of the screen, and those do not have it. So for the pictures it is seen first.
Set-Set 'teleprompter-unseen' 'off'
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 4
[System.Windows.Forms.Clipboard]::SetText((1..30 | ForEach-Object { "Line number $_ of what I want to say to all of you today, and a few words more." }) -join "`r`n")
Point 300 700; Keys 0x11, 0x12, 0x52; Start-Sleep 2; Shot 'w-empty'
At ($mid + 75) 182; Shot 'w-words'; Note 'With the page open' (Mem $run.Id)
if (!(Dark $mid 240)) { $bad += 'it is not open' }
# It goes with the mouse elsewhere, and a click there does not close it.
Keys 0x11, 0x12, 0x52; At 300 700; Start-Sleep 1; $n = Changes 1500; Note 'Goes' $n; if ($n -lt 60) { $bad += 'the words do not go' }; Shot 'w-goes'
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 6; Note 'Processor while it goes' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 6 * 100)); Note 'While it goes' (Mem $run.Id)
# Nor does a program over the whole screen.
$full = Start-Process powershell.exe '-NoProfile', '-Command', "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object System.Windows.Forms.Form; `$f.FormBorderStyle = 'None'; `$f.WindowState = 'Maximized'; `$f.BackColor = 'SteelBlue'; `$t = New-Object System.Windows.Forms.Timer; `$t.Interval = 6000; `$t.Add_Tick({ `$f.Close() }); `$t.Start(); `$f.Add_Shown({ `$f.Activate() }); [System.Windows.Forms.Application]::Run(`$f)" -WindowStyle Hidden -PassThru
# It can take its time to come. Only once it is there is there something to look at, and only once it is gone does the check go on.
$t = [Diagnostics.Stopwatch]::StartNew(); while ([U]::What([U]::GetForegroundWindow()) -notmatch '^WindowsForms10' -and $t.ElapsedMilliseconds -lt 30000) { Start-Sleep -Milliseconds 100 }; Note 'The program over the whole screen came after' "$($t.ElapsedMilliseconds) ms"
Start-Sleep 2; Shot 'w-over'; if (!(Dark ($mid - 290) 100)) { $bad += 'a program over the whole screen closed it' }; if (!$full.WaitForExit(30000)) { $bad += 'the program over the whole screen did not end' }; Start-Sleep 1
# It stops, and then a click elsewhere closes it.
Keys 0x11, 0x12, 0x52; Start-Sleep 1; $n = Changes 800; Note 'Stopped' $n; if ($n -gt 4) { $bad += 'the words did not stop' }; Shot 'w-stopped'
At 300 700; Start-Sleep 2; if (Dark $mid 100) { $bad += 'it stayed open' }

# A note goes there too; and the words are kept, only for this user.
Keys 0x11, 0x12, 0x4E; Start-Sleep 1; Say 'words of a note'; At ($mid + 35) 278; Start-Sleep 1; Shot 'w-note'; Point 300 700; Start-Sleep 3
$b = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes("$data\teleprompter.bin"), $null, 'CurrentUser'); $t = [Text.Encoding]::UTF8.GetString($b); Note 'What is kept' $t; if ($t -notmatch "`nwords of a note$") { $bad += 'the note is not there' }
foreach ($f in Get-ChildItem $data -File) { $raw = [IO.File]::ReadAllBytes($f.FullName); foreach ($e in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) { if ($e.GetString($raw) -match 'words of a note|Line number') { $bad += "the words can be read in $($f.Name)" } } }
# Read to its end, it leaves by itself.
Keys 0x11, 0x12, 0x52; Start-Sleep 9; if (Dark $mid 100) { $bad += 'it stayed after the end'; Shot 'w-stays' }

# Now as it is for everybody: in a picture of the screen the island is not there while it is open, and is again afterwards.
Stop-Noon; Set-Set 'teleprompter-unseen' 'on'; $run = Start-Process $noon '--startup' -PassThru; Start-Sleep 4
Keys 0x11, 0x12, 0x52; Start-Sleep 2; Shot 'w-unseen'; if (Dark $mid 100) { $bad += 'others can see it' }; Start-Sleep 8
Point $mid 1; Start-Sleep 2; At ($mid + 283) 25; Start-Sleep 1; Shot 'w-again'; if (!(Dark $mid 100)) { $bad += 'the island cannot be seen in pictures any more' }; Point 300 700; Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
Copy-Item "$data\log.txt" "$Out/read-log.txt"; Get-Content "$data\log.txt"; if (Select-String 'words of a note|Line number' "$data\log.txt" -Quiet) { $bad += 'the words are in the log' }
Start-Process $noon '--uninstall', '--quiet' -Wait; if (Test-Path "$data\teleprompter.bin") { $bad += 'the words stayed after uninstalling' }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
