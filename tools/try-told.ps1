# What other programs and Windows tell, on a real Windows: messages, codes, who uses the camera, the microphone, the brightness.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/told.txt" -Append }
$told = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$asked = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore'
# What it takes at rest. Too much, and it says which of the threads.
function Rested($what) {
  $p = Get-Process -Id $run.Id; $cpu = $p.CPU; $of = @{}; foreach ($x in $p.Threads) { $of[$x.Id] = $x.TotalProcessorTime.TotalMilliseconds }; Start-Sleep 8; $p = Get-Process -Id $run.Id; $v = ($p.CPU - $cpu) / 8 * 100
  Note $what ('{0:N2}% of one core' -f $v); if ($v -lt 15) { return }
  $script:bad += "${what}: busy"; foreach ($x in $p.Threads) { $d = $x.TotalProcessorTime.TotalMilliseconds - $of[$x.Id]; if ($d -gt 50) { Note '  a thread' ('{0} {1:N0} ms, priority {2}, {3} {4}' -f $x.Id, $d, $x.CurrentPriority, $x.ThreadState, $x.WaitReason) } }
}
function Banner { (Get-ItemProperty $told -ErrorAction SilentlyContinue).ShowBanner }
function Allow($v) { foreach ($k in "$asked\userNotificationListener", "$asked\userNotificationListener\NonPackaged") { New-Item $k -Force -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty $k Value $v } }
# Raises a message in the name of PowerShell and does not wait for it.
function Toast($t, $b) { Remove-Item "$Out/at.txt" -ErrorAction SilentlyContinue; Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot/toast.ps1`" -Title `"$t`" -Body `"$b`"" -WindowStyle Hidden -RedirectStandardOutput "$Out/at.txt" }
# Waits for the island to come, and tells how long after the message was sent.
function Comes($what, $name) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(Dark $mid 6) -and $t.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 10 }
  $now = [DateTime]::UtcNow.Ticks
  if ($t.ElapsedMilliseconds -ge 9000) { $script:bad += "${what}: did not come" } else { Start-Sleep -Milliseconds 700; $at = Get-Content "$Out/at.txt" -ErrorAction SilentlyContinue | Select-Object -First 1; if ($at) { Note "$what after" ('{0:N0} ms' -f (($now - [long]$at) / 10000)) } }
  Shot $name
}
function Goes($what, $seconds) { $t = [Diagnostics.Stopwatch]::StartNew(); while ((Dark $mid 12) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 30 }; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: did not leave" } }
# The build machines ask not to be disturbed. The button for that has the focus when the notification centre opens.
Keys 0x5B, 0x4E; Start-Sleep 3; Keys 0x20; Start-Sleep 1; Keys 0x5B, 0x4E; Start-Sleep 1
Allow 'Allow'
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 10; Note 'Resting, listening' (Mem $run.Id)

# On a new computer nobody has told anything yet. Only here, then: it looks once for those who do, and not without end.
Start-Process $noon; Start-Sleep 3; Page 'messages'; Pref 63 230; Start-Sleep 2; Shot '9-nobody'; Keys 0x1B; Start-Sleep 14; Rested 'Processor when nobody told anything and only here is on'
Start-Process $noon; Start-Sleep 2; Page 'messages'; Pref 63 230; Start-Sleep 1; Keys 0x1B; Point $mid 700; Start-Sleep 2

# One message, and a click on it that opens the program that wrote.
Toast 'נועה לוי' 'הגעתי מוקדם, אני בבית הקפה למטה. לקחת לך משהו או לחכות שתרד?'; Comes 'A message' '9-message'
$had = @(Get-Process powershell -ErrorAction SilentlyContinue).Count; Point ($mid + 60) 40; Start-Sleep -Milliseconds 300; Click; Point $mid 700
$t = [Diagnostics.Stopwatch]::StartNew(); while (@(Get-Process powershell -ErrorAction SilentlyContinue).Count -le $had -and $t.ElapsedMilliseconds -lt 6000) { Start-Sleep -Milliseconds 50 }
Note 'Its program opened after' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge 6000) { $bad += 'a click on a message opened nothing' }
Start-Sleep 1; Shot '9-opened'; Get-Process powershell -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; Goes 'the opened message' 4
# A code to copy.
[System.Windows.Forms.Clipboard]::Clear()
Toast 'הבנק שלך' 'קוד הכניסה: 482 913'; Comes 'A code' '9-code'
Point ($mid - 120) 42; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 400; Shot '9-copied'; $c = [System.Windows.Forms.Clipboard]::GetText(); Note 'On the clipboard' $c; if ($c -ne '482913') { $bad += "the clipboard holds '$c'" }
Point $mid 700; Goes 'the copied code' 4
# Several in a row become one.
Toast 'עומר' 'אני בדרך'; Start-Sleep -Milliseconds 300; Toast 'נועה לוי' 'מחכה לכם'; Start-Sleep -Milliseconds 300; Toast 'קבוצת הבניין' 'יש חבילה בכניסה'; Comes 'Several' '9-first'; Start-Sleep 2; Shot '9-several'
Goes 'several messages' 12; Note 'Just after the messages, not at rest yet' (Mem $run.Id)

