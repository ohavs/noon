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
# By hand: the button stays down at the end until the hand has rested as long as it is told to.
function Go($x, $y) { [U]::mouse_event(0x8001, [int][Math]::Ceiling([int]$x * 65536 / 1920), [int][Math]::Ceiling([int]$y * 65536 / 1080), 0, 0) }
function Hand($points) { Point $points[0][0] $points[0][1]; Start-Sleep -Milliseconds 120; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($p in $points) { Go $p[0] $p[1]; Start-Sleep -Milliseconds 10 } }
function Off { [U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 350 }
# From a place outwards in eight ways to the first red of the pencil: how wide what is around it is, four times.
function Wide($x, $y) {
  $b = New-Object System.Drawing.Bitmap 420, 420; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x - 210, $y - 210, 0, 0, $b.Size); $g.Dispose()
  $r = foreach ($i in 0..7) { $n = 0; foreach ($d in 20..205) { $c = $b.GetPixel(210 + [int]($d * [Math]::Cos($i * [Math]::PI / 4)), 210 + [int]($d * [Math]::Sin($i * [Math]::PI / 4))); if ($c.R -gt 225 -and $c.G -lt 115 -and $c.B -lt 115) { $n = $d; break } }; $n }
  $b.Dispose(); foreach ($i in 0..3) { $r[$i] + $r[$i + 4] }
}
function Spread($w) { $m = $w | Measure-Object -Minimum -Maximum; $m.Maximum - $m.Minimum }
$ring = foreach ($i in 0..46) { $t = $i * 0.14 - 1.2; , @((640 + 88 * [Math]::Cos($t) + 3 * [Math]::Sin(5 * $t)), (400 + 74 * [Math]::Sin($t))) }
At 1099 928; Hand $ring; $hand = Wide 640 400; Note 'A circle by hand is this wide' "$hand"
Await 'A true circle after' 3 { (Spread (Wide 640 400)) -le 3 }; Off; $true1 = Wide 640 400; Note 'and then' "$true1"; Shot '8-circle'
if ((Spread $hand) -lt 12 -or (Spread $true1) -gt 3) { $bad += 'the circle did not come of the hand' }
# Its lower right corner: larger, and round still. Then taken back twice: as it was drawn. And there again.
$q = [int]($true1[0] / 2) + 9; Drag (640 + $q) (400 + $q) (690 + $q) (450 + $q); $more = Wide 665 425; Note 'Pulled by its corner' "$more"; Shot '8-larger'
if ((Spread $more) -gt 4 -or [Math]::Abs($more[0] - $true1[0] - 50) -gt 4) { $bad += 'pulled by its corner it is not a larger circle' }
Keys 0x11, 0x5A; Start-Sleep -Milliseconds 300; Keys 0x11, 0x5A; Start-Sleep -Milliseconds 400; $back = Wide 640 400; Note 'Taken back twice' "$back"; Shot '8-hand'; if ((Spread $back) -lt 12) { $bad += 'the line by hand did not come back' }
Keys 0x11, 0x59; Start-Sleep -Milliseconds 400; if ((Spread (Wide 640 400)) -gt 3) { $bad += 'the circle did not come again' }
# A rectangle and a line. What is neither stays as it is.
function Way($corners) { foreach ($k in 1..($corners.Count - 1)) { $a = $corners[$k - 1]; $b = $corners[$k]; foreach ($i in 0..11) { , @(($a[0] + ($b[0] - $a[0]) * $i / 12 + 3 * [Math]::Sin($k * 5 + $i)), ($a[1] + ($b[1] - $a[1]) * $i / 12 + 3 * [Math]::Cos($k * 3 + $i))) } }; , $corners[-1] }
Hand (Way @(@(1120, 540), @(1420, 550), @(1412, 660), @(1126, 654), @(1122, 546))); Start-Sleep -Milliseconds 1000; Off; Shot '8-four'
Hand (Way @(@(860, 720), @(1060, 850))); Start-Sleep -Milliseconds 1000; Off
Hand (Way @(@(480, 860), @(560, 720), @(640, 850), @(720, 730))); Start-Sleep -Milliseconds 1000; Off; Shot '8-forms'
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
