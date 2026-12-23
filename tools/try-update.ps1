# Installs the version before the last on a real Windows, waits for the offer in the notch, presses it, and looks what is installed then.
param([string]$Exe, [string]$Want, [string]$Out)
. "$PSScriptRoot/hands.ps1"
function Version { (Get-Item $noon).VersionInfo.ProductVersion }

Start-Process $Exe '--install', '--quiet' -Wait
$from = Version
"Installed: $from, the last release: $Want"
Start-Process $noon '--startup'
# It looks 25 seconds after its start.
for ($i = 0; $i -lt 60 -and !(Test-Path "$env:LOCALAPPDATA\Programs\Noon\ready.txt"); $i++) { Start-Sleep 1 }
if ($i -eq 60) { $bad += 'no new version arrived' } else {
  "The new version was ready after $i seconds"
  Start-Sleep 2; Shot '6-offer'
  Point ($mid - 110) 24; Start-Sleep -Milliseconds 600; Click
  for ($i = 0; $i -lt 20 -and (Version) -ne $Want; $i++) { Start-Sleep 1 }
  Start-Sleep 4; Shot '7-updated'
  "Installed now: $(Version)"
  if ((Version) -ne $Want) { $bad += "still $(Version)" }
  if (!(Get-Process Noon -ErrorAction SilentlyContinue)) { $bad += 'the new version does not run' }
}
if (Test-Path "$data\log.txt") { Copy-Item "$data\log.txt" "$Out/update-log.txt"; Get-Content "$data\log.txt" }
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { "All good: $from became $Want by itself." }
