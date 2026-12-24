# On a real Windows: the mountain that goes through the day, and the clock on the whole screen while nobody is there.
# With --soon, minutes of waiting are seconds.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
Add-Type -Namespace N -Name K -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint f);'
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/idle.txt" -Append }
function Set-Set($k, $v) { $f = "$data\settings.txt"; if (!(Test-Path $f)) { Set-Content $f "language he" }; $t = @(Get-Content $f | Where-Object { $_ -notlike "$k *" }) + "$k $v"; Set-Content $f $t }
function Stop-Noon { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $script:bad += 'it did not close' } }
function There { $h = [U]::FindWindow('NoonIdle', 'Noon'); $h -ne [IntPtr]::Zero -and [U]::IsWindowVisible($h) }
# Waits until it comes, or is gone; how long that took.
function Until($there, $ms, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while ((There) -ne $there -and $t.ElapsedMilliseconds -lt $ms) { Start-Sleep -Milliseconds 15 }; if ($t.ElapsedMilliseconds -ge $ms) { $script:bad += $what }; "$($t.ElapsedMilliseconds) ms" }
function Nudge { [U]::mouse_event(1, 40, 25, 0, 0) }
# The mean of a part of the screen, red green blue.
function Mean($x, $y, $w, $h) {
  $i = New-Object System.Drawing.Bitmap $w, $h; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x, $y, 0, 0, $i.Size); $g.Dispose()
  $s = 0, 0, 0; $n = 0; for ($a = 0; $a -lt $w; $a += 20) { for ($b = 0; $b -lt $h; $b += 20) { $c = $i.GetPixel($a, $b); $s[0] += $c.R; $s[1] += $c.G; $s[2] += $c.B; $n++ } }; $i.Dispose(); $s | ForEach-Object { [int]($_ / $n) }
}

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 4; Stop-Noon

# Day, evening and night, by moving the clock of the computer; and back to the right time whatever happens.
# The services that set the clock right would do so in the middle.
$clocks = Get-Service vmictimesync, w32time -ErrorAction SilentlyContinue | Where-Object Status -eq 'Running'; $clocks | Stop-Service -Force
$real = Get-Date; $since = [Diagnostics.Stopwatch]::StartNew()
Set-Set 'picture' 'hours'
try {
  $day = (Get-Date).ToUniversalTime().Date
  $to = { param($h) Set-Date ($day.AddHours($h).ToLocalTime()) | Out-Null }
  & $to 10; $run = Start-Process $noon '--startup', '--soon' -PassThru; Start-Sleep 14; Shot 'h-day'; $m = Mean 100 100 1700 300; Note 'Sky by day' "$m"; Note 'Memory' (Mem $run.Id)
  & $to 4.62; Start-Sleep 9; Shot 'h-dawn'; $d = Mean 100 100 1700 300; Note 'Sky at sunrise' "$d"
  $cpu = (Get-Process -Id $run.Id).CPU; & $to 22; Start-Sleep 9; Shot 'h-night'; $n = Mean 100 100 1700 300; Note 'Sky at night' "$n"; Note 'Processor for one step, seconds' ('{0:N2}' -f ((Get-Process -Id $run.Id).CPU - $cpu))
  if ($n[2] * 2 -gt $m[2]) { $bad += 'the night is not darker than the day' }; if (("$m" -eq "$d") -or ("$n" -eq "$d")) { $bad += 'the sunrise looks like another hour' }
  Start-Sleep 14; Note 'Memory after the steps' (Mem $run.Id); Stop-Noon
} finally { Set-Date ($real + $since.Elapsed) | Out-Null; $clocks | Start-Service }

