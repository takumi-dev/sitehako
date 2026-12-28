#!/bin/bash
# Rebuild all packaged assets from the same vector master.
set -euo pipefail
cd "$(dirname "$0")/.."
render() {
  rsvg-convert -w "$1" -h "$1" public/mark.svg | magick - -strip "PNG32:$2"
}
render 1024 src-tauri/icons/icon.png
magick src-tauri/icons/icon.png -define icon:auto-resize=256,128,64,48,32,16 -strip src-tauri/icons/icon.ico
for size in 44 50 150; do
  render "$size" "packaging/windows/Assets/Logo$size.png"
done
render 300 packaging/windows/store/StoreLogo.png
