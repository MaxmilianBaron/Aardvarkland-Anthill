param([Parameter(Mandatory)][string]$Directory, [Parameter(Mandatory)][ValidateSet('x86','x64','arm64','win7-x86','win7-x64')][string]$Arch)
$ErrorActionPreference='Stop'
$src=(Resolve-Path -LiteralPath $Directory).Path
$stage=Join-Path $env:TEMP ('anthill-package-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($stage) | Out-Null
$suffix=if ($Arch -eq 'x64') { '' } else { "-$Arch" }
$old=$env:AARDVARKLAND_SAVE_DIR
try {
    Copy-Item -LiteralPath (Join-Path $src "Anthill-Setup-$Arch.exe") -Destination (Join-Path $stage 'Aardvarkland-Anthill-Setup.exe')
    Copy-Item -LiteralPath (Join-Path $src "Aardvarkland-Anthill-Windows$suffix.zip") -Destination (Join-Path $stage 'Aardvarkland-Anthill-Windows.zip')
    & (Join-Path $PSScriptRoot '../check-package.ps1') -PackageDirectory $stage
    Expand-Archive (Join-Path $stage 'Aardvarkland-Anthill-Windows.zip') -DestinationPath (Join-Path $stage 'game')
    $game=Join-Path $stage 'game/Aardvarkland.exe'
    if ($Arch -like 'win7-*') {
        foreach ($file in $game,(Join-Path $stage 'game/Aardvarkland-Launcher.exe'),(Join-Path $src "Anthill-Setup-$Arch.exe")) {
            & python (Join-Path $PSScriptRoot 'check-pe.py') $file ($Arch -replace '^win7-','') --win7
            if ($LASTEXITCODE) {throw 'Windows 7 compatibility check failed'}
        }
    }
    $env:AARDVARKLAND_SAVE_DIR=Join-Path $stage 'profile'
    foreach ($check in '--check','--check-run','--check-combat','--check-clear','--check-save','--check-window') {
        & $game $check
        if ($LASTEXITCODE) {throw "$Arch failed $check ($LASTEXITCODE)"}
    }
} finally {
    $env:AARDVARKLAND_SAVE_DIR=$old
    $resolved=(Resolve-Path -LiteralPath $stage).Path
    if ((Split-Path -Parent $resolved) -eq (Resolve-Path $env:TEMP).Path -and (Split-Path -Leaf $resolved) -match '^anthill-package-[a-f0-9]{32}$') {
        # Windows can hold an executable mapped briefly after its process exits.
        for ($attempt = 0; $attempt -lt 20; $attempt++) {
            try { Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction Stop; break }
            catch [IO.IOException] { if ($attempt -eq 19) { throw }; Start-Sleep -Milliseconds 250 }
        }
    }
}
