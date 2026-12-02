param(
    [Parameter(Mandatory)][ValidatePattern('^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')][string]$Tag,
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$ProtectedKey
)
$ErrorActionPreference = 'Stop'
$Package = (Resolve-Path -LiteralPath $Package).ProviderPath
$ProtectedKey = (Resolve-Path -LiteralPath $ProtectedKey).ProviderPath
$folder = Split-Path -Parent $Package
$pinned = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot '../assets/update-rsa-public.bin'))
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
            $manifest = [Text.Encoding]::ASCII.GetBytes("anthill-update-2`n$Tag`n$digest`n")
            $signature = $signer.SignData($manifest, [Security.Cryptography.HashAlgorithmName]::SHA256,
                [Security.Cryptography.RSASignaturePadding]::Pkcs1)
            [IO.File]::WriteAllBytes((Join-Path $folder 'Aardvarkland-Demo-Update-v2.txt'), $manifest)
            [IO.File]::WriteAllBytes((Join-Path $folder 'Aardvarkland-Demo-Update-v2.sig'), $signature)
        } finally { $signer.Dispose() }
    } finally { $key.Dispose() }
} finally { [Array]::Clear($plain, 0, $plain.Length) }
