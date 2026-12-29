# The default is deliberately a private validation package. No submission or signing.
[CmdletBinding()]
param([switch]$Store, [switch]$FromRelease)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Join-Path $PSScriptRoot '..')
$kitsRoot = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' -Name KitsRoot10 -ErrorAction SilentlyContinue).KitsRoot10
if (-not $kitsRoot) { $kitsRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10' }
$kits = Join-Path $kitsRoot 'bin'
$makeappx = Get-ChildItem "$kits/10.*/x64/makeappx.exe" -File -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
  Select-Object -First 1 -ExpandProperty FullName
if (-not $makeappx) { throw 'Windows 10/11 SDK MakeAppx.exe is required.' }
$stage = New-Item -ItemType Directory -Path "build/msix-$([guid]::NewGuid())" -Force
$source = Join-Path $stage.FullName 'payload'
$unpack = Join-Path $stage.FullName 'unpacked'
$null = New-Item -ItemType Directory -Path $source
$package = Join-Path $stage.FullName 'SiteHako.msix'
[xml]$xml = Get-Content 'packaging/windows/AppxManifest.xml' -Raw
$filename = 'SiteHako-check-x64.msix'
if ($Store) {
    foreach ($key in 'STORE_IDENTITY','STORE_PUBLISHER','STORE_PUBLISHER_DISPLAY_NAME','STORE_VERSION') {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($key))) {
            throw "Missing Partner Center build setting: $key"
        }
    }
    if ($env:STORE_IDENTITY -cnotmatch '^[A-Za-z0-9.-]{3,50}$' -or
        $env:STORE_PUBLISHER -cnotmatch '^CN=\S[^\r\n]*$' -or
        $env:STORE_PUBLISHER_DISPLAY_NAME -match '[\x00-\x1f]' -or
        $env:STORE_PUBLISHER_DISPLAY_NAME -ne $env:STORE_PUBLISHER_DISPLAY_NAME.Trim()) {
        throw 'Copy the three manifest fields from Product identity, including the CN= prefix.'
    }
    if ($env:STORE_IDENTITY -eq $xml.Package.Identity.Name -or $env:STORE_PUBLISHER -eq $xml.Package.Identity.Publisher -or
        $env:STORE_PUBLISHER_DISPLAY_NAME -eq $xml.Package.Properties.PublisherDisplayName) {
        throw 'The preview identity cannot be used for store packages.'
    }
    if ($env:STORE_VERSION -notmatch '^[1-9]\d{0,4}\.\d{1,5}\.\d{1,5}\.0$' -or
        ($env:STORE_VERSION.Split('.') | Where-Object { [int]$_ -gt 65535 })) {
        throw 'Use a four-part Store version with a nonzero major and zero revision.'
    }
    $xml.Package.Identity.Name = $env:STORE_IDENTITY
    $xml.Package.Identity.Publisher = $env:STORE_PUBLISHER
    $xml.Package.Identity.Version = $env:STORE_VERSION
    $xml.Package.Properties.PublisherDisplayName = $env:STORE_PUBLISHER_DISPLAY_NAME
    $filename = 'SiteHako-store-x64.msix'
}
$xml.Save((Join-Path $source 'AppxManifest.xml'))
Copy-Item 'packaging/windows/Assets' -Destination $source -Recurse
if ($FromRelease) {
    # Only accept the immutable inputs reviewed for this particular release.
    $zip = Join-Path $stage.FullName 'release.zip'
    Copy-Item -LiteralPath 'SiteHako-0.1.0-windows-x64.zip' -Destination $zip
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne
        '22d718d2831e1fe7e06d5f64301d7883143c873f227df9a69d4b253f5fcb61bc') {
        throw 'Unexpected Windows release ZIP. Expected the original SiteHako v0.1.0 x64 download.'
    }
    $release = Join-Path $stage.FullName 'release'
    Expand-Archive -LiteralPath $zip -DestinationPath $release
    foreach ($item in 'SiteHako.exe','siteone-crawler.exe','LICENSE','notices') {
        Copy-Item -LiteralPath (Join-Path $release "SiteHako/$item") -Destination $source -Recurse
    }
} else {
    node scripts/check-build-paths.mjs src-tauri/target/release/sitehako.exe $env:SITEHAKO_ENGINE
    if ($LASTEXITCODE -ne 0) { throw 'Release binary check failed' }
    Copy-Item 'notices','LICENSE' -Destination $source -Recurse
    node scripts/notices.mjs src-tauri/Cargo.toml x86_64-pc-windows-msvc (Join-Path $source 'notices')
    if ($LASTEXITCODE -ne 0) { throw 'Rust notices incomplete' }
    Copy-Item 'src-tauri/target/release/sitehako.exe' (Join-Path $source 'SiteHako.exe')
    Copy-Item $env:SITEHAKO_ENGINE (Join-Path $source 'siteone-crawler.exe')
}
& $makeappx pack /d $source /p $package
if ($LASTEXITCODE -ne 0) { throw 'MSIX validation or packing failed' }
& $makeappx unpack /p $package /d $unpack
if ($LASTEXITCODE -ne 0) { throw 'MSIX unpack failed' }
foreach ($entry in Get-ChildItem $source -File -Recurse) {
    $relative = $entry.FullName.Substring($source.Length + 1)
    if ((Get-FileHash -LiteralPath $entry.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $unpack $relative)).Hash) {
        throw "Unexpected content in MSIX: $relative"
    }
}
if (-not $FromRelease) {
    node scripts/notices.mjs src-tauri/Cargo.toml x86_64-pc-windows-msvc (Join-Path $unpack 'notices') --verify
    if ($LASTEXITCODE -ne 0) { throw 'MSIX notices do not match the current build' }
}
# Probe both executables without relying on Node or a developer-installed crawler.
foreach ($name in 'siteone-crawler.exe','SiteHako.exe') {
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = Join-Path $unpack $name
    $start.WorkingDirectory = $unpack
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = ($name -eq 'siteone-crawler.exe')
    $start.CreateNoWindow = $true
    $start.EnvironmentVariables.Remove('SITEHAKO_ENGINE')
    $start.EnvironmentVariables['PATH'] = Join-Path $env:SystemRoot 'System32'
    $start.Arguments = if ($name -eq 'SiteHako.exe') { '--smoke-test' } else { '--version' }
    # SiteOne 2.5.1 prints its version but exits with 2 when no crawl URL is supplied.
    $expected = if ($name -eq 'SiteHako.exe') { 42 } else { 2 }
    $process = [Diagnostics.Process]::Start($start)
    $output = if ($start.RedirectStandardOutput) { $process.StandardOutput.ReadToEndAsync() } else { $null }
    try {
        if (!$process.WaitForExit(60000)) {
            $process.Kill()
            throw "$name timed out"
        }
        if ($process.ExitCode -ne $expected) { throw "$name failed startup. Check WebView2 and the VC++ x64 runtime." }
        if ($output -and $output.Result -notmatch 'Version:\s*\d') { throw "$name version output missing" }
    } finally { $process.Dispose() }
}
$target = Join-Path 'build' $filename
Copy-Item -LiteralPath $package -Destination $target -Force
Get-FileHash $target -Algorithm SHA256
