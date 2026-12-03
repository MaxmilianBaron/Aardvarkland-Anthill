param([Parameter(Mandatory)][string]$Directory,[Parameter(Mandatory)][ValidateSet('x64','arm64')][string]$Arch)
$ErrorActionPreference='Stop'
$src=(Resolve-Path -LiteralPath $Directory).Path
$exe=Join-Path $src 'Aardvarkland-Anthill-Setup.exe'
$previous=$env:ANTHILL_SETUP_TEST_CACHE
$root=Join-Path $env:TEMP ('setup-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$key='HKCU:\Software\Aardvarkland\IntegrationTests\' + (Split-Path $root -Leaf)
function Invoke-Setup([string[]]$Arguments) {
    $s=[Diagnostics.ProcessStartInfo]::new($exe)
    $s.UseShellExecute=$false
    $s.RedirectStandardOutput=$true
    $s.CreateNoWindow=$true
    foreach ($a in $Arguments) { $s.ArgumentList.Add($a) }
    $p=[Diagnostics.Process]::Start($s)
    try {
        if (!$p.WaitForExit(120000)) { $p.Kill(); throw 'Setup timed out' }
        return @{Code=$p.ExitCode;Output=$p.StandardOutput.ReadToEnd().Trim()}
    } finally { $p.Dispose() }
}
try {
    if ((Invoke-Setup @('--check-selection')).Code -ne 0) {throw 'Windows version selection failed'}
    $pick=Invoke-Setup @('--detect')
    if ($pick.Code -ne 0 -or $pick.Output -ne "Anthill-Setup-$Arch.exe") {throw "Unexpected native payload: $($pick.Output)"}
    $env:ANTHILL_SETUP_TEST_CACHE=Join-Path $root 'damaged-cache'
    New-Item -ItemType Directory -Path $env:ANTHILL_SETUP_TEST_CACHE | Out-Null
    [IO.File]::WriteAllText((Join-Path $env:ANTHILL_SETUP_TEST_CACHE $pick.Output),'incomplete installer')
    if ((Invoke-Setup @('--test-directory',$root)).Code -eq 0 -or (Test-Path $key)) {throw 'Damaged package accepted'}
    $env:ANTHILL_SETUP_TEST_CACHE=$src
    if ((Invoke-Setup @('--test-directory',$root)).Code -ne 0) {throw 'Native package installation failed'}
    $installed=(Get-ItemProperty -LiteralPath $key).InstallLocation
    $active=@(Get-Content -LiteralPath (Join-Path $installed 'ACTIVE-VERSION.txt'))
    $game=Join-Path $installed ".anthill-releases/$($active[0])/Aardvarkland.exe"
    & $game --check-run
    if ($LASTEXITCODE) {throw 'Installed game could not run'}
} finally {
    if ($previous) { $env:ANTHILL_SETUP_TEST_CACHE=$previous } else {Remove-Item Env:ANTHILL_SETUP_TEST_CACHE -ErrorAction SilentlyContinue}
    if (Test-Path -LiteralPath $key) {Remove-Item -LiteralPath $key}
    $p=(Resolve-Path -LiteralPath $root).Path
    if ((Split-Path $p -Parent) -eq (Resolve-Path $env:TEMP).Path -and (Split-Path $p -Leaf) -match '^setup-test-[a-f0-9]{32}$') {
        # Windows can hold an executable mapped briefly after its process exits.
        for ($attempt = 0; $attempt -lt 20; $attempt++) {
            try { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction Stop; break }
            catch [IO.IOException] { if ($attempt -eq 19) { throw }; Start-Sleep -Milliseconds 250 }
        }
    }
}
