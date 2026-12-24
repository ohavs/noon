# A look into files, turning them into other kinds, and to a phone and back, on a real Windows.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/files.txt" -Append }
function At($x, $y) { Point $x $y; Start-Sleep -Milliseconds 250; Click }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 25 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
function Shelf { @(Get-Content "$data\shelf.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { $_ }) }
function Put([string[]]$names) { [IO.File]::WriteAllLines("$data\shelf.txt", ($names | ForEach-Object { "$mine\$_" })) }
function Seconds($flag) { @(Get-CimInstance Win32_Process -Filter "Name='Noon.exe'" | Where-Object { $_.CommandLine -match $flag }) }
# Opens the shelf with these on it and presses the first one.
function Look([string[]]$names) { Point $mid 760; $t = [Diagnostics.Stopwatch]::StartNew(); while ((Dark $mid 30) -and $t.ElapsedMilliseconds -lt 6000) { Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 400; Put $names; Point $mid 1; Start-Sleep 1; At ($mid + 168) 25; Start-Sleep 1; At ($mid + 223) 110; Start-Sleep -Milliseconds 1800 }
function Colour($x, $y) { $i = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x, $y, 0, 0, $i.Size); $c = $i.GetPixel(0, 0); $g.Dispose(); $i.Dispose(); '#{0:X2}{1:X2}{2:X2}' -f $c.R, $c.G, $c.B }
# How long a sound or a film is, as Windows knows it.
function Long($file) { $f = (New-Object -ComObject Shell.Application).Namespace($mine).ParseName($file); if ($f) { [Math]::Round($f.ExtendedProperty('System.Media.Duration') / 1e7, 1) } }
# On the page: the three buttons from above, the kinds, and the two buttons of the turning.
$turn = ($mid - 260), 210; $phone = ($mid - 260), 260; $kinds = @(($mid - 143), ($mid - 205), ($mid - 275)); $make = ($mid - 260), 260
function Turn($file, $kind, $to) {
  Look @($file); At @turn; Start-Sleep 1; At $kinds[$kind] 108; Start-Sleep -Milliseconds 900; Shot "t-$($to -replace '\W', '-')"; At @make
  Await "$file as $to after" 25 { (Test-Path "$mine\$to") -and (Shelf)[0] -eq "$mine\$to" }; Start-Sleep 1
  if (Test-Path "$mine\$to") { $b = [IO.File]::ReadAllBytes("$mine\$to"); Note "$to" "$($b.Length) bytes, begins $([BitConverter]::ToString($b, 0, 12)), $(Long $to) seconds" } else { Shot "t-$($to -replace '\W', '-')-failed" }
}

# Something to work with.
$mine = "$env:USERPROFILE\Documents\Noon try"; New-Item -ItemType Directory -Force "$mine\folder\inside" | Out-Null
$i = New-Object System.Drawing.Bitmap 1600, 1000; $g = [System.Drawing.Graphics]::FromImage($i)
$g.FillRectangle((New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.Rectangle 0, 0, 1600, 1000), ([System.Drawing.Color]::Coral), ([System.Drawing.Color]::SteelBlue), 90), 0, 0, 1600, 1000); $g.FillEllipse([System.Drawing.Brushes]::Gold, 600, 300, 400, 400)
$i.Save("$mine\שקיעה.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose()
'one' | Set-Content "$mine\folder\a.txt"; 'two' | Set-Content "$mine\folder\b.txt"
[IO.File]::WriteAllText("$mine\words.txt", "סיכום הפגישה`n`nנפגשנו ביום רביעי ב-10:30, ודיברנו על התקציב.`nA line in English, with 3 numbers: 1, 2, 3`n")
Compress-Archive "$mine\folder\*", "$mine\words.txt" "$mine\pack.zip"
Copy-Item "$PSScriptRoot\samples\*.mp4" $mine
# Four seconds of a tone that comes and goes.
$n = 22050 * 4; $w = New-Object IO.BinaryWriter ([IO.File]::Create("$mine\tone.wav"))
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + 2 * $n)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]22050); $w.Write([int]44100); $w.Write([int16]2); $w.Write([int16]16); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int](2 * $n))
$b = New-Object byte[] (2 * $n); for ($k = 0; $k -lt $n; $k += 1) { $v = [int16](18000 * [Math]::Abs([Math]::Sin($k / 9000)) * [Math]::Sin($k / 9)); $b[2 * $k] = $v -band 255; $b[2 * $k + 1] = ($v -shr 8) -band 255 }; $w.Write($b); $w.Close()
# Two pages, the smallest way to write them.
$p = '%PDF-1.4', '1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj', '2 0 obj<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>endobj'
foreach ($k in 3, 4) { $s = if ($k -eq 3) { '0.95 0.55 0.3 rg 60 500 300 200 re f' } else { '0.2 0.4 0.8 rg 200 100 200 600 re f' }; $p += "$k 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents $($k + 2) 0 R>>endobj"; $p += "$($k + 2) 0 obj<</Length $($s.Length)>>stream`n$s`nendstream endobj" }
[IO.File]::WriteAllText("$mine\two pages.pdf", ($p -join "`n") + "`ntrailer<</Root 1 0 R/Size 7>>`n%%EOF`n")
Note 'Sound and film of Windows' (@('mfplat.dll', 'mfreadwrite.dll', 'mfplay.dll' | ForEach-Object { "$_ $(Test-Path "$env:windir\System32\$_")" }) -join ', ')

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
New-Item -ItemType Directory -Force $data | Out-Null; 'pages home music focus shelf copies sound -calendar -tasks -weather -notes' | Set-Content "$data\settings.txt"
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 12; Note 'Resting before' (Mem $run.Id)

