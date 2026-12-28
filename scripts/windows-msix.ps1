# The default is deliberately a private validation package. No submission or signing.
[CmdletBinding()]
param([switch]$Store)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
$makeappx = Get-ChildItem "$kits/10.*/x64/makeappx.exe" -File |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
  Select-Object -First 1 -ExpandProperty FullName
if (-not $makeappx) { throw 'Windows 10/11 SDK MakeAppx.exe is required.' }
node scripts/check-build-paths.mjs src-tauri/target/release/sitehako.exe $env:SITEHAKO_ENGINE
if ($LASTEXITCODE -ne 0) { throw 'Release binary check failed' }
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
    if ($env:STORE_IDENTITY -eq $xml.Package.Identity.Name -or $env:STORE_PUBLISHER -eq $xml.Package.Identity.Publisher) {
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
Copy-Item 'packaging/windows/Assets','notices','LICENSE' -Destination $source -Recurse
node scripts/notices.mjs src-tauri/Cargo.toml x86_64-pc-windows-msvc (Join-Path $source 'notices')
if ($LASTEXITCODE -ne 0) { throw 'Rust notices incomplete' }
Copy-Item 'src-tauri/target/release/sitehako.exe' (Join-Path $source 'SiteHako.exe')
Copy-Item $env:SITEHAKO_ENGINE (Join-Path $source 'siteone-crawler.exe')
& $makeappx pack /d $source /p $package
if ($LASTEXITCODE -ne 0) { throw 'MSIX validation or packing failed' }
& $makeappx unpack /p $package /d $unpack
if ($LASTEXITCODE -ne 0) { throw 'MSIX unpack failed' }
foreach ($entry in Get-ChildItem $source -File -Recurse) {
    $relative = [IO.Path]::GetRelativePath($source, $entry.FullName)
    if ((Get-FileHash $entry.FullName).Hash -ne (Get-FileHash (Join-Path $unpack $relative)).Hash) {
        throw "Unexpected content in MSIX: $relative"
    }
}
node scripts/smoke.mjs (Join-Path $unpack 'SiteHako.exe') --bundled
if ($LASTEXITCODE -ne 0) { throw 'Unpacked MSIX application did not start correctly' }
$target = Join-Path 'build' $filename
Copy-Item $package $target -Force
Get-FileHash $target -Algorithm SHA256
