# The screenshot tool on a real Windows: choosing a part of the screen, the island that shows it, drawing on it, saving, copying and dragging it out.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/shots.txt" -Append }
# Quick pictures one after another, written to the disk only at the end.
function Film($name, $n) {
  $all = foreach ($i in 1..$n) { $b = New-Object System.Drawing.Bitmap 1920, 1080; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b; Start-Sleep -Milliseconds 15 }
  $i = 0; foreach ($b in $all) { $i++; $s = New-Object System.Drawing.Bitmap $b, 960, 540; $s.Save("$Out/$name-$i.png"); $s.Dispose(); $b.Dispose() }
}
function Drag($x, $y, $to, $down) { Point $x $y; Start-Sleep -Milliseconds 120; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($i in 1..12) { [U]::mouse_event(0x8001, [int][Math]::Ceiling([int]($x + ($to - $x) * $i / 12) * 65536 / 1920), [int][Math]::Ceiling([int]($y + ($down - $y) * $i / 12) * 65536 / 1080), 0, 0); Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 60; [U]::mouse_event(4, 0, 0, 0, 0) }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 200; Click }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 15 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Up($class) { [U]::IsWindowVisible([U]::FindWindow($class, 'Noon')) }
function Copied { $i = [System.Windows.Forms.Clipboard]::GetImage(); if ($i) { "$($i.Width)x$($i.Height)" } else { 'none' } }
$folder = "$env:USERPROFILE\Pictures\Screenshots"; $desktop = [Environment]::GetFolderPath('Desktop')
function Files($in) { @(Get-ChildItem $in -Filter *.png -ErrorAction SilentlyContinue).Count }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
[System.Windows.Forms.Clipboard]::Clear()
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting before' (Mem $run.Id)
Keys 0x11, 0x12, 0x53; Await 'The screen to choose from after' 4 { Up 'NoonPick' }; Point 900 600; Start-Sleep -Milliseconds 700; Shot '8-choose'; if (!(Dark 960 55)) { $bad += 'no bar to choose with' }
Note 'While choosing' (Mem $run.Id)
Drag 400 250 1400 850; Await 'The island with the screenshot after' 4 { !(Up 'NoonPick') -and (Dark 960 12) }; Start-Sleep -Milliseconds 900; Shot '8-island'
Note 'On the clipboard' (Copied); if ((Copied) -ne '1000x600') { $bad += "the clipboard holds $(Copied)" }
At 1116 50; Await 'The editor after' 4 { Up 'NoonRetouch' }; Start-Sleep 1; Shot '8-editor'
Note 'With the editor open' (Mem $run.Id)
At 1007 928; Drag 1300 300 1000 480        # an arrow
At 869 928; Drag 420 520 760 640           # the mosaic
At 1099 928; Drag 1100 700 1500 780        # the pen
At 961 928; Drag 500 120 800 260           # a frame
At 823 928; At 1450 200; At 1540 260       # numbers
Start-Sleep -Milliseconds 400; Shot '8-drawn'
At 425 32; Film '8-closing' 9; Await 'The file in the folder after' 4 { (Files $folder) -gt 0 }; Start-Sleep 1; Shot '8-saved'
if (Up 'NoonRetouch') { $bad += 'the editor stayed' }
Get-ChildItem $folder -Filter *.png -ErrorAction SilentlyContinue | Select-Object -First 1 | Copy-Item -Destination "$Out/8-finished.png"
Start-Sleep 7
# Two more in a row stand side by side.
Keys 0x11, 0x12, 0x53; Start-Sleep 1; Drag 300 300 900 700; Start-Sleep 2
Keys 0x11, 0x12, 0x53; Start-Sleep -Milliseconds 900; Shot '8-again'; Drag 1000 300 1500 900; Start-Sleep 2; Shot '8-row'
# Out of the island, onto the desktop.
$had = Files $desktop; Drag 1040 40 700 900; Start-Sleep 3; Note 'Files on the desktop after dragging' ((Files $desktop) - $had); Shot '8-dragged'
Start-Sleep 5
# Esc leaves without a trace.
Keys 0x11, 0x12, 0x53; Start-Sleep 1; Keys 0x1b; Start-Sleep 1; if (Up 'NoonPick') { $bad += 'Esc did not close the choice' }; Shot '8-escaped'
# What Windows itself takes is offered too.
Keys 0x12, 0x2c; Start-Sleep 2; Shot '8-windows'
# The X sends it away at once; without it, and with the mouse elsewhere, it leaves by itself. Between its button and its words the island is only dark.
# What was sent away does not come back beside the next one. The bar that chose the part of the screen is dark there too, for a moment more: what is measured begins after it.
Start-Sleep 92
Keys 0x11, 0x12, 0x53; Start-Sleep 1; Drag 400 250 1400 850; Await 'The island for the X after' 4 { !(Up 'NoonPick') -and (Dark 928 40) }; Start-Sleep -Milliseconds 700; Point 735 52; Start-Sleep -Milliseconds 200; Shot '8-x'; if (!(Dark 928 40)) { $bad += 'the screenshot was gone before the X' }; Click
$t = [Diagnostics.Stopwatch]::StartNew(); while ((Dark 928 40) -and $t.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 15 }; Note 'The X closed it in' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -gt 1200) { $bad += 'the X did not close the screenshot' }
Point 900 600; Keys 0x11, 0x12, 0x53; Start-Sleep 1; Drag 400 250 1400 850; Await 'The island once more after' 4 { !(Up 'NoonPick') -and (Dark 928 40) }
$t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 700; Shot '8-last'; while ((Dark 928 40) -and $t.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 15 }; Note 'It left by itself in' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -gt 5500) { $bad += 'the screenshot stayed too long' }; if ($t.ElapsedMilliseconds -lt 2500) { $bad += 'the screenshot left too soon' }
# The row stays for some seconds, and the drawing part a while longer.
Point 900 600; Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 10; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 10 * 100))
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; Start-Sleep 2
Copy-Item "$data\log.txt" "$Out/shots-log.txt"; Get-Content "$data\log.txt"
Start-Process $noon '--uninstall', '--quiet' -Wait
if (Test-Path "$data\shots") { $bad += 'screenshots stayed after uninstalling' }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