# One after the other, by the arrows.
$all = 'שקיעה.jpg', 'two pages.pdf', 'words.txt', 'tone.wav', 'film.mp4', 'pack.zip', 'folder'
Look $all; Shot 'f-picture'; Note 'While a picture is looked at' (Mem $run.Id); $s = Seconds '--peek'; if ($s.Count -ne 1) { $bad += "$($s.Count) short processes for one picture" } else { Note 'The short second one' (Mem $s[0].ProcessId) }
Keys 0x25; Start-Sleep 2; Shot 'f-pdf'; Keys 0x28; Start-Sleep 1; Shot 'f-pdf-2'
Keys 0x25; Start-Sleep 1; Shot 'f-text'
Keys 0x25; Start-Sleep 3; Shot 'f-sound'; $s = Seconds '--peek'; if ($s) { Note 'The short second one, with sound' (Mem $s[0].ProcessId) }
At ($mid - 68) 306; Start-Sleep 2; Shot 'f-sound-on'
Keys 0x25; Start-Sleep 2; Shot 'f-film'
At ($mid + 117) 175; Await 'The film after' 8 { [U]::IsWindowVisible([U]::FindWindow('NoonFilm', [NullString]::Value)) }; Start-Sleep 1; Shot 'f-film-on'
$seen = @{}; foreach ($k in 1..12) { $seen["$(Colour ($mid + 60) 120) $(Colour ($mid + 117) 175) $(Colour ($mid + 200) 200)"] = 1; Start-Sleep -Milliseconds 220 }; Note 'Different moments of the film' $seen.Count; if ($seen.Count -lt 3) { $bad += 'the film does not move' }
$r = New-Object U+R; [U]::GetWindowRect([U]::FindWindow('NoonFilm', [NullString]::Value), [ref]$r) | Out-Null; Note 'The film is at' "$($r.l), $($r.t) to $($r.r), $($r.b)"
# It ended by itself or goes on; closed, nothing of it is left.
Keys 0x25; Start-Sleep 1; if ([U]::FindWindow('NoonFilm', [NullString]::Value) -ne [IntPtr]::Zero) { $bad += 'the film stayed' }; Shot 'f-zip'
Keys 0x25; Start-Sleep 1; Shot 'f-folder'
Keys 0x20; Start-Sleep 1; Shot 'f-back'; Point $mid 760; Start-Sleep 5; if (Dark $mid 30) { $bad += 'it stayed open'; Shot 'f-stayed' }; if (Seconds '--peek') { $bad += 'the short process stayed' }
# Twice opens the file itself.
Look @('words.txt') ; Keys 0x1B; Start-Sleep 1; if (Dark $mid 30) { $bad += 'Esc did not close it' }
Point $mid 1; Start-Sleep 1; At ($mid + 168) 25; Start-Sleep 1; Point ($mid + 223) 110; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 90; Click
Await 'Opened by pressing twice, after' 8 { @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'words\.txt' }).Count -gt 0 }; Start-Sleep 1; Shot 'f-twice'
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'words\.txt' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

# Into other kinds.
Turn 'שקיעה.jpg' 1 'שקיעה.png'; Turn 'שקיעה.jpg' 2 'שקיעה.pdf'; Look @('שקיעה.pdf'); Shot 'f-made-pdf'
Turn 'tone.wav' 0 'tone.mp3'; Turn 'tone.wav' 1 'tone.m4a'; Turn 'talk.mp4' 1 'talk.mp3'; Turn 'talk.mp4' 0 'talk (2).mp4'
foreach ($f in 'שקיעה.jpg', 'tone.wav', 'talk.mp4') { if (!(Test-Path "$mine\$f")) { $bad += "$f is gone" } }
if (Seconds '--peek') { $bad += 'a short process stayed after turning' }

