$ErrorActionPreference = 'Stop'
if (-not $env:SITEHAKO_ENGINE) { throw 'Set SITEHAKO_ENGINE to the verified executable path.' }
node scripts/check-build-paths.mjs src-tauri/target/release/sitehako.exe $env:SITEHAKO_ENGINE
if ($LASTEXITCODE -ne 0) { throw 'Release binary check failed' }
$stage = New-Item -ItemType Directory -Path "build/package-$([guid]::NewGuid())" -Force
$bundle = New-Item -ItemType Directory -Path (Join-Path $stage.FullName 'SiteHako')
Copy-Item 'src-tauri/target/release/sitehako.exe' (Join-Path $bundle.FullName 'SiteHako.exe')
Copy-Item $env:SITEHAKO_ENGINE (Join-Path $bundle.FullName 'siteone-crawler.exe')
Copy-Item -Path 'LICENSE','README.md','README.ja.md','notices' -Destination $bundle.FullName -Recurse
node scripts/notices.mjs src-tauri/Cargo.toml x86_64-pc-windows-msvc (Join-Path $bundle.FullName 'notices')
if ($LASTEXITCODE -ne 0) { throw 'Rust notices incomplete' }
$archive = Join-Path $stage.FullName 'SiteHako-windows-x64.zip'
Compress-Archive -Path $bundle.FullName -DestinationPath $archive
$check = Join-Path $stage.FullName 'check extracted'
Expand-Archive $archive -DestinationPath $check
$exe = Join-Path $check 'SiteHako/SiteHako.exe'
$engine = Join-Path $check 'SiteHako/siteone-crawler.exe'
if ((Get-FileHash $engine).Hash -ne (Get-FileHash $env:SITEHAKO_ENGINE).Hash) { throw 'Engine mismatch after extraction' }
node scripts/smoke.mjs $exe --bundled
if ($LASTEXITCODE -ne 0) { throw 'Packaged app failed its startup check' }
Copy-Item $archive 'build/SiteHako-windows-x64.zip' -Force
Get-FileHash 'build/SiteHako-windows-x64.zip' -Algorithm SHA256
