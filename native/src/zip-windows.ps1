# Invoked via include_str! with paths in environment variables, never in script text.
$ErrorActionPreference = 'Stop'
[AppContext]::SetSwitch('Switch.System.IO.Compression.ZipFile.UseBackslash', $false)
Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
$source = $env:SITEHAKO_ZIP_SOURCE
$output = $env:SITEHAKO_ZIP_OUTPUT
[IO.Compression.ZipFile]::CreateFromDirectory(
    $source, $output, [IO.Compression.CompressionLevel]::Optimal, $false, [Text.Encoding]::UTF8
)
# Reopen the temporary archive and compare the decompressed bytes to each input.
$archive = [IO.Compression.ZipFile]::OpenRead($output)
try {
    $count = 0
    foreach ($file in [IO.Directory]::EnumerateFiles($source, '*', [IO.SearchOption]::AllDirectories)) {
        $name = $file.Substring($source.Length + 1).Replace('\', '/')
        $entry = $archive.GetEntry($name)
        if ($null -eq $entry -or $entry.Length -ne [IO.FileInfo]::new($file).Length) { throw 'Missing or truncated entry' }
        $stream = $entry.Open()
        try {
            $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
            $expected = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
            if ($actual -ne $expected) { throw 'ZIP content mismatch' }
        } finally { $stream.Dispose() }
        $count++
    }
    $entries = @($archive.Entries | Where-Object { $_.Name.Length -gt 0 })
    if ($count -ne [long]$env:SITEHAKO_ZIP_COUNT -or $entries.Count -ne $count) {
        throw 'ZIP file count changed'
    }
} finally { $archive.Dispose() }
