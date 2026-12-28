# Several programs that play, and the cassette, on a real Windows.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/players.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 25 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
$play = @{}
function Begin($name, $title, $cover) {
  $i = [Diagnostics.ProcessStartInfo]::new('powershell.exe', "-NoProfile -MTA -ExecutionPolicy Bypass -File `"$PSScriptRoot\player.ps1`" -Name $name -Title `"$title`" -Film `"$PSScriptRoot\samples\film.mp4`" -Cover `"$cover`" -Out `"$Out`"")
  $i.CreateNoWindow = $true; $i.UseShellExecute = $false; $play[$name] = [Diagnostics.Process]::Start($i)
}
function Plays($name) { try { [IO.File]::ReadAllText("$Out\play-$name.txt") -eq 'Playing' } catch { $false } }
function State { "First $(if (Plays 'First') { 'plays' } else { 'is quiet' }), Second $(if (Plays 'Second') { 'plays' } else { 'is quiet' })" }
# The covers: one warm, one cold.
foreach ($c in @('warm', 'Coral', 'Purple'), @('cold', 'SeaGreen', 'MidnightBlue')) { $i = New-Object System.Drawing.Bitmap 300, 300; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear($c[1]); $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromName($c[2]))), 60, 60, 180, 180); $i.Save("$Out\$($c[0]).png"); $g.Dispose(); $i.Dispose() }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
New-Item -ItemType Directory -Force $data | Out-Null; 'pages home music -focus -calendar -tasks -weather -shelf -copies -notes -sound', 'song off', 'search off' | Set-Content "$data\settings.txt"
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 8
Begin 'First' 'אור ראשון' "$Out\warm.png"; Await 'The first plays after' 25 { Plays 'First' }; Start-Sleep 2
foreach ($f in Get-ChildItem "$Out\play-*-error.txt") { $bad += "a player: $(Get-Content $f)" }
$music = ($mid + 236), 25
Point $mid 1; Start-Sleep 1; At @music; Start-Sleep -Milliseconds 300; Point $mid 90; Start-Sleep 1; Shot 'm-one'; Note 'One that plays, on the page' (Mem $run.Id)
Begin 'Second' 'Second song' "$Out\cold.png"; Await 'The second plays after' 25 { Plays 'Second' }; Start-Sleep 2; Shot 'm-two'; Note 'Two that play, on the page' (Mem $run.Id); Note 'Processor with the page of the music open' ('{0:N2}% of one core' -f [U]::Busy($run, 5))
# Only what moves is drawn again. What stands still must not twinkle: the row of signs, the picture and the name of the song.
$c = Changes ($mid - 215) 4 430 112 60; Note 'What stands still changed in 60 pictures' "$c times"; if ($c -gt 1) { $bad += 'what stands still on the page of the music twinkles' }
$c = Changes ($mid - 215) 4 430 270 60; Note 'With what moves' "$c times"; if ($c -lt 15) { $bad += 'nothing moves on the page of the music' }

# Each has a button of its own: the big button stops the one that is shown, and only that one.
$one = ($mid + 112), 321; $two = ($mid - 112), 321; $stop = ($mid - 84), 181
At @one; Start-Sleep 1; Shot 'm-pick'; At @stop; Await 'One of them stopped after' 4 { (Plays 'First') -xor (Plays 'Second') }; Note 'Then' (State); $still = if (Plays 'First') { 'First' } else { 'Second' }; Start-Sleep 1; Shot 'm-stopped'
At @two; Start-Sleep 1; At @stop; Await 'The other stopped after' 4 { !(Plays $still) }; Note 'Then' (State)
At @stop; Await 'It plays again after' 4 { Plays $still }; Start-Sleep 1; Note 'Then' (State); if ((Plays 'First') -and (Plays 'Second')) { $bad += 'both play again' }

# The cassette, and only one that plays: both chosen in the settings.
Point $mid 900; Start-Process $noon; Start-Sleep 3; Page 'music'; Pref 73 106; Start-Sleep -Milliseconds 500; Pref 63 312; Start-Sleep -Milliseconds 500; Shot 's-music'; Keys 0x1B; Start-Sleep 1
foreach ($l in 'music-look cassette', 'players-alone on') { if (!(Select-String "^$l`$" "$data\settings.txt" -Quiet)) { $bad += "not chosen: $l" } }
Point $mid 1; Start-Sleep 1; At @music; Start-Sleep -Milliseconds 300; Point $mid 90; Start-Sleep 1; Shot 'm-tape'; Start-Sleep 1; Shot 'm-tape-later'; Note 'The cassette' (Mem $run.Id)
# The cassette is wider and higher: 660, and the row 32 lower.
$one = ($mid + 160), 353; $two = ($mid - 160), 353; $stop = ($mid - 155), 206
$quiet = if ($still -eq 'First') { 'Second' } else { 'First' }
At @one; Start-Sleep 1; At @stop; Await 'Only one plays after' 6 { (Plays $quiet) -and !(Plays $still) }; Note 'Then' (State); Start-Sleep 1; Shot 'm-only'
Note 'Processor while the cassette turns' ('{0:N2}% of one core' -f [U]::Busy($run, 5))

# One of them ends: its button goes, and the page is as low as before.
$play[$quiet].Kill(); Start-Sleep 3; Shot 'm-left'; if (Dark $mid 380) { $bad += 'the buttons stayed for one alone' }
foreach ($p in $play.Values) { if (!$p.HasExited) { $p.Kill() } }; Start-Sleep 1; Shot 'm-none'
Point $mid 900; Start-Sleep 28; Note 'Resting afterwards' (Mem $run.Id)
$run.Refresh(); $c = $run.TotalProcessorTime; Start-Sleep 5; $run.Refresh(); Note 'Processor at rest' ('{0:N2}% of one core' -f (($run.TotalProcessorTime - $c).TotalSeconds / 5 * 100))
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" } else { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' } }
# A new song brings its page by itself for a moment. A click elsewhere does not send it away, and it goes by itself.
(Get-Content "$data\settings.txt") -replace '^song off$', 'song on' | Set-Content "$data\settings.txt"
Point 300 900; $run = Start-Process $noon '--startup' -PassThru; Start-Sleep 9
Begin 'Third' 'A new song' "$Out\cold.png"; Await 'The page of a new song after' 25 { Dark $mid 200 }; Note 'The third' $(if (Plays 'Third') { 'plays' } else { 'does not play' }); $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 900; Shot 'm-song'
Click; Start-Sleep -Milliseconds 700; if (!(Dark $mid 200)) { $bad += 'a click elsewhere sent the new song away' }
while ((Dark $mid 200) -and $t.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 25 }; Note 'It stayed for' "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -gt 6500) { $bad += 'the page of the new song stayed too long' }; if ($t.ElapsedMilliseconds -lt 2800) { $bad += 'the page of the new song was gone too soon' }
$play['Third'].Kill(); [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close after the song' }
foreach ($f in Get-ChildItem "$Out\play-*-error.txt") { $bad += "a player: $(Get-Content $f)" }
Get-Content "$data\log.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | Tee-Object "$Out/players-log.txt"
Remove-Item "$Out\warm.png", "$Out\cold.png", "$Out\play-*.txt" -ErrorAction SilentlyContinue
if ($bad) { "FAILED: $($bad -join '; ')"; exit 1 } else { 'All good.' }
