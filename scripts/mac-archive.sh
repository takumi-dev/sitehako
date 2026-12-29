#!/bin/bash
# Package only the Tauri bundle built by verify-mac.sh on Apple silicon.
set -euo pipefail
cd "$(dirname "$0")/.."
app=build/tauri-mac/SiteHako.app
version="$(node -p "require('./package.json').version")"
[[ "$(uname -m)" == arm64 && "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" == "$version" ]]
[[ -x "$app/Contents/MacOS/siteone-crawler" && -s "$app/Contents/Resources/notices/rust-licenses.txt" ]]
codesign --verify --deep --strict "$app"
codesign -dv "$app" 2>&1 | grep -Fx 'Signature=adhoc'
node scripts/check-build-paths.mjs "$app"/Contents/MacOS/*
name="SiteHako-$version-macOS-arm64.zip"
tmp="$(mktemp -d "$PWD/build/archive.XXXXXXXX")"
trap 'rm -rf "$tmp"' EXIT
ditto -c -k --norsrc --keepParent "$app" "$tmp/$name"
ditto -x -k "$tmp/$name" "$tmp/check"
codesign --verify --deep --strict "$tmp/check/SiteHako.app"
node scripts/smoke.mjs "$tmp/check/SiteHako.app/Contents/MacOS/SiteHako" --bundled
mkdir -p build/mac-release
mv "$tmp/$name" build/mac-release/
cd build/mac-release
shasum -a 256 "$name" > SHA256SUMS
