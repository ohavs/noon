# A calendar on this computer to connect to, over https like the real ones. Writes down who asked for what.
param([string]$Out, [string]$Starts)
$ErrorActionPreference = 'Stop'; trap { "$_" | Add-Content "$Out/calendar.txt"; exit 1 }
$name = 'noon.test'; $port = 8443
$cert = New-SelfSignedCertificate -DnsName $name -CertStoreLocation Cert:\LocalMachine\My
$to = New-Object System.Security.Cryptography.X509Certificates.X509Store 'Root', 'LocalMachine'; $to.Open('ReadWrite'); $to.Add((New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (, $cert.RawData))); $to.Close()
netsh http add sslcert "ipport=0.0.0.0:$port" "certhash=$($cert.Thumbprint)" 'appid={6f0c3d0e-3b1c-4a53-9d3e-0a1f7a5c2b11}' | Out-Null; if ($LASTEXITCODE) { throw 'no certificate for the port' }
Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`r`n127.0.0.1 $name"
$s = [DateTime]::Parse($Starts).ToUniversalTime()
function When($t) { $t.ToString("yyyyMMdd'T'HHmmss'Z'") }
$l = 'BEGIN:VCALENDAR', 'VERSION:2.0', 'X-WR-CALNAME:Work', 'BEGIN:VEVENT', 'UID:1@try', "DTSTART:$(When $s)", "DTEND:$(When $s.AddMinutes(30))", 'SUMMARY:Design review', 'LOCATION:https://meet.google.com/abc-defg-hij', 'END:VEVENT',
  'BEGIN:VEVENT', 'UID:2@try', "DTSTART:$(When $s.AddHours(-30))", "DTEND:$(When $s.AddHours(-29))", 'RRULE:FREQ=DAILY;COUNT=5', 'SUMMARY:Standup', 'END:VEVENT', 'END:VCALENDAR'
$body = [Text.Encoding]::UTF8.GetBytes(($l -join "`r`n") + "`r`n")
$h = New-Object System.Net.HttpListener; $h.Prefixes.Add("https://${name}:$port/"); $h.Start(); 'ready' | Set-Content "$Out/calendar.txt"
while ($true) {
  $c = $h.GetContext(); $zip = "$($c.Request.Headers['Accept-Encoding'])" -match 'gzip'
  "$([DateTime]::UtcNow.ToString('HH:mm:ss')) $($c.Request.Url.AbsolutePath) packed=$zip by $($c.Request.UserAgent)" | Add-Content "$Out/calendar.txt"
  if ($c.Request.Url.AbsolutePath -ne '/private-try/basic.ics') { $c.Response.StatusCode = 404; $c.Response.Close(); continue }
  $c.Response.ContentType = 'text/calendar; charset=utf-8'
  if ($zip) { $c.Response.AddHeader('Content-Encoding', 'gzip'); $m = New-Object IO.MemoryStream; $z = New-Object IO.Compression.GZipStream $m, ([IO.Compression.CompressionMode]::Compress); $z.Write($body, 0, $body.Length); $z.Close(); $b = $m.ToArray() } else { $b = $body }
  $c.Response.ContentLength64 = $b.Length; $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close()
}
