param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$SetupFont,
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
$SetupFont = (Resolve-Path -LiteralPath $SetupFont).ProviderPath
$OutputDirectory = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$root = Split-Path -Parent $PSScriptRoot
$zip = Join-Path $OutputDirectory 'Aardvarkland-Anthill-Windows.zip'
$setup = Join-Path $OutputDirectory 'Aardvarkland-Anthill-Setup.exe'
$originalFont = $env:ANTHILL_SETUP_FONT
$originalPayload = $env:ANTHILL_PAYLOAD
if ((Test-Path -LiteralPath $zip) -or (Test-Path -LiteralPath $setup)) {
    throw 'Choose a new package output directory.'
}
Push-Location $root
try {
    if (!$NoBuild) {
        & './build.ps1'
        if ($LASTEXITCODE -ne 0) { throw 'Windows build failed.' }
    }
    $version = [regex]::Match((Get-Content -LiteralPath 'Cargo.toml' -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"\r?$').Groups[1].Value
    if (!$version) { throw 'The game version is missing from Cargo.toml.' }
    $work = Join-Path $root ('build/package-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($OutputDirectory) | Out-Null
    [IO.Directory]::CreateDirectory($work) | Out-Null
    $payload = Join-Path $work 'payload'
    [IO.Directory]::CreateDirectory($payload) | Out-Null
    Copy-Item -LiteralPath 'build/Aardvarkland.exe','build/Aardvarkland-Launcher.exe','LICENSE.txt','tools/START-HERE.txt' -Destination $payload
    [IO.File]::WriteAllText((Join-Path $payload 'VERSION.txt'), "v$version`n", [Text.Encoding]::ASCII)
    Compress-Archive -LiteralPath (Get-ChildItem -LiteralPath $payload -File).FullName -DestinationPath $zip

    $resource = Join-Path $work 'icon.o'
    $windres = (Get-Command llvm-windres.exe).Source
    & $windres --input assets/anthill.rc --output-format=coff --output $resource
    if ($LASTEXITCODE -ne 0) { throw 'Could not compile installer resource.' }
    $linker = Join-Path (Split-Path $windres) 'clang.exe'
    $rustc = Get-Command rustc -ErrorAction SilentlyContinue
    $rustcPath = if ($rustc) { $rustc.Source } else { Join-Path $env:USERPROFILE '.cargo/bin/rustc.exe' }
    $env:ANTHILL_PAYLOAD = $payload
    $env:ANTHILL_SETUP_FONT = $SetupFont
    & $rustcPath tools/anthill_setup.rs --edition 2021 --target x86_64-pc-windows-gnullvm -O -C "linker=$linker" `
        -C "link-arg=$resource" --remap-path-prefix "$root=." -o $setup
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the installer.' }
    Write-Output "Packaged Aardvarkland: Anthill v$version in $OutputDirectory"
} finally {
    $env:ANTHILL_PAYLOAD = $originalPayload
    $env:ANTHILL_SETUP_FONT = $originalFont
    Pop-Location
}
