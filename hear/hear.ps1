param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Continue'; New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shot($name) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $s.Width, $s.Height; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose() }
function Toast($t, $b) { powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot/toast.ps1" -Title $t -Body $b }
$store = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
"consent now: $((Get-ItemProperty $store -ErrorAction SilentlyContinue).Value); desktop programs: $((Get-ItemProperty "$store\NonPackaged" -ErrorAction SilentlyContinue).Value)"
Toast 'Before' 'was there already'
function Round($name, [scriptblock]$between) {
  "===== $name"
  $p = Start-Process $Exe -ArgumentList '16' -PassThru -RedirectStandardOutput "$Out/$name.txt" -RedirectStandardError "$Out/$name-err.txt" -WindowStyle Hidden
  Start-Sleep 5; Toast 'Noa Levy' "Your code is 482913"; Start-Sleep -Milliseconds 900; Shot "$name-1"
  & $between
  Start-Sleep 2; Toast 'Second' 'after a change'; Start-Sleep -Milliseconds 900; Shot "$name-2"
  $p.WaitForExit(30000) | Out-Null; Get-Content "$Out/$name.txt", "$Out/$name-err.txt"
}
$app = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
Round 'as-it-is' {
  'what Windows keeps about programs:'; Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -Recurse -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.Name -replace '.*Settings.', '') $($_.Property | ForEach-Object { "$_=$($_)" })" }
  New-Item $app -Force | Out-Null; New-ItemProperty $app -Name ShowBanner -Value 0 -PropertyType DWord -Force | Out-Null; 'banner of this program turned off'
}
New-Item "$store\NonPackaged" -Force | Out-Null
Set-ItemProperty $store Value Allow; Set-ItemProperty "$store\NonPackaged" Value Allow
Round 'allowed' { Remove-ItemProperty $app -Name ShowBanner -ErrorAction SilentlyContinue; 'banner back on' }
