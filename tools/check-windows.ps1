param([switch]$Desktop, [switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$previousProfile = $env:AARDVARKLAND_SAVE_DIR
Push-Location $root
try {
    if (!$NoBuild) {
        & './build.ps1'
        if ($LASTEXITCODE -ne 0) { throw 'Windows build failed.' }
    }
    $toolchain = Split-Path (Get-Command llvm-windres.exe).Source
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $toolchain 'clang.exe'
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    $cargoPath = if ($cargo) { $cargo.Source } else { Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe' }
    & $cargoPath test --release --offline --locked --target x86_64-pc-windows-gnullvm --target-dir build/cargo
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
    $env:AARDVARKLAND_SAVE_DIR = Join-Path $root ('build/test-profile-' + [guid]::NewGuid().ToString('N'))
    $checks = @('--check', '--check-run', '--check-combat', '--check-secrets',
        '--check-assets', '--check-cover', '--check-sectors', '--check-bodies', '--check-nursery', '--check-feedback',
        '--check-foundry', '--check-save', '--check-lost-survey', '--check-amber-workshop',
        '--check-foundry-forge', '--check-roots-workshop', '--check-survey-instruments',
        '--check-relay-transmitter', '--check-vault-pumps', '--check-spillway', '--check-viewmodels')
    if ($Desktop) { $checks += @('--check-window', '--check-audio') }
    foreach ($check in $checks) {
        Write-Output "Running $check"
        & './build/Aardvarkland.exe' $check
        if ($LASTEXITCODE -ne 0) { throw "Game check failed ($check)." }
    }
} finally {
    $env:AARDVARKLAND_SAVE_DIR = $previousProfile
    Pop-Location
}
