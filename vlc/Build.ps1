param(
    [Parameter(Mandatory)][string]$VlcHeaders,
    [Parameter(Mandatory)][string]$MingwHeaders,
    [Parameter(Mandatory)][string]$LlvmBin,
    [ValidateSet('x86','x64')][string]$Architecture = 'x64',
    [string]$Rustc = 'rustc',
    [string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
if (!$OutputDirectory) { $OutputDirectory = Join-Path $PSScriptRoot "build\$Architecture" }
function Invoke-Compiler([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with code $LASTEXITCODE" }
}

$is32 = $Architecture -eq 'x86'
$cpu = if ($is32) { 'i686' } else { 'x86_64' }
$machine = if ($is32) { 'i386' } else { 'i386:x86-64' }
$emulation = if ($is32) { 'i386pe' } else { 'i386pep' }
$entry = if ($is32) { 'cinema_glow_dll_entry@12' } else { 'cinema_glow_dll_entry' }
$screen = if ($is32) { 'GetSystemMetrics@4' } else { 'GetSystemMetrics' }
$work = Join-Path ([IO.Path]::GetTempPath()) ('cinema-glow-build-' + [guid]::NewGuid())
[IO.Directory]::CreateDirectory($work) | Out-Null
$filter = Join-Path $work 'filter.o'
$core = Join-Path $work 'glow.a'
$plugin = Join-Path $OutputDirectory 'libcinema_glow_plugin.dll'

try {
    Invoke-Compiler $Rustc @('--edition=2021', "--target=$cpu-pc-windows-gnu", '--crate-type=staticlib',
        '-Cpanic=abort', '-O', (Join-Path $PSScriptRoot 'src\glow.rs'), '-o', $core)
    Invoke-Compiler (Join-Path $LlvmBin 'clang.exe') @("--target=$cpu-w64-windows-gnu", '-O2',
        '-D__PLUGIN__', '-ffreestanding', '-I', $VlcHeaders, '-isystem', $MingwHeaders,
        '-c', (Join-Path $PSScriptRoot 'src\filter.c'), '-o', $filter)
    # These symbols are the VLC 3.0.23 filter ABI imports used by the adapter.
    $dlls = @{
        libvlccore = @('picture_CopyProperties','picture_Release','vlc_Log')
        msvcrt = @('abort','calloc','free','getenv','memcmp','memcpy','memset','strcmp')
        user32 = @($screen)
    }
    foreach ($name in $dlls.Keys) {
        $definition = Join-Path $work "$name.def"
        [IO.File]::WriteAllLines($definition, (@("LIBRARY $name.dll", 'EXPORTS') + $dlls[$name]))
        Invoke-Compiler (Join-Path $LlvmBin 'llvm-dlltool.exe') @('-m', $machine, '-k', '-d',
            $definition, '-l', (Join-Path $work "$name.a"))
    }
    [IO.Directory]::CreateDirectory($OutputDirectory) | Out-Null
    Invoke-Compiler (Join-Path $LlvmBin 'ld.lld.exe') @('-m', $emulation, '--shared',
        "--entry=$entry", '-o', $plugin, $filter, $core,
        (Join-Path $work 'libvlccore.a'), (Join-Path $work 'msvcrt.a'), (Join-Path $work 'user32.a'))
    Write-Output $plugin
} finally {
    foreach ($name in 'filter.o','glow.a','libvlccore.def','libvlccore.a','msvcrt.def','msvcrt.a','user32.def','user32.a') {
        $item = Join-Path $work $name
        if (Test-Path -LiteralPath $item) { Remove-Item -LiteralPath $item }
    }
    Remove-Item -LiteralPath $work -ErrorAction SilentlyContinue
}
