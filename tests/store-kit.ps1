# Run in a fresh Windows CI workspace, using only the pinned public v0.1.0 release.
$ErrorActionPreference = 'Stop'
$zip = 'SiteHako-0.1.0-windows-x64.zip'
$work = New-Item -ItemType Directory -Path "build/kit-test-$([guid]::NewGuid())" -Force
$file = Join-Path $work.FullName $zip
Invoke-WebRequest -Uri "https://github.com/takumi-dev/sitehako/releases/download/v0.1.0/$zip" -OutFile $file
python scripts/store-kit.py $file
if ($LASTEXITCODE -ne 0) { throw 'Kit generation failed' }
$folder = Join-Path $work.FullName 'review kit'
Expand-Archive -LiteralPath 'build/store/SiteHako-0.1.0-StoreKit.zip' -DestinationPath $folder
Push-Location -LiteralPath $folder
try {
    ./prepare.ps1
    if (!(Test-Path 'build/SiteHako-check-x64.msix')) { throw 'No preview output' }
    function Confirm-Rejection([string]$reason) {
        try { ./scripts/windows-msix.ps1 -Store -FromRelease }
        catch {
            if ($_.Exception.Message -notlike "$reason*") { throw }
            return
        }
        throw "Expected rejection for $reason"
    }
    $env:STORE_IDENTITY = 'SiteHako.LocalPreview'
    $env:STORE_PUBLISHER = 'CN=Example'
    $env:STORE_PUBLISHER_DISPLAY_NAME = 'Example & Co'
    $env:STORE_VERSION = '1.0.1.0'
    Confirm-Rejection 'The preview identity'
    $env:STORE_IDENTITY = 'Example.SiteHako'
    $env:STORE_PUBLISHER_DISPLAY_NAME = 'SiteHako Preview'
    Confirm-Rejection 'The preview identity'
    $env:STORE_PUBLISHER_DISPLAY_NAME = 'Example & Co'
    $env:STORE_VERSION = '1.0.65536.0'
    Confirm-Rejection 'Use a four-part'
    $env:STORE_VERSION = '1.0.1.0'
    ./scripts/windows-msix.ps1 -Store -FromRelease
    if (!(Test-Path 'build/SiteHako-store-x64.msix')) { throw 'No candidate output' }
    # Corrupt only the copy inside this isolated test folder.
    Add-Content -LiteralPath $zip -Value 'test'
    Confirm-Rejection 'Unexpected Windows release ZIP'
} finally {
    Pop-Location
}
