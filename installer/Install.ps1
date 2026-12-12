param(
    [Parameter(Mandatory)][ValidateSet('mpv','vlc')][string]$Player,
    [string]$Executable,
    [switch]$Portable,
    [string]$Media,
    [switch]$PluginOnly,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'

function Get-Architecture([string]$Path) {
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Path))
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Invalid Windows executable: $Path" }
        $reader.BaseStream.Position = 0x3C
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550) { throw "Invalid PE header: $Path" }
        switch ($reader.ReadUInt16()) {
            0x014C { return 'x86' }
            0x8664 { return 'x64' }
            default { throw 'This installer supports x86 and x64 Windows players.' }
        }
    } finally { $reader.Dispose() }
}

function Find-Player {
    $running = @(Get-Process -Name $Player -ErrorAction SilentlyContinue | ForEach-Object Path)
    $command = Get-Command "$Player.exe" -ErrorAction SilentlyContinue
    $candidates = @($Executable) + $running + @($command.Source)
    if ($Player -eq 'vlc') {
        $programFiles = @($env:ProgramW6432, $env:ProgramFiles, [Environment]::GetEnvironmentVariable('ProgramFiles(x86)'))
        foreach ($folder in $programFiles) {
            if ($folder) { $candidates += Join-Path $folder 'VideoLAN\VLC\vlc.exe' }
        }
    }
    foreach ($candidate in $candidates) {
        if ($candidate -and [IO.Path]::GetFileName($candidate) -ieq "$Player.exe" -and
            (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            return (Get-Item -LiteralPath $candidate).FullName
        }
    }
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = [Windows.Forms.OpenFileDialog]::new()
    try {
        $dialog.Title = "Select $Player.exe"
        $dialog.Filter = "$Player.exe|$Player.exe"
        if ($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK -and
            [IO.Path]::GetFileName($dialog.FileName) -ieq "$Player.exe") { return $dialog.FileName }
    } finally { $dialog.Dispose() }
    throw 'Installation canceled. No player was selected.'
}

function Set-Setting([string]$Name, [string]$Value, [switch]$MpvGlobal) {
    $pattern = '^\s*' + [regex]::Escape($Name) + '\s*='
    $end = $lines.Count
    $found = $false
    for ($i = 0; $i -lt $end; $i++) {
        if ($MpvGlobal -and $lines[$i] -match '^\s*\[') { $end = $i; break }
        if ($lines[$i] -match $pattern) {
            $lines[$i] = "$Name=$Value"
            $found = $true
        }
    }
    if (!$found) { $lines.Insert($end, "$Name=$Value") }
}

function Install-Payload([string]$Source, [string]$Destination) {
    $temp = "$Destination.cinema-glow-" + [guid]::NewGuid() + '.tmp'
    try {
        Copy-Item -LiteralPath $Source -Destination $temp
        if ((Get-FileHash -LiteralPath $Source).Hash -ne (Get-FileHash -LiteralPath $temp).Hash) { throw 'Staged plugin hash mismatch.' }
        if ([IO.File]::Exists($Destination)) {
            $backup = "$Destination.before-cinema-glow-" + [guid]::NewGuid() + '.bak'
            [IO.File]::Replace($temp, $Destination, $backup)
        } else { [IO.File]::Move($temp, $Destination) }
    } finally { if ([IO.File]::Exists($temp)) { [IO.File]::Delete($temp) } }
}

function Save-Settings([string]$Path) {
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path)) | Out-Null
    $temporary = "$Path.cinema-glow-" + [guid]::NewGuid() + '.tmp'
    try {
        [IO.File]::WriteAllLines($temporary, $lines, [Text.UTF8Encoding]::new($false))
        if ([IO.File]::Exists($Path)) {
            $backup = "$Path.before-cinema-glow-" + (Get-Date -Format 'yyyyMMdd-HHmmss-fff')
            [IO.File]::Replace($temporary, $Path, $backup)
        } else { [IO.File]::Move($temporary, $Path) }
    } finally {
        if ([IO.File]::Exists($temporary)) { [IO.File]::Delete($temporary) }
    }
}

