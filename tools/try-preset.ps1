# Presets of the settings on a real Windows: made, changed, saved, moved to from everywhere, with the desktop, and to another computer by a code.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot/hands.ps1"
$Out = (Resolve-Path $Out).Path
function Note($what, $value) { "${what}: $value" | Tee-Object "$Out/preset.txt" -Append }
function Await($what, $seconds, [scriptblock]$is) {
  $t = [Diagnostics.Stopwatch]::StartNew(); while (!(& $is) -and $t.ElapsedMilliseconds -lt $seconds * 1000) { Start-Sleep -Milliseconds 20 }
  Note $what "$($t.ElapsedMilliseconds) ms"; if ($t.ElapsedMilliseconds -ge $seconds * 1000) { $script:bad += "${what}: never" }
}
# Whether all these lines are in the settings; the lines of one preset; and those that travel with a code.
function Has { foreach ($l in $args) { if (!(Select-String "^$l`$" "$data\settings.txt" -Quiet)) { return $false } }; $true }
function Kept($name) { $in = $false; foreach ($l in [IO.File]::ReadAllLines("$data\presets.txt")) { if ($l -match '^(preset|aside)') { $in = $l -match "^preset \d+ $name$" } elseif ($in) { $l } } }
function Travels($name) { (Kept $name | Where-Object { $_ -notmatch '^(design|widget|scene) ' } | Sort-Object) -join "`n" }
function Widgets { [U]::FindWindow('NoonWidget', [NullString]::Value) -ne [IntPtr]::Zero }
function Aside { [bool](Select-String '^aside' "$data\presets.txt" -Quiet) }
function Settings($page) { Start-Process $noon; Start-Sleep 2; if ($page) { Page $page } }
function Leave { Keys 0x1B; Start-Sleep 1; Point $mid 700 }

(Start-Process $Exe '--install', '--quiet' -PassThru -Wait).ExitCode | Out-Null
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5
Settings 'presets'; Shot 'k-empty'; if (Test-Path "$data\presets.txt") { $bad += 'there are presets before anybody made one' }
# As it is now, with a name.
Pref 444 168; Say 'home'; Shot 'k-name'; Keys 0x0D; Start-Sleep -Milliseconds 500; Shot 'k-one'
if ((Kept 'home').Count -lt 60 -or !(Has 'preset 1')) { $bad += 'the first one was not kept' }
# Other settings: the page says so, and they become a second one.
Page 'island'; Pref 275 150; Page 'tally'; Pref 63 122; Point $mid 700; Start-Sleep 4; if (!(Has 'rest hidden' 'water on')) { $bad += 'the settings did not change' }
Page 'presets'; Shot 'k-changed'; Pref 275 206; Say 'work'; Keys 0x0D; Start-Sleep -Milliseconds 500; Shot 'k-two'
if ((Kept 'work') -notcontains 'rest hidden' -or (Kept 'home') -notcontains 'rest line' -or !(Has 'preset 2')) { $bad += 'the second one is wrong' }
# A press moves.
$t = [Diagnostics.Stopwatch]::StartNew(); Pref 444 130; Shot 'k-moved'; if (!(Has 'preset 1' 'rest line' 'water off')) { $bad += 'a press did not move to the first one' }
if (!(Dark $mid 6)) { $bad += 'the island did not say so' }
Leave; Start-Sleep 3

# From any program: the shortcut, the search and the sign near the clock.
Keys 0x11, 0x12, 0x50; Await 'The shortcut after' 3 { Has 'preset 2' 'rest hidden' 'water on' }; Start-Sleep -Milliseconds 400; Shot 'k-key'
Start-Sleep 3; Keys 0x11, 0x12, 0x20; Start-Sleep 2; Say 'hom'; Start-Sleep 1; Shot 'k-find'; Keys 0x0D; Await 'The search after' 3 { Has 'preset 1' 'rest line' 'water off' }; Start-Sleep 3
Point 900 700; [U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x8002, 0, 0x205) | Out-Null; Start-Sleep 1; Shot 'k-menu'; Keys 0x28; Keys 0x28; Keys 0x0D; Await 'The menu after' 3 { Has 'preset 2' 'rest hidden' }; Start-Sleep 3
Keys 0x11, 0x12, 0x50; Await 'After the last comes the first' 3 { Has 'preset 1' 'rest line' }

# Moving on before saving: what was changed is not lost.
Settings 'island'; Pref 275 150; Leave; Start-Sleep 3; Keys 0x11, 0x12, 0x50; Await 'Moved on before saving' 3 { (Has 'preset 2') -and (Aside) }
if ((Kept 'home') -notcontains 'rest line') { $bad += 'it was saved without being asked' }
Settings 'presets'; Start-Sleep 2; Shot 'k-left'; Pref 122 104; Await 'Saved after all' 3 { (Kept 'home') -contains 'rest hidden' -and !(Aside) }

