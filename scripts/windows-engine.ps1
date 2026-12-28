# Run from the repository root on x64 Windows. Use the digest published on
# the upstream release and reject ambiguous matches or missing digests.
$ErrorActionPreference = 'Stop'
$version = '2.5.1'
$repo = 'janreges/siteone-crawler'
$headers = @{ Accept = 'application/vnd.github+json' }
if ($env:GH_TOKEN) { $headers.Authorization = "Bearer $env:GH_TOKEN" }
$release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/tags/v$version" -Headers $headers
$assets = @($release.assets | Where-Object {
    $_.name -match '(win(dows)?[-_](x64|amd64|x86_64)|(x64|amd64|x86_64)[-_]win(dows)?)\.zip$'
})
if ($assets.Count -ne 1) { throw 'Expected one Windows x64 ZIP from the SiteOne release' }
$asset = $assets[0]
if ($asset.digest -notmatch '^sha256:[a-f0-9]{64}$') { throw 'Missing upstream SHA-256 digest' }
if ($asset.browser_download_url -cne "https://github.com/$repo/releases/download/v$version/$($asset.name)") {
    throw 'Unexpected release download URL'
}
$stage = New-Item -ItemType Directory -Path "build/upstream-$([guid]::NewGuid())" -Force
$zip = Join-Path $stage.FullName 'engine.zip'
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip
if ("sha256:$((Get-FileHash $zip -Algorithm SHA256).Hash)" -ne $asset.digest) { throw 'SiteOne checksum mismatch' }
Expand-Archive -Path $zip -DestinationPath $stage.FullName
$bins = @(Get-ChildItem $stage.FullName -Recurse -File -Filter siteone-crawler.exe)
if ($bins.Count -ne 1) { throw 'Missing or ambiguous SiteOne executable' }
$env:SITEHAKO_ENGINE = $bins[0].FullName
if ($env:GITHUB_ENV) { "SITEHAKO_ENGINE=$env:SITEHAKO_ENGINE" >> $env:GITHUB_ENV }
Write-Host "Verified $($asset.name) $($asset.digest)"
