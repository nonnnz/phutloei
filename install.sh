#!/bin/bash
# Installs the latest Phutloei on macOS:
#   curl -fsSL https://raw.githubusercontent.com/nonnnz/phutloei/main/install.sh | bash
set -euo pipefail

main() {
  [ "$(uname -s)" = Darwin ] || { echo "This script is for macOS. On Windows use install.ps1." >&2; exit 1; }
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 14 ] || { echo "Phutloei needs macOS 14 or later." >&2; exit 1; }
  local arch=x64
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" != 1 ] || arch=arm64

  local base="${PHUTLOEI_DOWNLOAD_BASE:-https://github.com/nonnnz/phutloei/releases/latest/download}"
  local folder="${PHUTLOEI_INSTALL_DIR:-/Applications}" name="Phutloei-macos-$arch.dmg"
  if pgrep -xq phutloei; then echo "Quit Phutloei first, then run this again." >&2; exit 1; fi

  work="$(mktemp -d)"
  trap 'hdiutil detach -quiet "$work/disk" 2>/dev/null || true; rm -rf "$work"' EXIT
  echo "Downloading Phutloei..."
  curl -fL --progress-bar -o "$work/$name" "$base/$name"
  curl -fsSL -o "$work/SHA256SUMS.txt" "$base/SHA256SUMS.txt"
  (cd "$work" && grep " [ *]$name\$" SHA256SUMS.txt | shasum -a 256 -c - >/dev/null) ||
    { echo "The download is damaged or was changed. Nothing was installed." >&2; exit 1; }
  echo "Checksum is correct. Installing..."
  mkdir "$work/disk"
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/disk" "$work/$name"
  ditto "$work/disk/Phutloei.app" "$folder/.Phutloei.new.app"
  rm -rf "$folder/Phutloei.app"
  mv "$folder/.Phutloei.new.app" "$folder/Phutloei.app"
  [ -n "${PHUTLOEI_NO_START:-}" ] || open "$folder/Phutloei.app"
  echo "Phutloei is in $folder. Press Control + Option + Space in any text field to dictate."
}

main
