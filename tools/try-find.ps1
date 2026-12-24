# The search, on a real Windows: opened by the shortcut, programs and their pictures, files from the index of Windows, a sum, a timer, a page of the settings.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/find.txt" -Append }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 20 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Say($words) { foreach ($c in $words.ToUpper().ToCharArray()) { Keys ([byte]$c); Start-Sleep -Milliseconds 25 } }
function Hear { @(Get-CimInstance Win32_Process -Filter "Name='Noon.exe'" | Where-Object { $_.CommandLine -match '--find' }) }
function Open { Keys 0x11, 0x12, 0x20; Start-Sleep -Milliseconds 900 }
function Front { $h = [U]::GetForegroundWindow(); (Get-Process | Where-Object { $_.MainWindowHandle -eq $h } | Select-Object -First 1).ProcessName }

# Files to find. The index of Windows is not on by itself on this machine.
$mine = "$env:USERPROFILE\Documents\Work"; New-Item -ItemType Directory -Force $mine | Out-Null
foreach ($f in 'budget plan 2027.txt', 'Holiday budget.txt', 'other.txt') { Set-Content "$mine\$f" 'x' }
try { Set-Service WSearch -StartupType Automatic; Start-Service WSearch; Note 'Index of Windows' (Get-Service WSearch).Status } catch { Note 'Index of Windows' "$_" }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting, never searched' (Mem $run.Id)
$note = Start-Process notepad -PassThru; Start-Sleep 3; $was = [U]::GetForegroundWindow()

Keys 0x11, 0x12, 0x20; Await 'Open after' 3 { Dark $mid 6 }; Start-Sleep -Milliseconds 300; Shot 's-first'; Start-Sleep 2; Shot 's-empty'
Note 'While it is open' (Mem $run.Id); $h = Hear; if ($h.Count -eq 1) { Note 'The short second one' (Mem $h[0].ProcessId) } else { $bad += "$($h.Count) second ones" }
Keys 0x1B; Start-Sleep 1; if ((Hear).Count) { $bad += 'the second one stayed' }; if ([U]::GetForegroundWindow() -ne $was) { $bad += "Escape did not give the keyboard back, but to $(Front)" }

# A program: found by the beginning of its name, opened by Enter.
Open; Say 'calc'; Start-Sleep 1; Shot 's-program'; Keys 0x1B; Start-Sleep 1
$old = @(Get-Process mspaint, wordpad, charmap, magnify, regedit -ErrorAction SilentlyContinue).Count
Open; Say 'character'; Start-Sleep 1; Shot 's-charmap'; Keys 0x0D; $seen = ''; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 1600) { $f = [U]::What([U]::GetForegroundWindow()); if ($f -ne $seen) { $seen = $f; Note 'Front' "$($t.ElapsedMilliseconds) ms $f" }; Start-Sleep -Milliseconds 5 }; Await 'A program opened after' 8 { (Get-Process charmap -ErrorAction SilentlyContinue).MainWindowHandle }; Start-Sleep 1; Note 'In front' (Front); if ((Front) -ne 'charmap') { $bad += 'the program did not come to the front' }; Shot 's-opened'
Stop-Process -Name charmap -ErrorAction SilentlyContinue; Start-Sleep 1

# A sum goes to the clipboard, a timer runs, a page of the settings opens.
Open; Say '15'; Keys 0x10, 0x35; Say ' of 240'; Start-Sleep -Milliseconds 600; Shot 's-sum'; Keys 0x0D; Start-Sleep 1; Shot 's-copied'; $c = [System.Windows.Forms.Clipboard]::GetText(); Note 'The sum' $c; if ($c -ne '36') { $bad += "the sum is $c" }
Start-Sleep 2; Open; Say 'bluetooth'; Start-Sleep 1; Shot 's-windows'; Keys 0x1B; Start-Sleep 1
Open; Say 'display'; Start-Sleep 1; Shot 's-display'; Keys 0x0D; Await 'The settings of Windows after' 15 { Get-Process SystemSettings -ErrorAction SilentlyContinue }; Start-Sleep 3; Shot 's-settings'; Stop-Process -Name SystemSettings -Force -ErrorAction SilentlyContinue; Start-Sleep 1

