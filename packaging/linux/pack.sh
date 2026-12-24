#!/bin/sh
# Packs the finished program for Linux: packaging/linux/pack.sh VERSION [PROGRAM]
# Makes dist/mundarium-VERSION-linux-x64.tar.gz and dist/mundarium-VERSION-linux-x64.deb
set -eu
umask 022
V="$1"
BIN="${2:-target/release/mundarium}"
cd "$(dirname "$0")/../.."
mkdir -p dist
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT

texts() { # folder
  install -m 644 LICENSE "$1/LICENSE.txt"
  install -m 644 THIRD-PARTY.txt "$1/THIRD-PARTY.txt"
  install -m 644 CREDITS.md "$1/CREDITS.txt"
}

T="$W/mundarium-$V"
mkdir -p "$T"
install -m 755 "$BIN" "$T/mundarium"
texts "$T"
sed "s/@VERSION@/$V/" packaging/README.txt > "$T/README.txt"
install -m 644 assets/icon/mundarium-256.png "$T/mundarium.png"
install -m 644 packaging/linux/mundarium.desktop "$T/mundarium.desktop"
tar -C "$W" --owner=0 --group=0 --sort=name -czf "dist/mundarium-$V-linux-x64.tar.gz" "mundarium-$V"

D="$W/deb"
mkdir -p "$D/DEBIAN" "$D/usr/bin" "$D/usr/share/applications" "$D/usr/share/doc/mundarium"
install -m 755 "$BIN" "$D/usr/bin/mundarium"
install -m 644 packaging/linux/mundarium.desktop "$D/usr/share/applications/mundarium.desktop"
for s in 64 256 512; do
  mkdir -p "$D/usr/share/icons/hicolor/${s}x${s}/apps"
  install -m 644 "assets/icon/mundarium-$s.png" "$D/usr/share/icons/hicolor/${s}x${s}/apps/mundarium.png"
done
texts "$D/usr/share/doc/mundarium"
mv "$D/usr/share/doc/mundarium/LICENSE.txt" "$D/usr/share/doc/mundarium/copyright"
# A tilde sorts before everything, so that 1.0.0 replaces 1.0.0-beta.1.
cat > "$D/DEBIAN/control" <<END
Package: mundarium
Version: $(echo "$V" | sed 's/-/~/')
Section: games
Priority: optional
Architecture: amd64
Maintainer: mtgmz14 <140084516+mtgmz14@users.noreply.github.com>
Installed-Size: $(du -sk "$D/usr" | cut -f1)
Depends: libc6 (>= 2.35), libasound2 | libasound2t64, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: libvulkan1, mesa-vulkan-drivers, libwayland-client0
Homepage: https://github.com/mtgmz14/mundarium
Description: god simulator that lives on your second screen
 A living diorama of a world with peoples that settle, trade, quarrel and
 invent on their own. Watch it, or reach in and create or destroy something.
END
dpkg-deb --root-owner-group --build "$D" "dist/mundarium-$V-linux-x64.deb" > /dev/null
ls -l dist