# The settings page, and the button that shows it now. A hand that comes brings the settings back.
$run = Start-Process $noon '--startup', '--soon' -PassThru; Start-Sleep 4
Start-Process $noon; Start-Sleep 3; Page 'idle'; Shot 'i-page'; Pref 275 288; Shot 'i-cards'
Pref 65 446; Note 'Comes after the button' (Until $true 3000 'the button does not show it'); Start-Sleep 2; Shot 'i-flip'; $cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 5; Note 'Processor with the cards' ('{0:N1}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 5 * 100)); Note 'Memory with the cards' (Mem $run.Id)
$t = 0..23 | ForEach-Object { Mean 1260 600 160 200 | Out-String; Start-Sleep -Milliseconds 45 } | Sort-Object -Unique; Note 'Pictures of the seconds in a second' $t.Count
Nudge; Note 'Gone after a move' (Until $false 2000 'a move does not send it away'); Start-Sleep 1; Shot 'i-back'
if (Select-String '^waiting on$' "$data\settings.txt" -Quiet) { $bad += 'it is on without being asked for' }
Pref 63 104; foreach ($l in 'waiting on', 'waiting-after 5', 'waiting-look cards', 'waiting-moves on') { if (!(Select-String "^$l`$" "$data\settings.txt" -Quiet)) { $bad += "'$l' is not in the settings" } }
Keys 0x1B; Start-Sleep 1; Stop-Noon

# By itself, while a program waits for words: the key that wakes the computer is not for that program, and it has the keyboard again afterwards.
Set-Set 'waiting-look' 'sun'; $file = "$Out/typed.txt"; '' | Set-Content $file
# Without a console, and not as a hidden process: Windows would hide its first window too.
$start = [Diagnostics.ProcessStartInfo]::new('powershell.exe', "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\board.ps1`" -Out `"$Out`" -From `"$Out`""); $start.CreateNoWindow = $true; $start.UseShellExecute = $false; $pad = [Diagnostics.Process]::Start($start)
for ($i = 0; $i -lt 60 -and ($w = [U]::FindWindow($null, 'Board')) -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250 }; Start-Sleep 1; $r = New-Object U+R; [U]::GetWindowRect($w, [ref]$r) | Out-Null; Point ($r.l + 300) ($r.t + 300); Click; Start-Sleep 1; Say 'one'
$run = Start-Process $noon '--startup', '--soon' -PassThru; Start-Sleep 1; Nudge
Note 'Comes by itself after' (Until $true 12000 'it does not come by itself'); Start-Sleep 2; Shot 'i-sun'; Note 'In front' ([U]::What([U]::GetForegroundWindow()))
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 12; Note 'Processor with the sun' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 12 * 100)); Note 'Memory with the sun' (Mem $run.Id)
if (!(There)) { $bad += 'it left by itself' }
Keys 0x42; Note 'Gone after a key' (Until $false 2000 'a key does not send it away'); Start-Sleep 1; Say 'two'; Start-Sleep 1; $typed = (Get-Content $file -Raw).Trim(); Note 'Written' $typed; if ($typed -ne 'onetwo') { $bad += "the program got '$typed'" }; Shot 'i-after'

# Not while a program keeps the screen on, as films and calls do; and it comes when that is over.
[N.K]::SetThreadExecutionState([uint32]'0x80000002') | Out-Null; Nudge; Start-Sleep 9; if (There) { $bad += 'it came during a film' }
[N.K]::SetThreadExecutionState([uint32]'0x80000000') | Out-Null; Note 'After the film' (Until $true 12000 'it does not come after a film'); Nudge; Until $false 2000 'it stayed' | Out-Null
Stop-Process -Id $pad.Id; Set-Set 'waiting-look' 'plain'; Stop-Noon; $run = Start-Process $noon '--startup', '--soon' -PassThru; Start-Sleep 9; Shot 'i-plain'; Nudge; Stop-Noon
# Without it, as it is for most: nothing comes, and as little memory as ever.
Set-Set 'waiting' 'off'; $run = Start-Process $noon '--startup', '--soon' -PassThru; Nudge; Start-Sleep 28; if (There) { $bad += 'it came although it is off' }; Note 'Resting without it' (Mem $run.Id)
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
Copy-Item "$data\log.txt" "$Out/idle-log.txt"; Get-Content "$data\log.txt" | Select-Object -Last 60
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
