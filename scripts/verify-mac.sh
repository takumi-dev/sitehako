#!/bin/bash
# Verify the pinned Homebrew download without touching the system installation.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p native/target
exec > >(tee native/target/verify-mac.log) 2>&1
archive="$HOME/Library/Caches/Homebrew/siteone-crawler--2.5.1.tar.gz"
if command -v siteone-crawler >/dev/null; then
  engine="$(command -v siteone-crawler)"
elif [[ "$(uname -m)" == arm64 && -f "$archive" ]]; then
  digest="$(shasum -a 256 "$archive" | cut -d' ' -f1)"
  [[ "$digest" = "6b893a15ce695a002bbe6c3d2467954fee64059216d471fae55c781936d96e2f" ]] || { echo 'Unexpected archive digest'; exit 1; }
  temp="$(mktemp -d "$PWD/native/target/verify.XXXXXXXX")"
  tar -xzf "$archive" -C "$temp"
  engine="$temp/siteone-crawler/siteone-crawler"
else
  echo 'Install SiteOne Crawler first.'
  exit 1
fi
codesign --verify --strict --verbose "$engine"
echo 'Signature verified'
export SITEHAKO_ENGINE="$engine"
cargo build --offline --locked --manifest-path native/Cargo.toml
REQUIRE_ENGINE=1 node --test tests/engine.test.mjs
bash scripts/mac.sh
bash scripts/mac.sh --tauri
node scripts/smoke.mjs build/tauri-mac/SiteHako.app/Contents/MacOS/SiteHako --bundled
swiftc -swift-version 5 -module-cache-path "$PWD/native/target/modules" tests/options-mac.swift -o native/target/test-options-mac
native/target/test-options-mac "$PWD/build/mac/SiteHako.app/Contents/Resources/standalone.html"
echo 'SiteHako.app ready'
