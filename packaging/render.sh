#!/usr/bin/env bash
# Renders the Homebrew cask and the AUR package files for a release.
# Usage: packaging/render.sh VERSION DEB_SHA256 MACOS_SHA256 OUT_DIR
set -euo pipefail
version=$1 deb_sha=$2 macos_sha=$3 out=$4
here=$(cd "$(dirname "$0")" && pwd)
# pkgver may not contain '-' (pre-releases like 1.0.0-rc.1 become 1.0.0_rc.1).
pkgver=${version//-/_}
mkdir -p "$out/homebrew" "$out/aur"
render() {
  sed -e "s/@VERSION@/$version/g" -e "s/@PKGVER@/$pkgver/g" \
      -e "s/@DEB_SHA256@/$deb_sha/g" -e "s/@MACOS_SHA256@/$macos_sha/g" "$1" > "$2"
}
render "$here/homebrew/neodb-connect.rb.in" "$out/homebrew/neodb-connect.rb"
render "$here/aur/PKGBUILD.in" "$out/aur/PKGBUILD"
render "$here/aur/SRCINFO.in" "$out/aur/.SRCINFO"
if grep -rq '@[A-Z0-9_]*@' "$out"; then
  echo "unrendered placeholders left in $out" >&2
  exit 1
fi
echo "rendered packaging files for $version into $out"
