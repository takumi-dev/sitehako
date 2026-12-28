# Run from an extracted review kit. No network, upload, credential or certificate required.
[CmdletBinding()]
param([switch]$Store)
$ErrorActionPreference = 'Stop'
$env:STORE_VERSION = '1.0.1.0'
if ($Store) {
    Write-Host 'Check that SiteHako is reserved as an MSIX app. Enter public manifest values only.'
    $env:STORE_IDENTITY = Read-Host 'Package/Identity/Name'
    $env:STORE_PUBLISHER = Read-Host 'Package/Identity/Publisher (including CN=)'
    $env:STORE_PUBLISHER_DISPLAY_NAME = Read-Host 'Package/Properties/PublisherDisplayName'
}
& (Join-Path $PSScriptRoot 'scripts/windows-msix.ps1') -FromRelease -Store:$Store
