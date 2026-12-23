# Raises a notification in the name of PowerShell. Runs in Windows PowerShell 5.1.
param([string]$Title, [string]$Body)
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$Title</text><text>$Body</text></binding></visual></toast>")
$id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id)
"notifier says: $($n.Setting)"
$n.Show((New-Object Windows.UI.Notifications.ToastNotification $x))