function Start-PortableVlc([string]$Exe, [string]$Source) {
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($Exe)
    if ($version.FileMajorPart -ne 3 -or $version.FileMinorPart -ne 0) {
        throw "This package targets the VLC 3.0 plugin interface. Selected VLC: $($version.FileVersion)."
    }
    $playerDirectory = Split-Path -Parent $Exe
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    $stage = Join-Path $tempRoot ('cinema-glow-vlc-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    try {
        Copy-Item -LiteralPath $Exe -Destination $stage
        Get-ChildItem -LiteralPath $playerDirectory -Filter '*.dll' -File |
            Copy-Item -Destination $stage
        foreach ($directory in 'plugins', 'locale', 'lua', 'skins') {
            $path = Join-Path $playerDirectory $directory
            if (Test-Path -LiteralPath $path -PathType Container) {
                Copy-Item -LiteralPath $path -Destination $stage -Recurse
            }
        }
        $filters = Join-Path $stage 'plugins\video_filter'
        [IO.Directory]::CreateDirectory($filters) | Out-Null
        Copy-Item -LiteralPath $Source -Destination $filters -Force
        # VLC stores preferences beside its executable when this directory exists.
        [IO.Directory]::CreateDirectory((Join-Path $stage 'portable')) | Out-Null
        Invoke-PortableVlc (Join-Path $stage 'vlc.exe') $stage
    } finally {
        $resolved = (Get-Item -LiteralPath $stage).FullName
        if ([IO.Path]::GetDirectoryName($resolved) -ieq $tempRoot -and
            [IO.Path]::GetFileName($resolved) -match '^cinema-glow-vlc-[0-9a-f]{32}$') {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}

function Invoke-PortableVlc([string]$Exe, [string]$Stage) {
    $info = [Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = $Stage
    $info.EnvironmentVariables.Remove('VLC_PLUGIN_PATH')
    # VLC uses this environment marker to keep --list on the redirected streams.
    $info.EnvironmentVariables['PWD'] = $Stage
    $options = '--ignore-config --no-one-instance --no-one-instance-when-started-from-file --no-plugins-cache'
    $info.Arguments = "$options -I dummy --list"
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $probe = [Diagnostics.Process]::Start($info)
    try {
        $listing = $probe.StandardOutput.ReadToEndAsync()
        $diagnostics = $probe.StandardError.ReadToEndAsync()
        if (!$probe.WaitForExit(15000)) {
            $probe.Kill()
            throw 'VLC did not finish checking the plugin within 15 seconds.'
        }
        if ($probe.ExitCode -ne 0 -or $listing.GetAwaiter().GetResult() -notmatch '(?m)^\s*cinema_glow_embedded\s+') {
            $detail = $diagnostics.GetAwaiter().GetResult().Trim()
            throw "VLC could not discover the Cinema Glow module for this architecture and release. $detail"
        }
    } finally { $probe.Dispose() }
    $info.Arguments = "$options --no-media-library --no-crashdump --avcodec-hw=none --video-filter=cinema-glow-portable"
    if ($Media) {
        $file = Get-Item -LiteralPath $Media
        if ($file.PSIsContainer) { throw 'Select a video file.' }
        $info.Arguments += ' "' + $file.FullName + '"'
    }
    $info.CreateNoWindow = $false
    $info.RedirectStandardOutput = $false
    $info.RedirectStandardError = $false
    $session = [Diagnostics.Process]::Start($info)
    try { $session.WaitForExit() } finally { $session.Dispose() }
}

if ($Portable -and ($Player -ne 'vlc' -or $PluginOnly -or $Uninstall)) {
    throw 'Portable mode applies to VLC playback.'
}
if ($Executable -and ([IO.Path]::GetFileName($Executable) -ine "$Player.exe" -or
    !(Test-Path -LiteralPath $Executable -PathType Leaf))) {
    throw "Player executable not found: $Executable"
}
$exe = Find-Player
if (!$Portable -and (Get-Process -Name $Player -ErrorAction SilentlyContinue)) { throw "Close $Player and run the installer again." }
$arch = Get-Architecture $exe
$playerFolder = Split-Path -Parent $exe
$dll = if ($Player -eq 'mpv') { 'cinema_glow.dll' } else { 'libcinema_glow_plugin.dll' }
# Resolve uninstall before requiring a release payload.
if ($Uninstall) {
    if ($Player -eq 'vlc') {
        $destination = Join-Path $playerFolder 'plugins\video_filter\libcinema_glow_plugin.dll'
        if (Test-Path -LiteralPath $destination) {
            if (!$PluginOnly) {
                $arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $PSCommandPath +
                    '" -Player vlc -Uninstall -PluginOnly -Executable "' + $exe + '"'
                $worker = Start-Process -FilePath "$PSHOME\powershell.exe" -Verb RunAs -ArgumentList $arguments -Wait -PassThru
                if ($worker.ExitCode -ne 0) { throw 'VLC uninstall failed.' }
            } else { Remove-Item -LiteralPath $destination -Force }
        }
        if ($PluginOnly) { exit 0 }
        $config = Join-Path $env:APPDATA 'vlc\vlcrc'
        if ([IO.File]::Exists($config)) {
            $lines = [Collections.Generic.List[string]]::new()
            $lines.AddRange([IO.File]::ReadAllLines($config))
            for ($i=0; $i -lt $lines.Count; $i++) {
                if ($lines[$i] -match '^\s*video-filter\s*=') {
                    $remaining = @(($lines[$i] -split '=',2)[1] -split ':(?![^{]*\})' | Where-Object { $_ -and $_ -notmatch '^\s*cinema[-_]glow(?:\{|$)' })
                    $lines[$i] = 'video-filter=' + ($remaining -join ':')
                }
            }
            Save-Settings $config
        }
    } else {
        if ($env:MPV_HOME) { $configFolder = $env:MPV_HOME }
        elseif (Test-Path -LiteralPath (Join-Path $playerFolder 'portable_config')) { $configFolder = Join-Path $playerFolder 'portable_config' }
        else { $configFolder = Join-Path $env:APPDATA 'mpv' }
        $destination = Join-Path $configFolder 'scripts\cinema_glow.dll'
        if (Test-Path -LiteralPath $destination) { Remove-Item -LiteralPath $destination -Force }
    }
    Write-Host 'Plugin removed. Shared player settings and backups were preserved; see README for optional restoration.'
    exit 0
}
$source = Join-Path $PSScriptRoot "payload\$arch\$dll"
if (!(Test-Path -LiteralPath $source -PathType Leaf) -and $Player -eq 'vlc') {
    $repositoryRoot = Split-Path -Parent $PSScriptRoot
    $sourceBuild = Join-Path $repositoryRoot "vlc\build\$arch\$dll"
    if ($Portable -and $arch -eq 'x86') {
        $alternateBuild = Join-Path $repositoryRoot "updated-plugin\$dll"
        if ((Test-Path -LiteralPath $alternateBuild -PathType Leaf) -and
            (!(Test-Path -LiteralPath $sourceBuild -PathType Leaf) -or
                (Get-Item -LiteralPath $alternateBuild).LastWriteTimeUtc -gt
                (Get-Item -LiteralPath $sourceBuild).LastWriteTimeUtc)) {
            $sourceBuild = $alternateBuild
        }
    }
    if (Test-Path -LiteralPath $sourceBuild -PathType Leaf) {
        $source = $sourceBuild
    }
}
if (!(Test-Path -LiteralPath $source -PathType Leaf)) {
    throw "Missing $arch plugin. In a source checkout, build it with vlc\Build.ps1 -Architecture $arch and the required VLC 3.0.23 headers and toolchain. For a release, extract the complete Windows ZIP and run its launcher."
}
if ((Get-Architecture $source) -ne $arch) { throw 'The plugin architecture does not match the player.' }

if ($Portable) {
    Start-PortableVlc $exe $source
    exit 0
}

if ($Player -eq 'vlc') {
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    if ($version.FileMajorPart -ne 3 -or $version.FileMinorPart -ne 0 -or $version.FileBuildPart -ne 23) {
        throw 'This release supports VLC 3.0.23. The selected VLC version is different.'
    }
    $filterFolder = Join-Path $playerFolder 'plugins\video_filter'
    if (!(Test-Path -LiteralPath $filterFolder -PathType Container)) { throw 'VLC video filter folder not found.' }
    $destination = Join-Path $filterFolder $dll
    $needsCopy = !(Test-Path -LiteralPath $destination) -or
        (Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $destination).Hash
    if ($needsCopy -and !$PluginOnly) {
        $arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $PSCommandPath +
            '" -Player vlc -PluginOnly -Executable "' + $exe + '"'
        $worker = Start-Process -FilePath "$PSHOME\powershell.exe" -Verb RunAs -ArgumentList $arguments -Wait -PassThru
        if ($worker.ExitCode -ne 0) { throw 'VLC plugin installation did not finish.' }
    } elseif ($needsCopy) {
        Install-Payload $source $destination
    }
    if ((Get-FileHash -LiteralPath $destination).Hash -ne (Get-FileHash -LiteralPath $source).Hash) {
        throw 'The installed VLC plugin could not be verified.'
    }
    if ($PluginOnly) { exit 0 }

    $config = Join-Path $env:APPDATA 'vlc\vlcrc'
    $lines = [Collections.Generic.List[string]]::new()
    if ([IO.File]::Exists($config)) { $lines.AddRange([IO.File]::ReadAllLines($config)) }
    $current = $lines | Where-Object { $_ -match '^\s*video-filter\s*=' } | Select-Object -Last 1
    $filters = @()
    if ($current) {
        $filters = @(($current -split '=',2)[1] -split ':(?![^{]*\})' |
            Where-Object { $_ -and $_ -notmatch '^\s*cinema[-_]glow(?:\{|$)' })
    }
    Set-Setting 'video-filter' ((@($filters) + 'cinema-glow') -join ':')
    Set-Setting 'avcodec-hw' 'none'
    Save-Settings $config
} else {
    if ($env:MPV_HOME) { $configFolder = $env:MPV_HOME }
    elseif (Test-Path -LiteralPath (Join-Path $playerFolder 'portable_config')) {
        $configFolder = Join-Path $playerFolder 'portable_config'
    } else { $configFolder = Join-Path $env:APPDATA 'mpv' }
    $scripts = Join-Path $configFolder 'scripts'
    [IO.Directory]::CreateDirectory($scripts) | Out-Null
    $destination = Join-Path $scripts $dll
    Install-Payload $source $destination
    if ((Get-FileHash -LiteralPath $destination).Hash -ne (Get-FileHash -LiteralPath $source).Hash) {
        throw 'The installed mpv plugin could not be verified.'
    }
    $oldScript = Join-Path $scripts 'cinema-glow.lua'
    if (Test-Path -LiteralPath $oldScript) {
        $backup = Join-Path $configFolder ('cinema-glow-previous-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.bak')
        Move-Item -LiteralPath $oldScript -Destination $backup
    }
    $options = Join-Path $configFolder 'script-opts'
    [IO.Directory]::CreateDirectory($options) | Out-Null
    $settings = Join-Path $options 'cinema-glow.conf'
    if (!(Test-Path -LiteralPath $settings)) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'cinema-glow.conf') -Destination $settings
    }
    $config = Join-Path $configFolder 'mpv.conf'
    $lines = [Collections.Generic.List[string]]::new()
    if ([IO.File]::Exists($config)) { $lines.AddRange([IO.File]::ReadAllLines($config)) }
    Set-Setting 'vo' 'gpu-next' -MpvGlobal
    Set-Setting 'border-background' 'color' -MpvGlobal
    Save-Settings $config
}
Write-Host "Cinema Glow ($arch) is installed. Open $Player normally."