# To the phone: what the island shows, and then the link itself, used the way a phone does.
Look @('שקיעה.jpg'); At @phone; Start-Sleep 2; Shot 'p-code'; $s = Seconds '--share'; if ($s.Count -ne 1) { $bad += "$($s.Count) ways for a phone" } else { Note 'The one that waits for the phone' (Mem $s[0].ProcessId); $c = Get-NetTCPConnection -State Listen -OwningProcess $s[0].ProcessId -ErrorAction SilentlyContinue; Note 'It listens at' "$($c.LocalAddress) $($c.LocalPort)"; if ($c.LocalAddress -eq '0.0.0.0') { $bad += 'it listens everywhere' } }
Point $mid 760; Start-Sleep 5; if (!(Dark $mid 30)) { $bad += 'the code went away with the mouse' }; At 300 900; Start-Sleep 2; if (Dark $mid 30) { $bad += 'a click beside it did not close the code' }
$i = [Diagnostics.ProcessStartInfo]::new($noon, '--share'); $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true
$p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.BaseStream; $l = [Text.Encoding]::UTF8.GetBytes("f $mine\words.txt`nf $mine\שקיעה.jpg`ng he`n"); $p.StandardInput.BaseStream.Write($l, 0, $l.Length); $p.StandardInput.BaseStream.Flush()
function Piece { $h = New-Object byte[] 5; if ($o.Read($h, 0, 5) -lt 5) { return '-' }; $n = [BitConverter]::ToInt32($h, 1); $b = New-Object byte[] $n; $k = 0; while ($k -lt $n) { $k += $o.Read($b, $k, $n - $k) }; "$([char]$h[0]) $([Text.Encoding]::UTF8.GetString($b))" }
$u = Piece; Note 'The link' ($u -replace '/[^/]*$', '/...'); $u = $u.Substring(2)
try {
  $page = (Invoke-WebRequest $u -UseBasicParsing -TimeoutSec 8).Content; if ($page -notmatch 'words\.txt') { $bad += 'the file is not on the page of the phone' }
  $got = "$Out\got.txt"; Invoke-WebRequest "$u/f/0" -UseBasicParsing -OutFile $got -TimeoutSec 8; if ((Get-FileHash $got).Hash -ne (Get-FileHash "$mine\words.txt").Hash) { $bad += 'the phone got something else' }; Remove-Item $got
  $r = Invoke-WebRequest "$u/up?n=$([uri]::EscapeDataString('מהטלפון.jpg'))" -Method Post -InFile "$mine\שקיעה.jpg" -UseBasicParsing -TimeoutSec 8; Note 'Sent by the phone' $r.StatusCode
  if (!(Test-Path "$env:USERPROFILE\Downloads\מהטלפון.jpg")) { $bad += 'nothing came from the phone' } else { Note 'Where it is from' ((Get-Content "$env:USERPROFILE\Downloads\מהטלפון.jpg" -Stream Zone.Identifier) -join ' ') }
} catch { $bad += "the link: $_" }
try { Invoke-WebRequest ($u -replace '[^/]*$', 'aaaa') -UseBasicParsing -TimeoutSec 8 | Out-Null; $bad += 'a wrong word opens it too' } catch { }
$p.StandardInput.Close(); if (!$p.WaitForExit(4000)) { $bad += 'the way for the phone stayed'; $p.Kill() }

# The settings of it.
Start-Process $noon; Start-Sleep 3; Page 'files'; Shot 's-files'; Keys 0x1B
foreach ($s in Seconds '--share') { Stop-Process -Id $s.ProcessId -Force }
Start-Sleep 26; Note 'Resting afterwards' (Mem $run.Id)
$cpu = (Get-Process -Id $run.Id).CPU; Start-Sleep 6; Note 'Processor at rest' ('{0:N2}% of one core' -f (((Get-Process -Id $run.Id).CPU - $cpu) / 6 * 100))
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" } else { [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' } }
Copy-Item "$data\log.txt" "$Out/files-log.txt"; Get-Content "$data\log.txt"
if (Select-String 'שקיעה|words|tone|Noon try' "$data\log.txt" -Quiet) { $bad += 'the names of files are in the log' }
if ($bad.Count) { "FAILED: $($bad -join '; ')"; exit 1 } else { 'All good.' }
