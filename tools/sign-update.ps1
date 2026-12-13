param(
    [Parameter(Mandatory)][ValidatePattern('^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')][string]$Tag,
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$ProtectedKey,
    [ValidateSet("x64","x86","arm64","win7-x64","win7-x86","linux-x64","linux-x86","linux-arm64","linux-armhf","macos")][string]$Architecture="x64",
    [string]$GameExecutable,
    [switch]$PreviousLauncher
)
$ErrorActionPreference = 'Stop'
$Package = (Resolve-Path -LiteralPath $Package).ProviderPath
$ProtectedKey = (Resolve-Path -LiteralPath $ProtectedKey).ProviderPath
$folder = Split-Path -Parent $Package
$pinned = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot '../assets/update-rsa-public.bin'))
$suffix = if ($Architecture -eq "x64") { "" } else { "-$Architecture" }
$prefix = if ($PreviousLauncher) { "Aardvarkland-Demo" } else { "Aardvarkland-Anthill" }
$desktop = $Architecture -eq 'macos' -or $Architecture.StartsWith('linux-')
$expected = "$prefix-Windows$suffix.zip"
if ($desktop) {
    if ($PreviousLauncher -or !$GameExecutable) { throw 'Supply the executable from the selected desktop package.' }
    $expected = if ($Architecture -eq 'macos') { 'Aardvarkland-Anthill-Mac.dmg' }
        else { "Anthill-Linux-$($Architecture.Substring(6)).tar.gz" }
}
if ((Split-Path -Leaf $Package) -cne $expected) {
    throw 'The package name does not match the selected update channel.'
}
$plain = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($ProtectedKey), $null,
    [Security.Cryptography.DataProtectionScope]::CurrentUser)
try {
    $key = [Security.Cryptography.CngKey]::Import($plain, [Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob)
    try {
        $signer = [Security.Cryptography.RSACng]::new($key)
        try {
            $public = $signer.Key.Export([Security.Cryptography.CngKeyBlobFormat]::GenericPublicBlob)
            if ([Convert]::ToBase64String($public) -cne [Convert]::ToBase64String($pinned)) {
                throw 'The key does not match the verification key compiled into the launcher.'
            }
            $digest = (Get-FileHash -LiteralPath $Package -Algorithm SHA256).Hash.ToLowerInvariant()
            $text = "anthill-update-2$suffix`n$Tag`n$digest`n"
            if ($desktop) {
                $pem = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot '../assets/update-rsa-public.pem')
                if ($signer.ExportSubjectPublicKeyInfoPem().Trim() -cne $pem.Replace("`r", "").Trim()) {
                    throw 'The desktop public key does not match the signing key.'
                }
                $binary = (Get-FileHash -LiteralPath $GameExecutable -Algorithm SHA256).Hash.ToLowerInvariant()
                $history = Get-Content -Raw -Encoding utf8 -LiteralPath (Join-Path $PSScriptRoot '../CHANGELOG.md')
                $entry = ($history.Replace("`r", "") -split '(?m)^## ' | Where-Object { $_.StartsWith("$Tag`n") })
                if (!$entry) { throw 'No changelog entry for this release.' }
                $text += "$binary`n$($entry.Trim())`n"
            }
            $manifest = [Text.Encoding]::UTF8.GetBytes($text)
            if ($manifest.Length -gt 16384) { throw 'Update manifest exceeds 16 KiB.' }
            $signature = $signer.SignData($manifest, [Security.Cryptography.HashAlgorithmName]::SHA256,
                [Security.Cryptography.RSASignaturePadding]::Pkcs1)
            [IO.File]::WriteAllBytes((Join-Path $folder "$prefix-Update-v2$suffix.txt"), $manifest)
            [IO.File]::WriteAllBytes((Join-Path $folder "$prefix-Update-v2$suffix.sig"), $signature)
        } finally { $signer.Dispose() }
    } finally { $key.Dispose() }
} finally { [Array]::Clear($plain, 0, $plain.Length) }
