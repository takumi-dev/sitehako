#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
destination="$PWD/build/mac/SiteHako.app"
engine="${SITEHAKO_ENGINE:-$(command -v siteone-crawler || true)}"
if [[ -z "$engine" && -f "$destination/Contents/MacOS/siteone-crawler" ]]; then
  engine="$destination/Contents/MacOS/siteone-crawler"
fi
if [[ -n "$engine" ]]; then
  codesign --verify --strict "$engine"
fi

npm run build
node scripts/standalone.mjs
cargo build --manifest-path native/Cargo.toml --release --locked
# Keep a working preview intact if compilation or signing fails.
mkdir -p build/mac
stage="$(mktemp -d "$PWD/build/mac/.build.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/SiteHako.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
swiftc -swift-version 5 -module-cache-path "$PWD/native/target/modules" scripts/Mac.swift -o "$app/MacOS/SiteHako"
cp native/target/release/sitehako-core "$app/MacOS/"
if [[ -n "$engine" ]]; then
  cp "$engine" "$app/MacOS/siteone-crawler"
else
  echo 'Bundling without SiteOne. Install a verified engine separately.'
fi
cp dist/standalone.html LICENSE "$app/Resources/"
cp -R notices "$app/Resources/"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.local.sitehako.preview</string>
<key>CFBundleExecutable</key><string>SiteHako</string>
<key>CFBundleName</key><string>SiteHako</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>SiteHako</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
iconset=native/target/SiteHako.iconset
mkdir -p "$iconset"
for size in 16 32 128 256 512;do
  for scale in 1 2; do
    suffix=""; if [[ "$scale" = 2 ]];then suffix="@2x";fi
    sips -z "$((size*scale))" "$((size*scale))" src-tauri/icons/icon.png --out "$iconset/icon_$(printf %s "$size")x$size$suffix.png" >/dev/null
  done
done
node scripts/icon.mjs "$iconset" "$app/Resources/SiteHako.icns"
codesign --force --sign - "$app/MacOS/sitehako-core"
codesign --force --sign - "$stage/SiteHako.app"
codesign --verify --deep --strict "$stage/SiteHako.app"
if [[ -e "$destination" ]]; then
  mv "$destination" "$stage/previous.app"
fi
if ! mv "$stage/SiteHako.app" "$destination"; then
  if [[ -e "$stage/previous.app" ]]; then
    mv "$stage/previous.app" "$destination" || { trap - EXIT; echo "Previous build in $stage"; }
  fi
  exit 1
fi