# The desktop too: another background, another clock and the widgets. What was there before belongs to the other one.
Pref 63 248; if (!(Has 'preset-desk on')) { $bad += 'the switch of the desktop does nothing' }
Page 'desktop'; Pref 105 262; if (!(Chosen 'night')) { $bad += 'the background was not chosen' }; Page 'widgets'; Pref 63 106; Page 'presets'; Shot 'k-desk'; Pref 71 104; Start-Sleep 1
if ((Kept 'work') -notcontains 'picture night' -or (Kept 'work') -notcontains 'widgets on') { $bad += 'the desktop was not kept' }
Pref 444 130; if (!(Has 'preset 1' 'picture dawn' 'widgets off') -or (Widgets)) { $bad += 'the desktop did not come back' }; Leave; Start-Sleep 5; Shot 'k-desk-home'
$cpu = (Get-Process -Id $run.Id).CPU; Keys 0x11, 0x12, 0x50; Await 'The other desktop after' 3 { (Has 'preset 2' 'picture night' 'widgets on') -and (Widgets) }; Start-Sleep 5; Shot 'k-desk-work'; Note 'Processor for it' ('{0:N2} s' -f ((Get-Process -Id $run.Id).CPU - $cpu))

# To another computer. Here it is deleted, and the code brings it back: written by hand, and pasted.
Settings 'presets'; [System.Windows.Forms.Clipboard]::Clear(); Pref 72 405; Shot 'k-code'; $code = [System.Windows.Forms.Clipboard]::GetText(); Note 'The code' "$code, $($code.Length) letters"
if ($code -notmatch '^NOON(-[0-9A-Z]{1,4})+$') { $bad += 'no code was copied' }
$was = Travels 'work'; $widgets = (Kept 'work' | Where-Object { $_ -match '^widget ' }) -replace '^(\S+ \S+ \S+ \S+).*', '$1'
Pref 218 141; Shot 'k-pencil'; Pref 332 141; Start-Sleep -Milliseconds 500; Shot 'k-deleted'; if (Kept 'work') { $bad += 'it was not deleted' }
Pref 103 104; if (!(Kept 'work') -or !(Has 'preset 2')) { $bad += 'it did not come back' }; Pref 218 141; Pref 332 141; Pref 51 104; if (Aside) { $bad += 'the last word about it stayed' }
$wrong = $code.Substring(0, $code.Length - 1) + $(if ($code.EndsWith('7')) { 'K' } else { '7' })
Pref 320 458; Say $wrong.Replace('-', ' ').ToLower(); Keys 0x0D; Start-Sleep -Milliseconds 500; Shot 'k-wrong'; if (Kept 'work') { $bad += 'a wrong code was taken' }
Keys 0x08; Say $code.Substring($code.Length - 1).ToLower(); Shot 'k-written'; Keys 0x0D; Await 'Written by hand' 3 { Kept 'work' }; Start-Sleep 1; Shot 'k-back'
if ((Travels 'work') -ne $was) { $bad += 'the code brought something else'; Note 'Before' $was; Note 'After' (Travels 'work') }
if ((((Kept 'work' | Where-Object { $_ -match '^widget ' }) -replace '^(\S+ \S+ \S+ \S+).*', '$1') -join ' ') -ne ($widgets -join ' ')) { $bad += 'the widgets of the code are others' }
[System.Windows.Forms.Clipboard]::SetText("  $code  "); Pref 68 458; Await 'Pasted, and there already' 3 { Aside }; Shot 'k-again'; if (@(Select-String '^preset \d+ work$' "$data\presets.txt").Count -ne 1) { $bad += 'the same one is there twice' }
Leave

# What it takes, and a new start.
Start-Sleep 26; Note 'Resting' (Mem $run.Id)
[U]::PostMessage([U]::FindWindow('Noon', 'Noon input'), 0x10, 0, 0) | Out-Null; if (!$run.WaitForExit(5000)) { $bad += 'it did not close' }
$run = Start-Process $noon '--startup' -PassThru; Start-Sleep 5; Keys 0x11, 0x12, 0x50; Await 'The shortcut after a new start' 3 { Has 'preset 1' 'picture dawn' }
Copy-Item "$data\log.txt", "$data\presets.txt" $Out; Get-Content "$data\log.txt"; if (Select-String 'work|NOON-' "$data\log.txt" -Quiet) { $bad += 'names or codes are in the log' }
Start-Process $noon '--uninstall', '--quiet' -Wait
if ($bad) { "FAILED: $($bad -join ', ')"; exit 1 } else { 'All good.' }
