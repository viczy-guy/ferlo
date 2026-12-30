#!/usr/bin/env bash
# One macOS installer (.pkg) for Apple Silicon and Intel, out of the two apps
# the release already built: their binaries are joined, nothing is compiled.
#
#   scripts/mac-pkg.sh <arm64 .app.tar.gz> <x86_64 .app.tar.gz> <out.pkg>
#
# Like the .dmg, it has no Apple Developer ID (ADR 0004): the app is signed
# ad hoc again, because joining the binaries breaks the signature it had.

set -euo pipefail

[ "$#" -eq 3 ] || { echo "usage: mac-pkg.sh <arm64 .app.tar.gz> <x86_64 .app.tar.gz> <out.pkg>" >&2; exit 2; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/arm" "$work/intel"
tar -xzf "$1" -C "$work/arm"
tar -xzf "$2" -C "$work/intel"
app="$work/arm/Ferlo.app"
intel="$work/intel/Ferlo.app"

# Only the binaries and the seal over them may differ.
diff -r -x MacOS -x _CodeSignature "$app" "$intel"
diff <(ls "$app/Contents/MacOS") <(ls "$intel/Contents/MacOS")

for binary in "$app"/Contents/MacOS/*; do
  lipo -create "$binary" "$intel/Contents/MacOS/${binary##*/}" -output "$work/joined"
  cat "$work/joined" > "$binary" # keeps the file's mode
  codesign --force --options runtime --sign - "$binary"
done
codesign --force --options runtime --sign - "$app"
codesign --verify --deep --strict "$app"

productbuild --component "$app" /Applications "$3"
