# A picture of the user's own on a real Windows: chosen in the window for files, the slider, saving, and the clock inside Windows' own wallpaper.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type 'using System; using System.Runtime.InteropServices; using System.Text; public class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n); }'
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/own.txt" -Append }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 100 }
  Note $what ('{0:N1} s' -f ($t.ElapsedMilliseconds / 1000)); if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Front { $s = [Text.StringBuilder]::new(99); [W]::GetClassName([U]::GetForegroundWindow(), $s, 99) | Out-Null; "$s" }
function Log($what) { @(Select-String $what "$data\log.txt").Count }
function Drag($x0, $x1, $y, [scriptblock]$meanwhile) {
  Point $x0 $y; Start-Sleep -Milliseconds 200; [U]::mouse_event(2, 0, 0, 0, 0); foreach ($i in 0..40) { Point ([int]($x0 + ($x1 - $x0) * $i / 40)) $y; Start-Sleep -Milliseconds 16 }
  if ($meanwhile) { & $meanwhile }; [U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 300
}
# Two photos in the public domain, as somebody would have them among their pictures.
$mine = "$env:USERPROFILE\Pictures"; New-Item -ItemType Directory -Force $mine | Out-Null
foreach ($n in 'mesa', 'wren', 'lake') {
  $b = (Invoke-WebRequest "https://raw.githubusercontent.com/ohavs/noon/backgrounds/1/$n.pack" -MaximumRetryCount 12 -RetryIntervalSec 7).Content
  $s = [BitConverter]::ToInt32($b, 6); [IO.File]::WriteAllBytes("$mine\$n.jpg", $b[18..(17 + $s)])
}
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 14; Note 'Resting before' (Mem $run.Id)

# The first one: what tells near from far has to be fetched too.
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 275 203; Start-Sleep 3; Shot 'n-asks'
Point 1068 562; Start-Sleep -Milliseconds 200; Click; Await 'The window for files after' 15 { (Front) -eq '#32770' }; Start-Sleep 1
[System.Windows.Forms.Clipboard]::SetText("$mine\mesa.jpg"); Keys 0x11, 0x56; Start-Sleep 1; Shot 'n-files'; Keys 0x0D
$most = 0; $t = [Diagnostics.Stopwatch]::StartNew(); $seen = $false
while (!(Test-Path "$data\pictures\my1.txt") -and $t.ElapsedMilliseconds -lt 90000) {
  Get-Process Noon -ErrorAction SilentlyContinue | Where-Object Id -ne $run.Id | ForEach-Object { $most = [Math]::Max($most, $_.PeakPagedMemorySize64) }
  if (!$seen -and $t.ElapsedMilliseconds -gt 1500) { $seen = $true; Shot 'n-coming' }; Start-Sleep -Milliseconds 100
}
Note 'The first picture ready after' ('{0:N1} s' -f ($t.ElapsedMilliseconds / 1000)); Note 'Memory of the short second one, at most' ('{0:N0} MB' -f ($most / 1MB))
if (!(Test-Path "$data\pictures\my1.txt")) { $bad += 'the picture never came' }
Start-Sleep 4; Shot 'n-here'; Note 'The editor with it' (Mem $run.Id)
if (@(Get-Process Noon -ErrorAction SilentlyContinue).Count -ne 1) { $bad += 'the second one stayed' }

# Where the clock stands, and mist.
$cpu = (Get-Process -Id $run.Id).CPU
Drag 420 372 145 { Shot 'n-inside-moving' }; Start-Sleep 3; Shot 'n-inside'
Drag 372 595 145 { Shot 'n-front-moving' }; Start-Sleep 3; Shot 'n-front'
Note 'Processor for both ways' ('{0:N1} s' -f ((Get-Process -Id $run.Id).CPU - $cpu))
Drag 595 380 145; Start-Sleep 3; Drag 590 470 201; Start-Sleep 2; Shot 'n-mist'
$was = Log 'desktop layer:'; Large 73 34; Await 'Cut again and on the desktop after' 40 { (Log 'my1: cut at') -ge 1 -and (Log 'desktop layer:') -gt $was }
if (!(Select-String '^picture my1$' "$data\settings.txt" -Quiet)) { $bad += 'it was not saved' }
Start-Sleep 2; Shot 'n-saved'; if ([U]::FindWindow('NoonBackgrounds', 'Noon') -ne [IntPtr]::Zero -or ![U]::IsWindowVisible([U]::FindWindow('NoonSettings', 'Noon'))) { $bad += 'saving did not lead back to the settings' }
Keys 0x1B; Start-Sleep 2; Shot 'n-desktop'
Start-Sleep 26; Note 'Resting with it' (Mem $run.Id)

# Windows' own wallpaper with the clock in it.
[W]::SystemParametersInfo(20, 0, "$mine\wren.jpg", 3) | Out-Null; Start-Sleep 2
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 445 203; Start-Sleep 2; Shot 'n-windows-plain'; Pref 388 181; Start-Sleep 2; Large 365 135; Shot 'n-switch'
Await 'In the wallpaper after' 60 { Test-Path "$data\pictures\my.follow" }; Start-Sleep 5; Shot 'n-switched'; Large 73 34; Start-Sleep 3; if (!(Select-String '^into-windows on$' "$data\settings.txt" -Quiet) -or !(Select-String '^picture own$' "$data\settings.txt" -Quiet)) { $bad += 'the clock is not kept in the wallpaper' }; Shot 'n-list'; Keys 0x1B; Start-Sleep 2; Shot 'n-windows'
Start-Sleep 26; Note 'Resting, in the wallpaper' (Mem $run.Id)
# Windows shows another one while Noon is closed.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
[W]::SystemParametersInfo(20, 0, "$mine\lake.jpg", 3) | Out-Null; Start-Sleep 1
$run = Start-Process $noon '--startup' -PassThru; Await 'The new wallpaper after' 60 { (Get-Content "$data\pictures\my.follow" -Raw) -match 'lake\.jpg' }
Start-Sleep 6; Shot 'n-windows-new'; if (Test-Path "$data\pictures\my2.pack") { $bad += 'the one before stayed' }
Start-Sleep 24; Note 'Resting after a new start' (Mem $run.Id)

# The user's own list: from the settings by the bookmark, and from the editor. Then the backgrounds of the list, one after the other, every minute.
function Kept($line) { [bool](Select-String "^$line`$" "$data\pictures\kept.list" -Quiet -ErrorAction SilentlyContinue) }
function Is($id) { [bool](Select-String "^picture $id`$" "$data\settings.txt" -Quiet) }
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Shot 'r-all'
Pref 80 179; Await 'A picture of the user in the list after' 30 { Kept '4 -' }
Pref 419 278; Await 'One of ours in the list after' 30 { Kept '5 dawn' }; Shot 'r-kept'
Pref 387 278; Start-Sleep 4; Large 162 218; Large 206 34; Shot 'r-saving'; Await 'From the editor in the list after' 30 { Kept '6 dawn' }; Start-Sleep 1; Shot 'r-editor'
if ((Get-Content "$data\desks\my6.txt" -Raw) -eq (Get-Content "$data\desks\my5.txt" -Raw)) { $bad += 'what was done in the editor is not in the list' }; if (Test-Path "$data\desks\dawn.txt") { $bad += 'the background it was made of was changed too' }
Large 73 34; Await 'And on the desktop after' 20 { Is 'my6' }; Start-Sleep 2
Pref 336 130; Shot 'r-list'; Pref 219 86; Start-Sleep 1; Pref 61 200; foreach ($i in 1..6) { Pref 195 144 }; Shot 'r-turns'
if (!(Select-String '^changes on$' "$data\settings.txt" -Quiet) -or !(Select-String '^changes-every 1$' "$data\settings.txt" -Quiet) -or !(Select-String '^changes-only-mine on$' "$data\settings.txt" -Quiet)) { $bad += 'how they change is not kept' }
Keys 0x1B; Start-Sleep 1; $was = Log 'desktop layer:'; Await 'Another one by itself after' 75 { !(Is 'my6') }; Await 'On the desktop after' 15 { (Log 'desktop layer:') -gt $was }; if (!(Is 'my4')) { $bad += 'it is not the next one of the list' }; Start-Sleep 1; Shot 'r-turned'
$cpu = (Get-Process -Id $run.Id).CPU; Await 'And the one after it' 75 { Is 'my5' }; Start-Sleep 2; Shot 'r-turned-2'; Note 'Processor for a minute with a change' ('{0:N2} s' -f ((Get-Process -Id $run.Id).CPU - $cpu))
# One that is left out, one that is taken off, and all of it after a new start.
Start-Process $noon; Start-Sleep 2; Page 'desktop'; Pref 504 305; Start-Sleep 1; Shot 'r-left-out'; if (!(Select-String '^out my4$' "$data\changes.txt" -Quiet)) { $bad += 'the first of the list was not left out' }
Pref 80 305; if (!(Kept '6 dawn')) { $bad += 'one press on the bin was enough' }; Pref 80 305; Start-Sleep 1; Shot 'r-taken-off'; if ((Kept '6 dawn') -or (Test-Path "$data\desks\my6.txt")) { $bad += 'the last of the list was not taken off' }
Pref 504 305; Keys 0x1B; Start-Sleep 25; Note 'Resting, with backgrounds that change' (Mem $run.Id)
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close with the list' }
$now = "$((Select-String '^picture ' "$data\settings.txt").Line)"; $run = Start-Process $noon '--startup' -PassThru; Await 'After a new start another one after' 90 { "$((Select-String '^picture ' "$data\settings.txt").Line)" -ne $now }; Start-Sleep 3; Shot 'r-again'
if (!(Kept '4 -') -or !(Kept '5 dawn')) { $bad += 'the list did not stay' }
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
Copy-Item "$data\log.txt" "$Out/own-log.txt"; Get-Content "$data\log.txt"
Start-Process $noon '--uninstall', '--quiet' -Wait
# The background is part of the design and stays with it. What was fetched does not.
if (Test-Path "$data\pictures\depth.bin") { $bad += 'what tells near from far stayed after uninstalling' }
if (!(Kept '5 dawn') -or !(Test-Path "$data\pictures\my4.pack")) { $bad += 'the list is gone' }
if (!(Test-Path "$data\pictures\my1.pack") -or !(Test-Path "$data\desks\my1.txt")) { $bad += 'the design with the own picture is gone' }
foreach ($n in 'mesa', 'wren', 'lake') { if (!(Test-Path "$mine\$n.jpg")) { $bad += "the user's own file $n is gone" } }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
