# Installs, runs and removes the program on a real Windows and keeps pictures and the report.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"

$card = Start-Process $Exe -PassThru; Start-Sleep 4; Shot '1-card'; if (!$card.HasExited) { $card.Kill() }
$p = Start-Process $Exe '--install', '--quiet' -PassThru -Wait
if ($p.ExitCode -ne 0 -or !(Test-Path $noon)) { $bad += 'install' }
if (!(Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Noon.lnk")) { $bad += 'Start menu' }
if (!(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').Noon) { $bad += 'start with Windows' }

$run = Start-Process $noon -PassThru; Start-Sleep 7; Shot '2-desktop'
Point $mid 10; Start-Sleep 2; Shot '3-open'
Point $mid 600; Start-Sleep 2
Keys 0x11, 0x12, 0x45; Start-Sleep 3; Shot '4-edit'; Keys 0x1B; Start-Sleep 2; Shot '5-after'
if ($run.HasExited) { $bad += "it ended by itself, code $($run.ExitCode)" }
$cpu = (Get-Process -Id $run.Id -ErrorAction SilentlyContinue).CPU; Start-Sleep 5
$now = Get-Process -Id $run.Id -ErrorAction SilentlyContinue
"At rest: {0:N1}% of one core, {1:N0} MB" -f (($now.CPU - $cpu) / 5 * 100), ($now.WorkingSet64 / 1MB) | Tee-Object "$Out/rest.txt"

$p = Start-Process $noon '--uninstall', '--quiet' -PassThru -Wait
if (Test-Path "$env:LOCALAPPDATA\Programs\Noon") { $bad += 'removal left files' }
if ((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').Noon) { $bad += 'removal left the start entry' }
foreach ($f in 'report.txt', 'log.txt') { if (Test-Path "$data\$f") { Copy-Item "$data\$f" $Out; "--- $f"; Get-Content "$data\$f" } }
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