# Who uses the microphone and the camera, as Windows writes it down.
$who = 'NonPackaged\C:#Program Files#Zoom#bin#Zoom.exe'; $start = [DateTime]::UtcNow.ToFileTimeUtc()
foreach ($k in 'microphone', 'webcam') { New-Item "$asked\$k\$who" -Force | Out-Null; New-ItemProperty "$asked\$k\$who" LastUsedTimeStart -Value $start -PropertyType QWord -Force | Out-Null; New-ItemProperty "$asked\$k\$who" LastUsedTimeStop -Value 0 -PropertyType QWord -Force | Out-Null }
Remove-Item "$Out/at.txt" -ErrorAction SilentlyContinue; Comes 'The camera' '9-camera'; Goes 'the word about the camera' 6; Start-Sleep 1; Shot '9-dot'
if (!(Dark ($mid + 72) 1)) { $bad += 'no dot while the camera is in use' }
Point ($mid + 72) 6; Start-Sleep -Milliseconds 900; Shot '9-dot-hover'; if (!(Dark ($mid - 80) 12)) { $bad += 'the dot does not say who' }; Point $mid 700
foreach ($k in 'microphone', 'webcam') { Set-ItemProperty "$asked\$k\$who" LastUsedTimeStop ([DateTime]::UtcNow.ToFileTimeUtc()) }; Start-Sleep 3
if (Dark ($mid + 72) 1) { $bad += 'the dot stayed'; Shot '9-dot-stayed'; Get-ItemProperty "$asked\webcam\$who", "$asked\microphone\$who" | Format-List LastUsed*; Start-Sleep 4; Shot '9-dot-stayed-later' }; foreach ($k in 'microphone', 'webcam') { Remove-Item "$asked\$k\$who" -Recurse }
# This machine has no microphone, and its screen has no brightness: the island says so.
Keys 0x11, 0x12, 0x4D; Alert 'microphone'; Goes 'the microphone' 6
Point $mid 1; [U]::keybd_event(0x11, 0, 0, 0); Start-Sleep -Milliseconds 120; [U]::mouse_event(0x800, 0, 0, 120, 0); Start-Sleep -Milliseconds 60; [U]::keybd_event(0x11, 0, 2, 0); Point $mid 700; Alert 'brightness'; Goes 'the brightness' 6

# Windows' own window for messages: off only while the island shows them.
Start-Process $noon; Start-Sleep 3; Page 'messages'; Shot '9-page'; Pref 63 230; Start-Sleep 3; Shot '9-page-only-here'
Note 'Banner of Windows while only here' "$(Banner)"; if ((Banner) -ne 0) { $bad += 'the window of Windows was not turned off' }
Keys 0x1B; Start-Sleep 1; Toast 'רק כאן' 'בלי החלונית של Windows'; Comes 'A message only here' '9-only-here'; Goes 'the message only here' 9
# From one program nothing more.
Start-Process $noon; Start-Sleep 2; Page 'messages'; Pref 400 318; Start-Sleep 1; Shot '9-page-one-off'; if ($null -ne (Banner)) { $bad += 'a program that is off stays silent in Windows too' }
Keys 0x1B; Start-Sleep 1; Toast 'לא באי' 'רק של Windows'; Start-Sleep 4; if (Dark $mid 6) { $bad += 'a program that is off still shows' }; Shot '9-one-off'
Start-Process $noon; Start-Sleep 2; Page 'messages'; Pref 400 318; Start-Sleep 1; if ((Banner) -ne 0) { $bad += 'turned on again, but the window of Windows came back' }; Keys 0x1B

# At rest, long after.
Point $mid 700; Start-Sleep 16; Note 'Resting at the end' (Mem $run.Id)
Rested 'Processor at rest'
# Windows writes there without end, or a look writes there itself: that must not keep the processor busy.
$t = [Diagnostics.Stopwatch]::StartNew(); $cpu = (Get-Process -Id $run.Id).CPU; $n = 0; while ($t.ElapsedMilliseconds -lt 12000) { $n++; Set-ItemProperty "$asked\webcam" Noon-check $n; Set-ItemProperty (Split-Path (Split-Path (Split-Path $told))) Noon-check $n }
$cpu = ((Get-Process -Id $run.Id).CPU - $cpu) / 12 * 100; Note "While Windows writes $n times in 12 seconds" ('{0:N1}% of one core' -f $cpu); if ($cpu -gt 8) { $bad += 'it is kept busy by what Windows writes' }
Remove-ItemProperty "$asked\webcam" Noon-check; Remove-ItemProperty (Split-Path (Split-Path (Split-Path $told))) Noon-check; Start-Sleep 4; Rested 'Processor at rest again' Note 'Threads' (Get-Process -Id $run.Id).Threads.Count
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
if ($null -ne (Banner)) { $bad += 'the window of Windows stayed off after Noon closed' }
# Cut off in the middle, it is put right when Noon is removed.
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 6; if ((Banner) -ne 0) { $bad += 'only here is forgotten after a start' }; $run.Kill(); Start-Sleep 1; Copy-Item "$data\messages.txt" "$Out/" -ErrorAction SilentlyContinue; Copy-Item "$data\log.txt" "$Out/told-log.txt"; Get-Content "$data\log.txt"
Start-Process $noon '--uninstall', '--quiet' -Wait; if ($null -ne (Banner)) { $bad += 'the window of Windows stayed off after Noon was removed' }
Remove-Item "$Out/at.txt" -ErrorAction SilentlyContinue
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
