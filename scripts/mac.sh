#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="$PWD/build/mac"
manifest=native/Cargo.toml
bundle_id=dev.local.sitehako.preview
if [[ "${1:-}" == --tauri ]]; then
  out="$PWD/build/tauri-mac"
  manifest=src-tauri/Cargo.toml
  bundle_id=dev.local.sitehako.tauri
fi
destination="$out/SiteHako.app"
engine="${SITEHAKO_ENGINE:-$(command -v siteone-crawler || true)}"
if [[ -z "$engine" && -f "$destination/Contents/MacOS/siteone-crawler" ]]; then
  engine="$destination/Contents/MacOS/siteone-crawler"
fi
if [[ -n "$engine" ]]; then
  codesign --verify --strict "$engine"
fi

npm run build
if [[ "$manifest" == native/* ]]; then
  cargo build --manifest-path "$manifest" --release --locked
else
  cargo build --manifest-path "$manifest" --release --locked --features tauri/custom-protocol
fi
node scripts/standalone.mjs
# Keep a working preview intact if compilation or signing fails.
mkdir -p "$out" native/target
stage="$(mktemp -d "$out/.build.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/SiteHako.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
if [[ "$manifest" == native/* ]]; then
swiftc -swift-version 5 -module-cache-path "$PWD/native/target/modules" scripts/Mac.swift -o "$app/MacOS/SiteHako"
cp native/target/release/sitehako-core "$app/MacOS/"
codesign --force --sign - "$app/MacOS/sitehako-core"
cp dist/standalone.html "$app/Resources/"
else
  cp src-tauri/target/release/sitehako "$app/MacOS/SiteHako"
fi
if [[ -n "$engine" ]]; then
  cp "$engine" "$app/MacOS/siteone-crawler"
else
  echo 'Bundling without SiteOne. Install a verified engine separately.'
fi
cp LICENSE "$app/Resources/"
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
plutil -replace CFBundleIdentifier -string "$bundle_id" "$app/Info.plist"
node scripts/notices.mjs "$manifest" "$(rustc -vV | awk '/host:/ {print $2}')" "$app/Resources/notices"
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
