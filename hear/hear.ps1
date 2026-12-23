param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Continue'; New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Name K -Namespace U -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
function Keys([byte[]]$k) { foreach ($c in $k) { [U.K]::keybd_event($c, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; [array]::Reverse($k); foreach ($c in $k) { [U.K]::keybd_event($c, 0, 2, [UIntPtr]::Zero) } }
function Shot($name) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $s.Width, $s.Height; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose() }
function Toast($t, $b) { powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot/toast.ps1" -Title $t -Body $b }
"consent now"; & $Exe quiet
# The button is in the notification centre.
Keys 0x5B, 0x4E; Start-Sleep 3; Shot 'centre'
$all = [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants', (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button)))
foreach ($b in $all) { $n = $b.Current.Name; if ($n -match 'disturb|quiet|focus') { "button: $n / $($b.Current.AutomationId) / $($b.Current.ClassName)"; $p = $null
  if ($b.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { "was $($p.Current.ToggleState)"; if ($p.Current.ToggleState -eq 'On') { $p.Toggle(); 'turned off' } } elseif ($b.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); 'pressed' } } }
Start-Sleep 1; Shot 'centre-after'; Keys 0x5B, 0x4E; Start-Sleep 1; & $Exe quiet
$app = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
Toast 'Loud' 'as it is'; Start-Sleep -Milliseconds 1200; Shot 'loud'; Start-Sleep 6
New-Item $app -Force | Out-Null; New-ItemProperty $app -Name ShowBanner -Value 0 -PropertyType DWord -Force | Out-Null
Toast 'Hushed' 'no banner'; Start-Sleep -Milliseconds 1200; Shot 'hushed'; Start-Sleep 5
Remove-ItemProperty $app -Name ShowBanner
Toast 'Loud again' 'banner is back'; Start-Sleep -Milliseconds 1200; Shot 'again'
'Post job'
