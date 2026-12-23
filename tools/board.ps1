# A window to try dragging and pasting with: files to take from it, words to take from it, a place that writes down what is dropped there, and a field to write in.
param([string]$Out, [string]$From)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# Windows keeps the first window of a hidden process hidden too. This one is for that.
$x = New-Object System.Windows.Forms.Form -Property @{ ShowInTaskbar = $false }; $x.Show(); $x.Close()
$f = New-Object System.Windows.Forms.Form -Property @{ Text = 'Board'; StartPosition = 'Manual'; Location = '200,460'; ClientSize = '640,360'; TopMost = $true }
function Part($x, $y, $w, $h, $c, $t) { $l = New-Object System.Windows.Forms.Label -Property @{ Location = "$x,$y"; Size = "$w,$h"; BackColor = $c; Text = $t; TextAlign = 'MiddleCenter' }; $f.Controls.Add($l); $l }
$files = Part 0 0 210 180 'LightSteelBlue' 'files'
$files.Add_MouseDown({ $d = New-Object System.Windows.Forms.DataObject; $l = New-Object System.Collections.Specialized.StringCollection; Get-ChildItem $From | ForEach-Object { $l.Add($_.FullName) | Out-Null }; $d.SetFileDropList($l); $files.DoDragDrop($d, 'Copy, Move') | Out-File "$Out/gave.txt" })
$words = Part 215 0 210 180 'Wheat' 'words'
$words.Add_MouseDown({ $words.DoDragDrop("Line one`r`nand another", 'Copy') | Out-File "$Out/gave.txt" })
$to = Part 430 0 210 180 'DarkSeaGreen' 'to here'
$to.AllowDrop = $true
$to.Add_DragEnter({ $_.Effect = if ($_.Data.GetDataPresent('FileDrop')) { 'Copy' } else { 'None' } })
$to.Add_DragDrop({ $_.Data.GetData('FileDrop') | Set-Content "$Out/dropped.txt" -Encoding UTF8 })
$t = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Location = '0,185'; Size = '640,175'; Font = 'Segoe UI, 14' }
$t.Add_TextChanged({ [IO.File]::WriteAllText("$Out/typed.txt", $t.Text) })
$f.Controls.Add($t)
$f.Add_Shown({ $f.Activate(); $t.Focus() })
[System.Windows.Forms.Application]::Run($f)
