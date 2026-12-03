param([Parameter(Mandatory)][string]$PackageDirectory)
$ErrorActionPreference = 'Stop'
$directory = (Resolve-Path -LiteralPath $PackageDirectory).ProviderPath
$testRoot = Join-Path $env:TEMP ('setup-test-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($testRoot) | Out-Null
$portable = Join-Path $testRoot 'portable'
Expand-Archive -LiteralPath (Join-Path $directory 'Aardvarkland-Anthill-Windows.zip') -DestinationPath $portable
$tag = (Get-Content -LiteralPath (Join-Path $portable 'VERSION.txt') -Raw).Trim()
$setup = Join-Path $directory 'Aardvarkland-Anthill-Setup.exe'
$start = [Diagnostics.ProcessStartInfo]::new($setup)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardError = $true
$start.ArgumentList.Add('--test-directory')
$start.ArgumentList.Add($testRoot)
$process = [Diagnostics.Process]::Start($start)
try {
    $stderr = $process.StandardError.ReadToEndAsync()
    if (!$process.WaitForExit(120000)) {
        $process.Kill($true)
        throw 'Installer smoke test timed out after 120 seconds.'
    }
    if ($process.ExitCode -ne 0) {
        $detail = $stderr.GetAwaiter().GetResult().Trim()
        throw "Installer smoke test failed with exit code $($process.ExitCode). $detail"
    }
} finally { $process.Dispose() }
$install = Join-Path $testRoot 'Programs/Aardvarkland Anthill'
$active = @(Get-Content -LiteralPath (Join-Path $install 'ACTIVE-VERSION.txt'))
if ($active.Length -ne 2 -or $active[0] -cne $tag) { throw 'Setup activated an unexpected version.' }
$payload = Join-Path $install ".anthill-releases/$tag"
foreach ($file in 'Aardvarkland.exe','Aardvarkland-Launcher.exe','VERSION.txt','LICENSE.txt','START-HERE.txt') {
    $expected = (Get-FileHash -LiteralPath (Join-Path $portable $file)).Hash
    $actual = (Get-FileHash -LiteralPath (Join-Path $payload $file)).Hash
    if ($actual -cne $expected) { throw "Setup and portable builds differ ($file)." }
}
$key = 'HKCU:\Software\Aardvarkland\IntegrationTests\' + (Split-Path -Leaf $testRoot)
$registered = Get-ItemProperty -LiteralPath $key
if ($registered.InstallLocation -ne $install -or $registered.DisplayVersion -cne $tag.TrimStart('v')) {
    throw 'Windows registered the wrong installation.'
}
Write-Output "Installer, portable payload and Windows registration match $tag."
Remove-Item -LiteralPath $key
$resolved = (Resolve-Path -LiteralPath $testRoot).ProviderPath
if ((Split-Path -Parent $resolved) -ne (Resolve-Path -LiteralPath $env:TEMP).ProviderPath -or
    (Split-Path -Leaf $resolved) -notmatch '^setup-test-[a-f0-9]{32}$') { throw 'Unexpected installer test directory.' }
Remove-Item -LiteralPath $resolved -Recurse -Force
