#!/bin/sh
# Packs the finished program for macOS: packaging/macos/pack.sh VERSION PROGRAM...
# Several programs (one per kind of processor) are joined into one. Makes dist/mundarium-VERSION-macos-universal.zip
set -eu
V="$1"
shift
cd "$(dirname "$0")/../.."
mkdir -p dist
A="dist/macos/Mundarium.app"
rm -rf dist/macos
mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
lipo -create "$@" -output "$A/Contents/MacOS/mundarium"
chmod 755 "$A/Contents/MacOS/mundarium"
sed "s/@VERSION@/$V/" packaging/macos/Info.plist > "$A/Contents/Info.plist"
cp assets/icon/mundarium.icns "$A/Contents/Resources/mundarium.icns"
cp LICENSE "$A/Contents/Resources/LICENSE.txt"
cp THIRD-PARTY.txt "$A/Contents/Resources/THIRD-PARTY.txt"
cp CREDITS.md "$A/Contents/Resources/CREDITS.txt"
# Without a certificate: enough for the system to run it, not enough to trust it.
codesign --force --sign - "$A"
codesign --verify --verbose "$A"
ditto -c -k --keepParent "$A" "dist/mundarium-$V-macos-universal.zip"
ls -l dist
