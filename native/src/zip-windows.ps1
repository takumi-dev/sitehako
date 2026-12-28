$ErrorActionPreference = 'Stop'
[AppContext]::SetSwitch('Switch.System.IO.Compression.ZipFile.UseBackslash', $false)
Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
$folder = $env:SITEHAKO_ZIP_SOURCE
$path = $env:SITEHAKO_ZIP_OUTPUT
[IO.Compression.ZipFile]::CreateFromDirectory($folder, $path, [IO.Compression.CompressionLevel]::Optimal, $false, [Text.Encoding]::UTF8)

# Deflated entries can be non-seekable. Hash both streams directly, without
# PowerShell path expansion or loading an entire downloaded file into memory.
$archive = [IO.Compression.ZipFile]::OpenRead($path)
$sha = [System.Security.Cryptography.SHA256]::Create()
try {
    $checked = 0
    foreach ($file in [IO.Directory]::EnumerateFiles($folder, '*', [IO.SearchOption]::AllDirectories)) {
        $relative = $file.Substring($folder.Length + 1).Replace([char]92, [char]47)
        $entry = $archive.GetEntry($relative)
        if ($null -eq $entry) { throw 'Missing ZIP entry' }
        $original = [IO.File]::OpenRead($file)
        try {
            if ($original.Length -ne $entry.Length) { throw 'Truncated ZIP entry' }
            $expected = [Convert]::ToBase64String($sha.ComputeHash($original))
        } finally { $original.Dispose() }
        $decoded = $entry.Open()
        try {
            $actual = [Convert]::ToBase64String($sha.ComputeHash($decoded))
        } finally { $decoded.Dispose() }
        if ($actual -cne $expected) { throw 'ZIP content mismatch' }
        $checked++
    }
    $total = 0
    foreach ($item in $archive.Entries) {
        if ($item.Name.Length -gt 0) { $total++ }
    }
    if ($checked -ne [long]$env:SITEHAKO_ZIP_COUNT -or $total -ne $checked) {
        throw 'ZIP file count changed'
    }
} finally {
    $sha.Dispose()
    $archive.Dispose()
}
