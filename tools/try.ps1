# Installs, runs and removes the program on a real Windows and keeps pictures and the report.
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public class U { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e); }'
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose()
}
function Keys([byte[]]$k) { foreach ($x in $k) { [U]::keybd_event($x, 0, 0, 0) }; [array]::Reverse($k); foreach ($x in $k) { [U]::keybd_event($x, 0, 2, 0) } }
$mid = [int]([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width / 2)
$noon = "$env:LOCALAPPDATA\Programs\Noon\Noon.exe"
$data = "$env:LOCALAPPDATA\Noon"
$bad = @()
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
[U]::SetCursorPos($mid, 600) | Out-Null

$card = Start-Process $Exe -PassThru; Start-Sleep 4; Shot '1-card'; if (!$card.HasExited) { $card.Kill() }
$p = Start-Process $Exe '--install', '--quiet' -PassThru -Wait
if ($p.ExitCode -ne 0 -or !(Test-Path $noon)) { $bad += 'install' }
if (!(Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Noon.lnk")) { $bad += 'Start menu' }
if (!(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').Noon) { $bad += 'start with Windows' }

$run = Start-Process $noon -PassThru; Start-Sleep 7; Shot '2-desktop'
[U]::SetCursorPos($mid, 10) | Out-Null; Start-Sleep 2; Shot '3-open'
[U]::SetCursorPos($mid, 600) | Out-Null; Start-Sleep 2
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
