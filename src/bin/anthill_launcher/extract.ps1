$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($env:ANTHILL_ARCHIVE)
try {
    foreach ($name in $env:ANTHILL_MEMBERS.Split('|')) {
        $entry = $zip.GetEntry($name)
        if (!$entry -or $entry.Length -gt 128MB) { throw 'Missing or oversized game file' }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, [IO.Path]::Combine($env:ANTHILL_STAGE, $name), $false)
    }
} finally { $zip.Dispose() }
