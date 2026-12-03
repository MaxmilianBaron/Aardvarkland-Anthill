param(
    [Parameter(Mandatory)][ValidateSet('x86','x64','arm64','win7-x86','win7-x64')][string]$Architecture,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$SetupFont
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).ProviderPath
$out = [IO.Path]::GetFullPath($OutputDirectory)
$font = (Resolve-Path -LiteralPath $SetupFont).ProviderPath
$legacy = $Architecture.StartsWith('win7-')
$nativeArch = $Architecture -replace '^win7-',''
$cpu = @{x86='i686'; x64='x86_64'; arm64='aarch64'}[$nativeArch]
$target = if ($legacy) { "$cpu-win7-windows-msvc" } else { "$cpu-pc-windows-gnullvm" }
$oldPath = $env:Path
$env:Path = (Join-Path $env:USERPROFILE '.cargo/bin') + ';' + $env:Path
$linker = (Get-Command "$cpu-w64-mingw32-clang.exe").Source
$linkerKey = 'CARGO_TARGET_' + $target.ToUpperInvariant().Replace('-', '_') + '_LINKER'
$envVars = @('ANTHILL_SETUP_FONT','ANTHILL_PAYLOAD','CARGO_ENCODED_RUSTFLAGS',$linkerKey)
$previous = @{}
foreach ($key in $envVars) { $previous[$key] = [Environment]::GetEnvironmentVariable($key) }
Push-Location $root
try {
    if (!$legacy) { [Environment]::SetEnvironmentVariable($linkerKey,$linker) }
    $cache = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $root 'build/desktop-target' }
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$root=."
    $buildArgs = @('build','--release','--locked','--target',$target,'--target-dir',$cache)
    $setupFeatures = 'package-setup'
    if ($legacy) {
        $env:CARGO_ENCODED_RUSTFLAGS += [char]31 + '-Ctarget-feature=+crt-static'
        $buildArgs += '-Zbuild-std=std,panic_abort','--features','win7'
        $setupFeatures += ',win7'
    } else { $buildArgs += '--offline' }
    & cargo @buildArgs --bin aardvarkland --bin anthill_launcher
    if ($LASTEXITCODE) { throw "Windows $Architecture build failed." }
    $bin = Join-Path $cache "$target/release"
    $stage = Join-Path $cache "package-$Architecture"
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    [IO.Directory]::CreateDirectory($out) | Out-Null
    $version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"\r?$').Groups[1].Value
    if (!$version) { throw 'Missing package version' }
    Copy-Item -LiteralPath (Join-Path $bin 'aardvarkland.exe') -Destination (Join-Path $stage 'Aardvarkland.exe') -Force
    Copy-Item -LiteralPath (Join-Path $bin 'anthill_launcher.exe') -Destination (Join-Path $stage 'Aardvarkland-Launcher.exe') -Force
    Copy-Item -LiteralPath LICENSE.txt,tools/START-HERE.txt -Destination $stage -Force
    [IO.File]::WriteAllText((Join-Path $stage 'DEMO-VERSION.txt'), "v$version" + [char]10, [Text.Encoding]::ASCII)
    $suffix = if ($Architecture -eq 'x64') { '' } else { "-$Architecture" }
    $zip = Join-Path $out "Aardvarkland-Demo-Windows$suffix.zip"
    $names = 'Aardvarkland.exe','Aardvarkland-Launcher.exe','DEMO-VERSION.txt','LICENSE.txt','START-HERE.txt'
    if ($legacy) {
        # Explicit ZipInfo entries give the stock Windows 7 reader stored, UTF-8 member names.
        $zipCode='import sys,zipfile; from pathlib import Path; z=zipfile.ZipFile(sys.argv[1],"w",compression=zipfile.ZIP_STORED); [z.write(Path(sys.argv[2])/n,n) for n in sys.argv[3:]]; z.close()'
        & python -c $zipCode $zip $stage @names
        if ($LASTEXITCODE) { throw 'Legacy ZIP creation failed.' }
    } else { Compress-Archive -LiteralPath @($names | ForEach-Object { Join-Path $stage $_ }) -DestinationPath $zip -Force }
    $env:ANTHILL_SETUP_FONT = $font
    $env:ANTHILL_PAYLOAD = $stage
    & cargo @buildArgs --features $setupFeatures --bin anthill-setup
    if ($LASTEXITCODE) { throw "Windows $Architecture setup build failed." }
    Copy-Item -LiteralPath (Join-Path $bin 'anthill-setup.exe') -Destination (Join-Path $out "Anthill-Setup-$Architecture.exe") -Force
} finally {
    foreach ($key in $envVars) {
        if ([string]::IsNullOrEmpty($previous[$key])) { Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue }
        else { [Environment]::SetEnvironmentVariable($key,$previous[$key]) }
    }
    $env:Path = $oldPath
    Pop-Location
}
