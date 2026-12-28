# A background for each of two screens. There is one screen here, so Noon takes its halves for two.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$tall = $false
$Out = (Resolve-Path $Out).Path; $env:NOON_TWO = '1'
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/two.txt" -Append }
# Colours of some places of one half, below the clock and below the window of the settings.
function Half($x) {
  $i = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($i)
  $r = foreach ($k in 0..5) { $g.CopyFromScreen($x + 80 * $k, 920 + 14 * $k, 0, 0, $i.Size); $c = $i.GetPixel(0, 0); $c.R; $c.G; $c.B }
  $g.Dispose(); $i.Dispose(); $r -join ' '
}
# Windows itself draws its wallpaper a little differently once it has a window of its own, along its lines by six shades.
function Near($a, $b) { $a = -split $a; $b = -split $b; !(0..17 | Where-Object { [Math]::Abs([int]$a[$_] - [int]$b[$_]) -gt 12 }) }
function Same($name, $x, $as) { if (!(Near (Half $x) $as)) { $script:bad += $name } }
function Changed($name, $x, $from) { if (Near (Half $x) $from) { $script:bad += $name } }
$left = 200; $right = 1160
# The empty desktop, once nothing moves on it any more.
$t = [Diagnostics.Stopwatch]::StartNew()
do { (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2; $plain = (Half $left), (Half $right); Start-Sleep 2 } while (!((Near (Half $left) $plain[0]) -and (Near (Half $right) $plain[1])) -and $t.Elapsed.TotalSeconds -lt 40)
Shot 'two-plain'
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 9
$main = Half $left; Changed 'the main screen has no background' $left $plain[0]; Same 'the second screen changed without being asked' $right $plain[1]
# The second screen, and a background for it.
Start-Process $noon; Start-Sleep 3; Page 'desktop'; Pref 324 129; Shot 'two-page'; Pref 105 404; Start-Sleep 6; Keys 0x1B; Start-Sleep 2; Shot 'two-both'
$second = Half $right; Changed 'the second screen did not change' $right $plain[1]; Same 'the main screen changed too' $left $main
# Windows says that something about the screens is new: both stay.
foreach ($k in 1..3) { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x7E, 0, 0) | Out-Null; Start-Sleep 1 }
Same 'the main screen lost its background' $left $main; Same 'the second screen lost its background' $right $second
Start-Sleep 10; Note 'Memory at rest with both' (Mem $run.Id); Note 'Processor at rest with both' ('{0:N3}% of one core' -f [U]::Busy($run, 15))
# The same after a new start.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
Start-Sleep 2; Same 'the main screen was not given back' $left $plain[0]; Same 'the second screen was not given back at the end' $right $plain[1]
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 9; Shot 'two-again'
Same 'after a new start the main screen is another' $left $main; Same 'after a new start the second screen is another' $right $second
# Another one for the main screen, then the second one is turned off.
Start-Process $noon; Start-Sleep 3; Page 'desktop'; Pref 274 404; Start-Sleep 6; Shot 'two-other'; Changed 'the main screen did not change' $left $main; Same 'the second screen changed too' $right $second; $main = Half $left
# One press for both, and again another one for the main screen.
Pref 324 129; Pref 76 130; Start-Sleep 6; Shot 'two-every'; Same 'the main screen did not take the background of the second' $left $second; Same 'the second screen lost its background to the other' $right $second
Pref 456 130; Pref 274 404; Start-Sleep 6; Changed 'the main screen did not change after all' $left $second; $main = Half $left
Pref 324 129; Pref 502 86; Start-Sleep 3; Keys 0x1B; Start-Sleep 2; Shot 'two-off'; Same 'the second screen was not given back' $right $plain[1]; Same 'the main screen went with it' $left $main
Get-Content "$data\log.txt"; Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
