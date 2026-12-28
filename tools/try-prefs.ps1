# How soon the settings answer: every page, and the presses that have the most to do, in the small window and in the large one.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path; $env:NOON_TIMES = '1'
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/prefs.txt" -Append }
$names = 'general', 'presets', 'island', 'pages', 'day', 'todo', 'music', 'alerts', 'messages', 'shots', 'files', 'tools', 'notes', 'search', 'used', 'tally', 'desktop', 'widgets', 'idle', 'game', 'about'
# What the log says about the presses since the last time.
$script:read = 0
function Heard($where) {
  Start-Sleep -Milliseconds 600
  $l = @(Select-String '^.*press: (.+), seen after (\d+) ms, then still for (\d+) ms' "$data\log.txt")
  foreach ($m in $l | Select-Object -Skip $script:read) { $g = $m.Matches[0].Groups; $script:all += [pscustomobject]@{ Where = $where; What = $g[1].Value; Seen = [int]$g[2].Value; Still = [int]$g[3].Value } }
  $script:read = $l.Count
}
$script:all = @()
[U]::Animations($true)
(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 6
Start-Process $noon; Start-Sleep 3
foreach ($n in $names) { Page $n }; Heard 'small'; Shot 'prefs-small'
# A page of the island comes and goes, and with it the island itself.
Page 'tools'; Pref 60 100; Pref 60 100; Heard 'small, a page of the island'
Page 'alerts'; Pref 300 130; Pref 300 130; Heard 'small, an alert'
Page 'desktop'; Pref 270 300; Start-Sleep 5; Heard 'small, a background'; Shot 'prefs-desk'
Keys 0x7A; Start-Sleep 2; Shot 'prefs-large'
# The large one: its list is spread over the height of the screen.
$h = [U]::GetSystemMetrics(1)
foreach ($k in 1..20) { Keys 0x28; Start-Sleep -Milliseconds 700 }; Shot 'prefs-large-2'
Keys 0x7A; Start-Sleep 1; Keys 0x1B; Start-Sleep 1
$all | Sort-Object { -[Math]::Max($_.Seen, $_.Still) } | Format-Table -AutoSize | Out-String -Width 160 | Tee-Object "$Out/prefs.txt" -Append
Note 'Presses' $all.Count
if ($all.Count -lt 24) { $bad += "only $($all.Count) presses were heard" }
foreach ($p in $all) { if ($p.Seen -gt 150) { $bad += "$($p.What) ($($p.Where)) was seen after $($p.Seen) ms" }; if ($p.Still -gt 200) { $bad += "$($p.What) ($($p.Where)) stood still for $($p.Still) ms" } }
Copy-Item "$data\log.txt" "$Out/prefs-log.txt"; Get-Content "$data\log.txt" | Select-Object -Last 60
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
