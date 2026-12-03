$ErrorActionPreference = 'Stop'
# Older Windows editions do not ship curl. Use the system TLS stack.
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]3072
$uri = [Uri]$env:ANTHILL_FETCH_URL
$limit = [long]$env:ANTHILL_FETCH_LIMIT
for ($redirects = 0; $redirects -le 6; $redirects++) {
    if ($uri.Scheme -ne 'https') { throw 'HTTPS required' }
    $request = [Net.HttpWebRequest]::Create($uri)
    $request.AllowAutoRedirect = $false
    $request.UserAgent = 'Aardvarkland-Anthill'
    $request.Timeout = [int]$env:ANTHILL_FETCH_TIMEOUT * 1000
    $request.ReadWriteTimeout = $request.Timeout
    $response = $request.GetResponse()
    try {
        if ([int]$response.StatusCode -ge 300 -and [int]$response.StatusCode -lt 400) {
            $location = $response.Headers['Location']
            if (!$location) { throw 'Redirect has no location' }
            $uri = New-Object Uri($uri, $location)
            continue
        }
        if ([int]$response.StatusCode -ne 200 -or $response.ContentLength -gt $limit) { throw 'Invalid download' }
        $reader = $response.GetResponseStream()
        $writer = if ($env:ANTHILL_FETCH_FILE) { [IO.File]::Open($env:ANTHILL_FETCH_FILE, 'CreateNew', 'Write') }
                  else { [Console]::OpenStandardOutput() }
        try {
            $buffer = New-Object byte[] 16384
            $total = 0
            while (($count = $reader.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $total += $count
                if ($total -gt $limit) { throw 'Download exceeds size limit' }
                $writer.Write($buffer, 0, $count)
            }
        } finally { $reader.Close(); $writer.Close() }
        exit 0
    } finally { $response.Close() }
}
throw 'Too many redirects'
