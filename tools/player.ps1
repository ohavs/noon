# A program that plays, for the checks: a film without sound that goes on and on, with a name of its own. For Windows PowerShell 5.1.
# Writes what it does now into play-<Name>.txt, and again a moment later when the check is just reading it.
param([string]$Name, [string]$Title, [string]$Film, [string]$Cover, [string]$Out)
$ErrorActionPreference = 'Stop'
trap { "$_" | Set-Content "$Out\play-$Name-error.txt"; exit 1 }
Add-Type -Namespace N -Name A -MemberDefinition '[DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)] public static extern void SetCurrentProcessExplicitAppUserModelID(string id);'
[N.A]::SetCurrentProcessExplicitAppUserModelID("Try.$Name")
foreach ($t in 'Windows.Media.Playback.MediaPlayer,Windows.Media', 'Windows.Media.Playback.MediaPlaybackItem,Windows.Media', 'Windows.Media.Core.MediaSource,Windows.Media', 'Windows.Storage.Streams.InMemoryRandomAccessStream,Windows.Storage.Streams', 'Windows.Storage.Streams.DataWriter,Windows.Storage.Streams', 'Windows.Storage.Streams.RandomAccessStreamReference,Windows.Storage.Streams') { [void][Type]::GetType("$t,ContentType=WindowsRuntime", $true) }
$item = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromUri([Uri]$Film))
$d = $item.GetDisplayProperties(); $d.Type = [Windows.Media.MediaPlaybackType]::Music; $d.MusicProperties.Title = $Title; $d.MusicProperties.Artist = "Noon $Name"
if ($Cover) {
  $s = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream; $w = New-Object Windows.Storage.Streams.DataWriter ($s.GetOutputStreamAt(0)); $w.WriteBytes([IO.File]::ReadAllBytes($Cover)); $null = $w.StoreAsync(); Start-Sleep -Milliseconds 400
  $d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromStream($s)
}
$item.ApplyDisplayProperties($d)
$p = New-Object Windows.Media.Playback.MediaPlayer; $p.IsLoopingEnabled = $true; $p.Source = $item; $p.Play()
$was = ''; while ($true) { $now = "$($p.PlaybackSession.PlaybackState)"; if ($now -ne $was) { try { [IO.File]::WriteAllText("$Out\play-$Name.txt", $now); $was = $now } catch { } }; Start-Sleep -Milliseconds 100 }
