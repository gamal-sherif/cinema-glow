#Requires -Version 5.1
# Explicit, checksum-verified update. Never launches downloaded code automatically.
param([Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')][string]$Repository,
      [Parameter(Mandatory)][ValidateSet('mpv','vlc')][string]$Player,
      [string]$Destination = (Join-Path $env:USERPROFILE 'Downloads'))
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$asset = "cinema-glow-$Player-windows.zip"
$release = Invoke-RestMethod "https://api.github.com/repos/$Repository/releases/latest" -Headers @{'User-Agent'='Cinema-Glow-Updater'}
$folder = Join-Path $Destination ("Cinema-Glow-" + $release.tag_name + "-" + [guid]::NewGuid().ToString('N'))
if ($release.tag_name -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Unexpected release tag.' }
[IO.Directory]::CreateDirectory($folder) | Out-Null
foreach ($name in @($asset,'SHA256SUMS.txt')) {
    $entry = @($release.assets | Where-Object { $_.name -ceq $name })
    if ($entry.Count -ne 1) { throw "Missing or ambiguous release asset: $name" }
    $url = "https://github.com/$Repository/releases/download/$($release.tag_name)/$name"
    Invoke-WebRequest -UseBasicParsing $url -OutFile (Join-Path $folder $name)
}
$line = @(Get-Content (Join-Path $folder 'SHA256SUMS.txt') | Where-Object { $_ -match ('^[0-9a-fA-F]{64}\s+\*?' + [regex]::Escape($asset) + '$') })
if ($line.Count -ne 1 -or (Get-FileHash (Join-Path $folder $asset) -Algorithm SHA256).Hash -ine $line[0].Substring(0,64)) { throw 'Release checksum mismatch.' }
Expand-Archive -LiteralPath (Join-Path $folder $asset) -DestinationPath (Join-Path $folder 'extracted')
Write-Host "Verified update extracted to $folder\extracted. Close the player, then run Install Cinema Glow.cmd yourself."
