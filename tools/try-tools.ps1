# Files at hand, what was copied, and the sound of each program, on a real Windows.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/tools.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 15 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function To($x, $y, $x2, $y2) { foreach ($i in 1..14) { [U]::mouse_event(0x8001, [int][Math]::Ceiling([int]($x + ($x2 - $x) * $i / 14) * 65536 / 1920), [int][Math]::Ceiling([int]($y + ($y2 - $y) * $i / 14) * 65536 / 1080), 0, 0); Start-Sleep -Milliseconds 18 } }
function Down { [U]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 80 }
function Up { [U]::mouse_event(4, 0, 0, 0, 0) }
function Shelf { @(Get-Content "$data\shelf.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { $_ }).Count }
function Kept { try { $s = [IO.File]::Open("$data\copies\list", 'Open', 'Read', 'ReadWrite'); $b = New-Object byte[] 4; $s.Read($b, 0, 4) | Out-Null; $s.Close(); [BitConverter]::ToInt32($b, 0) } catch { 0 } }
function Typed { try { [IO.File]::ReadAllText("$Out/typed.txt") } catch { '' } }
function Dropped { @(Get-Content "$Out/dropped.txt" -Encoding UTF8 -ErrorAction SilentlyContinue).Count }
function Same($what, $is, $want) { Note $what $is; if ("$is" -cne "$want") { $script:bad += "${what}: '$is' and not '$want'" } }

# Something to work with.
$mine = "$env:USERPROFILE\Documents\Noon try"; New-Item -ItemType Directory -Force $mine | Out-Null
$i = New-Object System.Drawing.Bitmap 1200, 800; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear('SteelBlue'); $g.FillEllipse([System.Drawing.Brushes]::Gold, 400, 200, 400, 400); $i.Save("$mine\תמונה.png"); $g.Dispose()
'words' | Set-Content "$mine\רשימה.txt"; 'x' | Set-Content "$mine\plan.pdf"
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
# Only the pages of these tools, beside the first three.
New-Item -ItemType Directory -Force $data | Out-Null; 'pages home music focus shelf copies sound -calendar -tasks -weather' | Set-Content "$data\settings.txt"
[System.Windows.Forms.Clipboard]::Clear()
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting before' (Mem $run.Id)
# Without a console, and not as a hidden process: Windows would hide its first window too.
$start = [Diagnostics.ProcessStartInfo]::new('powershell.exe', "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\board.ps1`" -Out `"$Out`" -From `"$mine`""); $start.CreateNoWindow = $true; $start.UseShellExecute = $false; $start.RedirectStandardError = $true
$board = [Diagnostics.Process]::Start($start)
Await 'The board after' 20 { [U]::IsWindowVisible([U]::FindWindow([NullString]::Value, 'Board')) }; if ($board.HasExited) { $board.StandardError.ReadToEnd() }; Start-Sleep 1; Shot 'a-board'

# Files into the island.
Point 300 580; Down; To 300 580 640 300; To 640 300 $mid 1; Await 'The place to let go after' 3 { Dark $mid 8 }; Start-Sleep -Milliseconds 500; Shot 'a-zone'
To $mid 1 $mid 70; Start-Sleep -Milliseconds 400; Shot 'a-over'; Up; Await 'Files on the shelf after' 4 { (Shelf) -eq 3 }; Start-Sleep 1; Shot 'a-landed'
Same 'Files on the shelf' (Shelf) 3; Point $mid 700; Start-Sleep 5; if (Dark $mid 30) { $bad += 'the shelf stayed open'; Shot 'a-stayed' }
# Out of a folder of Windows, to beside the line: while a file is on its way there is more room than the line.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
explorer.exe $mine; $item = $null; $t = [Diagnostics.Stopwatch]::StartNew(); $A = [System.Windows.Automation.AutomationElement]
while (!$item -and $t.ElapsedMilliseconds -lt 12000) {
  Start-Sleep -Milliseconds 400; $w = $A::RootElement.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -eq 'CabinetWClass' } | Select-Object -First 1
  if ($w) { [U]::MoveWindow([IntPtr]$w.Current.NativeWindowHandle, 1150, 420, 720, 560, $true) | Out-Null; $item = $w.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem))) }
}
if ($item) {
  Start-Sleep 1; $r = $item.Current.BoundingRectangle; $x = [int]($r.X + [Math]::Min(40, $r.Width / 3)); $y = [int]($r.Y + $r.Height / 2); Note 'A file in a folder' "$($item.Current.Name) at $x, $y"
  At ($mid - 278) 700; Point $x $y; Start-Sleep -Milliseconds 200; Down; To $x $y ($mid + 135) 300; Start-Sleep -Milliseconds 500; To ($mid + 135) 300 ($mid + 135) 6; Await 'The place to let go, beside the line, after' 3 { [U]::mouse_event(1, 1, 0, 0, 0); [U]::mouse_event(1, -1, 0, 0, 0); Dark $mid 8 }
  Start-Sleep -Milliseconds 400; Shot 'a-folder'; To ($mid + 135) 6 $mid 80; Start-Sleep -Milliseconds 300; Up; Start-Sleep 1; Shot 'a-from-folder'; Same 'Still three, one of them on top' (Shelf) 3
  $w.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
} else { $bad += 'no file found in the folder'; Shot 'a-folder' }
Point $mid 700; Start-Sleep 5
# Away again without letting go: nothing stays.
Point 300 580; Down; To 300 580 $mid 1; Start-Sleep -Milliseconds 700; if (!(Dark $mid 8)) { $bad += 'no place to let go the second time' }; To $mid 1 300 700; Start-Sleep -Milliseconds 900; if (Dark $mid 30) { $bad += 'the place to let go stayed'; Shot 'a-place-stayed' }; Up; Start-Sleep -Milliseconds 300
# Words become a file.
$had = @(Get-ChildItem "$env:USERPROFILE\Downloads").Count
Point 520 580; Down; To 520 580 $mid 1; Start-Sleep -Milliseconds 300; To $mid 1 $mid 60; Start-Sleep -Milliseconds 700; Up; Await 'Words on the shelf after' 4 { (Shelf) -eq 4 }; Same 'New files in Downloads' (@(Get-ChildItem "$env:USERPROFILE\Downloads").Count - $had) 1; Start-Sleep 1; Shot 'a-words'
Point $mid 700; Start-Sleep 5
# Out of the island: one, then all of them.
Point $mid 1; Start-Sleep 1; At ($mid + 168) 25; Start-Sleep 1; Shot 'a-shelf'; Note 'With the shelf open' (Mem $run.Id)
Point ($mid + 223) 110; Start-Sleep -Milliseconds 300; Down; To ($mid + 223) 110 ($mid - 100) 300; Start-Sleep -Milliseconds 200; Shot 'a-out'; To ($mid - 100) 300 735 580; Start-Sleep -Milliseconds 300; Up; Start-Sleep 1; Same 'Dragged out' (Dropped) 1
Point $mid 1; Start-Sleep 1; At ($mid + 168) 25; Start-Sleep 1; Point ($mid - 166) 25; Start-Sleep -Milliseconds 300; Down; To ($mid - 166) 25 ($mid - 150) 300; Start-Sleep -Milliseconds 200; Shot 'a-out-all'; To ($mid - 150) 300 735 580; Start-Sleep -Milliseconds 300; Up; Start-Sleep 1; Same 'Dragged out together' (Dropped) 4
# Off the shelf, and the file stays where it is.
Point $mid 1; Start-Sleep 1; At ($mid + 168) 25; Start-Sleep 1; At ($mid + 173) 72; Start-Sleep 1; Same 'On the shelf after taking one off' (Shelf) 3; Same 'Files in the folder' (@(Get-ChildItem $mine).Count) 3
At ($mid - 278) 25; Start-Sleep -Milliseconds 700; Shot 'a-empty'; Same 'On the shelf after clearing' (Shelf) 0; Same 'Files in the folder still' (@(Get-ChildItem $mine).Count) 3
Point $mid 700; Start-Sleep 2

# Copying.
[System.Windows.Forms.Clipboard]::SetText('שלום מכאן'); Await 'The first copy kept after' 3 { (Kept) -eq 1 }
[System.Windows.Forms.Clipboard]::SetText('https://example.com/plan'); Start-Sleep -Milliseconds 700
[System.Windows.Forms.Clipboard]::SetText('#FF9A62'); Start-Sleep -Milliseconds 700
[System.Windows.Forms.Clipboard]::SetImage($i); Start-Sleep 1
$l = New-Object System.Collections.Specialized.StringCollection; $l.Add("$mine\plan.pdf") | Out-Null; [System.Windows.Forms.Clipboard]::SetFileDropList($l); Start-Sleep -Milliseconds 700
# What a password manager puts there.
foreach ($mark in 'ExcludeClipboardContentFromMonitorProcessing', 'Clipboard Viewer Ignore') { $d = New-Object System.Windows.Forms.DataObject; $d.SetText('hunter2-secret'); $d.SetData($mark, (New-Object IO.MemoryStream (, [byte[]](1, 0, 0, 0)))); [System.Windows.Forms.Clipboard]::SetDataObject($d, $true); Start-Sleep -Milliseconds 700 }
$d = New-Object System.Windows.Forms.DataObject; $d.SetText('hunter2-secret'); $d.SetData('CanIncludeInClipboardHistory', (New-Object IO.MemoryStream (, [byte[]](0, 0, 0, 0)))); [System.Windows.Forms.Clipboard]::SetDataObject($d, $true); Start-Sleep -Milliseconds 700
Same 'Copies kept' (Kept) 5
$raw = [IO.File]::ReadAllBytes("$data\copies\list"); foreach ($e in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode, [Text.Encoding]::GetEncoding(28591)) { if ($e.GetString($raw) -match 'example|FF9A62|hunter2') { $bad += 'the copies can be read on the disk' } }
# By the keyboard: the shortcut, a search, Enter.
At 520 740; Start-Sleep -Milliseconds 400; Keys 0x11, 0x12, 0x56; Await 'The copies after the shortcut' 3 { Dark $mid 30 }; Start-Sleep -Milliseconds 800; Shot 'b-copies'; Note 'With the copies open' (Mem $run.Id)
Keys 0x45; Keys 0x58; Keys 0x41; Keys 0x4D; Start-Sleep -Milliseconds 400; Shot 'b-search'; Keys 0x0D; Await 'Pasted by Enter after' 3 { (Typed) -ne '' }; Start-Sleep -Milliseconds 500; Same 'Pasted by Enter' (Typed) 'https://example.com/plan'; Shot 'b-pasted'
# By a click, several times: the colour and the link, the third and the fourth card.
$n = 0; foreach ($x in -83, -249, -83, -249, -83, -249) {
  $was = Typed; Point $mid 700; Start-Sleep -Milliseconds 700; Keys 0x11, 0x12, 0x56; Start-Sleep -Milliseconds 900; if ($n -eq 0) { Shot 'b-click' }; At ($mid + $x) 105; Start-Sleep -Milliseconds 900; if ((Typed) -ne $was) { $n++ } }
Shot 'b-clicked'; Same 'Pasted by a click, of six' $n 6; Note 'What it wrote' (Typed)
# Opened by the mouse, not by the keyboard: the field keeps the caret.
$was = Typed; Point $mid 1; Start-Sleep 1; At ($mid + 103) 25; Start-Sleep 1; Shot 'b-by-mouse'; At ($mid - 83) 105; Await 'Pasted by a click, opened by the mouse, after' 3 { (Typed) -ne $was }; Start-Sleep -Milliseconds 500
# Typing after that goes to the program again.
Point $mid 700; Start-Sleep -Milliseconds 600; $was = Typed; Keys 0x5A; Start-Sleep -Milliseconds 300; if ((Typed) -eq $was) { $bad += 'the program did not get the keyboard back' }
# Esc, and the shortcut a second time, close it.
Keys 0x11, 0x12, 0x56; Start-Sleep -Milliseconds 900; Keys 0x1B; Start-Sleep 1; if (Dark $mid 30) { $bad += 'Esc did not close the copies' }
Keys 0x11, 0x12, 0x56; Start-Sleep -Milliseconds 900; Keys 0x11, 0x12, 0x56; Start-Sleep 1; if (Dark $mid 30) { $bad += 'the shortcut did not close the copies' }

# Several pictures among the copies: the newest has a white edge for some seconds, and each can be drawn on. The last one can be seen through.
function Seen($x, $y) { $b = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $c = $b.GetPixel(0, 0); $g.Dispose(); $b.Dispose(); $c }
function Edge { $c = Seen ($mid + 249) 53; $c.R -gt 235 -and $c.G -gt 235 -and $c.B -gt 235 }
function Editor { [U]::IsWindowVisible([U]::FindWindow('NoonRetouch', 'Noon')) }
$j = New-Object System.Drawing.Bitmap 900, 600; $g = [System.Drawing.Graphics]::FromImage($j); $g.Clear('DarkOliveGreen'); $g.Dispose(); [System.Windows.Forms.Clipboard]::SetImage($j); Start-Sleep 1
$j = New-Object System.Drawing.Bitmap 800, 500; $g = [System.Drawing.Graphics]::FromImage($j); $g.FillRectangle([System.Drawing.Brushes]::MidnightBlue, 60, 60, 200, 120); $g.Dispose(); $m = New-Object IO.MemoryStream; $j.Save($m, [System.Drawing.Imaging.ImageFormat]::Png)
$d = New-Object System.Windows.Forms.DataObject; $d.SetData('PNG', $false, $m); [System.Windows.Forms.Clipboard]::SetDataObject($d, $true); Await 'Two more pictures kept after' 4 { (Kept) -eq 7 }; Start-Sleep -Milliseconds 500
Point $mid 700; Keys 0x11, 0x12, 0x56; Await 'The white edge after' 3 { Edge }; $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 500; Shot 'b-edge'
while ((Edge) -and $t.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 15 }; Note 'The white edge was there for' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -lt 2000 -or $t.ElapsedMilliseconds -gt 6000) { $bad += 'the white edge was not there for some seconds' }
Point ($mid + 249) 105; Start-Sleep -Milliseconds 400; Shot 'b-pencil'; At ($mid + 174) 73; Await 'The editor over a copy after' 4 { Editor }; Start-Sleep 1; Note 'With a copy in the editor' (Mem $run.Id)
# It begins with the pencil: a bent line stays bent.
Point 700 400; Start-Sleep -Milliseconds 200; Down; To 700 400 960 520; To 960 520 1220 400; Up; Start-Sleep -Milliseconds 500; Shot 'b-drawn'
$c = Seen 960 518; Note 'Where the line bends' "$c"; if ($c.R -lt 200 -or $c.G -gt 140) { $bad += 'the editor did not begin with the pencil' }
Keys 0x11, 0x43; Await 'The editor gone after' 4 { !(Editor) }; Await 'The drawn picture among the copies after' 5 { (Kept) -eq 8 }; Shot 'b-after'
$p = [System.Windows.Forms.Clipboard]::GetImage(); Same 'The drawn picture on the clipboard' "$($p.Width)x$($p.Height)" '800x500'; $c = $p.GetPixel(2, 2); Same 'Where one could see through it' "$($c.R) $($c.G) $($c.B)" '255 255 255'
Point $mid 700; Start-Sleep 5; if (Dark $mid 30) { $bad += 'the drawn picture stayed'; Shot 'b-stayed' }
# Looked at in the editor and left with Esc: nothing of it stays.
function Lies { @(Get-ChildItem "$data\shots" -ErrorAction SilentlyContinue).Count }
$had = Lies; Keys 0x11, 0x12, 0x56; Start-Sleep 1; Shot 'b-newest'; At ($mid + 174) 73; Await 'The editor a second time after' 4 { Editor }; Start-Sleep -Milliseconds 700; Keys 0x1B; Await 'Left with Esc after' 4 { !(Editor) }
Start-Sleep 1; Same 'Pictures lying about' (Lies) $had; Same 'Copies after only looking' (Kept) 8; if (Dark $mid 30) { $bad += 'the island stayed after the editor'; Shot 'b-looked' }

# The sound of programs. The build machines have no speakers: the page says that nothing plays.
Point $mid 1; Start-Sleep 1; At ($mid + 92) 25; Start-Sleep 1; Shot 'c-sound'; Point $mid 700
# The settings of all this.
Start-Process $noon; Start-Sleep 3; Page 'tools'; Shot 'd-page'; Keys 0x1B

# Long after.
Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 8; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 8 * 100)); Note 'Not pasted' @(Select-String 'a copy stays' "$data\log.txt").Count; Note 'Threads' (Get-Process -Id $run.Id).Threads.Count
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
# A new start: the copies are still there. Then everything goes with Noon.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5; Same 'Copies after a new start' (Kept) 8
Copy-Item "$data\log.txt" "$Out/tools-log.txt"; Get-Content "$data\log.txt"
Start-Process $noon '--uninstall', '--quiet' -Wait
foreach ($p in 'copies', 'shelf.txt') { if (Test-Path "$data\$p") { $bad += "$p stayed after uninstalling" } }
Stop-Process -Id $board.Id -ErrorAction SilentlyContinue; Remove-Item "$Out/typed.txt", "$Out/gave.txt", "$Out/dropped.txt" -ErrorAction SilentlyContinue
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
