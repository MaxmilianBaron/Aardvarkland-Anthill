$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    $cargoPath = if ($cargo) { $cargo.Source } else { Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe' }
    $toolchain = Split-Path (Get-Command g++).Source
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $toolchain 'clang.exe'
    & $cargoPath build --release --offline --target x86_64-pc-windows-gnullvm --target-dir build/cargo --bin anthill_launcher
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item -LiteralPath 'build/cargo/x86_64-pc-windows-gnullvm/release/anthill_launcher.exe' -Destination 'build/Aardvarkland-Launcher.exe' -Force
    $env:ANTHILL_LAUNCHER_PAYLOAD = (Resolve-Path build/Aardvarkland-Launcher.exe).Path
    & $cargoPath build --release --offline --target x86_64-pc-windows-gnullvm --target-dir build/cargo --bin aardvarkland --features bundled-launcher
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item -LiteralPath 'build/cargo/x86_64-pc-windows-gnullvm/release/aardvarkland.exe' -Destination 'build/Aardvarkland.exe' -Force
} finally { Pop-Location }