# Files. The index needs time until it knows a new one.
if ((Get-Service WSearch -ErrorAction SilentlyContinue).Status -eq 'Running') {
  $db = New-Object -ComObject ADODB.Connection; $t = [Diagnostics.Stopwatch]::StartNew(); $n = 0
  while ($n -lt 2 -and $t.Elapsed.TotalSeconds -lt 90) {
    Start-Sleep 2
    try { if ($db.State -eq 0) { $db.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows'") }; $r = $db.Execute("SELECT System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND CONTAINS(System.FileName, '`"budget*`"')"); $n = 0; while (!$r.EOF) { $n++; $r.MoveNext() } } catch { $e = "$_" }
  }
  Note 'Windows knows the files after' "$([int]$t.Elapsed.TotalSeconds) s ($n) $e"
  Open; Say 'budget'; Start-Sleep 2; Shot 's-files'; Note 'The second one after files' (Mem (Hear)[0].ProcessId); Keys 0x0D
  Await 'A file opened after' 8 { @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'budget' }).Count -gt 0 }; Start-Sleep 1; Shot 's-file'
  Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'budget' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
Open; Say 'qqzz'; Start-Sleep 1; Shot 's-none'; Keys 0x1B; Start-Sleep 1

# A colour from the screen: the point under the mouse, in words on the clipboard, and three ways to write it.
function Hex($x, $y) { $i = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x, $y, 0, 0, $i.Size); $c = $i.GetPixel(0, 0); $g.Dispose(); $i.Dispose(); '#{0:X2}{1:X2}{2:X2}' -f $c.R, $c.G, $c.B }
function Copied { [System.Windows.Forms.Clipboard]::GetText() }
$note = Get-Process notepad -ErrorAction SilentlyContinue; $note | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1
Point 420 640; Start-Sleep 1; $c = Hex 420 640; Keys 0x11, 0x12, 0x43; Await 'The glass after' 3 { [U]::IsWindowVisible([U]::FindWindow('NoonLens', 'Noon')) }; Start-Sleep -Milliseconds 700; Shot 's-glass'
foreach ($i in 0..30) { Point (420 + $i * 12) (640 - $i * 3); Start-Sleep -Milliseconds 10 }; Start-Sleep -Milliseconds 200; Shot 's-glass-moved'; Point 420 640; Start-Sleep -Milliseconds 200; Click
Await 'The colour taken after' 3 { (Copied) -match '^#' }; Note 'The colour' "$c, taken $(Copied)"; if ((Copied) -ne $c) { $bad += "$c was taken as $(Copied)" }
Start-Sleep 1; Shot 's-colour'; Point ($mid - 60) 80; Start-Sleep 1; Click; Start-Sleep -Milliseconds 300; Note 'As RGB' (Copied); if ((Copied) -notmatch '^rgb\(') { $bad += "RGB was copied as $(Copied)" }; Shot 's-rgb'
Point $mid 700; Start-Sleep 2; if (Dark $mid 60) { $bad += 'the colour stayed open' }
Keys 0x11, 0x12, 0x43; Start-Sleep 1; Note 'While a colour is chosen' (Mem $run.Id); Keys 0x1B; Start-Sleep -Milliseconds 500; if ([U]::FindWindow('NoonLens', 'Noon') -ne [IntPtr]::Zero) { $bad += 'Escape did not end the glass' }

# The settings of it, and the shortcut when it is off.
Start-Process $noon; Start-Sleep 3; Page 'search'; Shot 's-page'; Pref 63 106; Shot 's-off'; Keys 0x1B; Start-Sleep 1
if (!(Select-String '^search off$' "$data\settings.txt" -Quiet)) { $bad += 'it was not turned off' }
Open; Start-Sleep 1; Shot 's-island'; if ((Hear).Count) { $bad += 'it searches although it is off' }; Keys 0x1B; Start-Sleep 1
Start-Process $noon; Start-Sleep 3; Page 'search'; Pref 63 106; Keys 0x1B; Start-Sleep 1

# The mouse while it opens, and long after.
$slow = 0; foreach ($k in 1..3) { Keys 0x11, 0x12, 0x20; foreach ($i in 1..40) { $t = [Diagnostics.Stopwatch]::StartNew(); Point (500 + $i * 5) 500; $slow = [Math]::Max($slow, $t.Elapsed.TotalMilliseconds); Start-Sleep -Milliseconds 10 }; Keys 0x1B; Start-Sleep -Milliseconds 500 }
Note 'The slowest move of the mouse while it opens' ('{0:N2} ms' -f $slow)
Point $mid 700; Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 10; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 10 * 100))
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
Copy-Item "$data\log.txt" "$Out/find-log.txt"; Get-Content "$data\log.txt"
if (Select-String 'budget|charac|qqzz' "$data\log.txt" -Quiet) { $bad += 'what was searched is in the log' }
if ($bad.Count) { "FAILED: $($bad -join '; ')"; exit 1 } else { 'All good.' }
