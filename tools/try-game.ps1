# Game mode on a real Windows: a stand-in for a game fills the screen, Noon makes way, and comes back when it closes.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/game.txt" -Append }
$dir = "$env:TEMP\steamapps\common\Try"; New-Item -ItemType Directory -Force $dir | Out-Null
@'
using System; using System.Drawing; using System.Windows.Forms;
static class P { [STAThread] static void Main() { var f = new Form { FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Bounds = Screen.PrimaryScreen.Bounds, BackColor = Color.FromArgb(120, 40, 60), Text = "Try" }; f.Shown += (s, e) => f.Activate(); Application.Run(f); } }
'@ | Set-Content "$dir\game.cs"
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:"$dir\trygame.exe" "$dir\game.cs"
Copy-Item "$dir\trygame.exe" "$env:TEMP\tryfilm.exe"
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
function Now { Get-CimInstance Win32_Process -Filter "Name='Noon.exe'" }
function Resting { @(Now | Where-Object { $_.CommandLine -match '--game ' }).Count -gt 0 }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 40 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 6
# A film fills the screen too, and nothing should happen.
$film = Start-Process "$env:TEMP\tryfilm.exe" -PassThru; Start-Sleep 6
if (Resting) { $bad += 'a film was taken for a game' }
$film.Kill(); Start-Sleep 2
$game = Start-Process "$dir\trygame.exe" -PassThru
Await 'The word about game mode after' 8 { Dark $mid 6 }; Start-Sleep -Milliseconds 500; Shot '7-word'
Await 'Only the icon is left after' 8 { Resting }; Start-Sleep 7; Shot '7-game'
if (@(Now).Count -ne 1) { $bad += "$(@(Now).Count) processes in game mode" }
$id = (Now).ProcessId; $cpu = (Get-Process -Id $id).CPU
Note 'In game mode' (Mem $id)
Note 'Threads' (Get-Process -Id $id).Threads.Count
Start-Sleep 5; Note 'Processor in game mode' ('{0:N2}% of one core' -f (((Get-Process -Id $id).CPU - $cpu) / 5 * 100))
$game.Kill(); Await 'Back after the game in' 8 { (@(Now).Count -eq 1) -and !(Resting) -and (Dark $mid 6) }; Start-Sleep -Milliseconds 600; Shot '7-back'
Start-Sleep 4
# By hand, and back by hand.
Keys 0x11, 0x12, 0x47; Await 'By hand after' 8 { Resting }; Start-Sleep 1
Keys 0x11, 0x12, 0x47; Await 'Back by hand in' 8 { @(Now).Count -gt 0 -and !(Resting) }; Start-Sleep 2
# Opening Noon from the Start menu also brings it back.
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x312, 4, 0) | Out-Null; Await 'By hand again after' 8 { Resting }; Start-Sleep 1
Start-Process $noon; Await 'Back from the Start menu in' 8 { @(Now).Count -gt 0 -and !(Resting) }; Start-Sleep 3
if (@(Now).Count -ne 1) { $bad += "$(@(Now).Count) processes at the end" }
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; Start-Sleep 2
foreach ($f in 'games', 'log') { Copy-Item "$data\$f.txt" "$Out/game-$f.txt"; "--- $f"; Get-Content "$data\$f.txt" }
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
