#!/bin/bash
# Takes the published files as a player would: packaging/linux/verify.sh DOWNLOADS PICTURES
set -euo pipefail
FILES="$(realpath "$1")"; mkdir -p "$2"; OUT="$(realpath "$2")"
need() { local what="$1"; shift; if "$@"; then echo "   ok: $what"; else echo "FAILED: $what"; exit 1; fi; }
print_of() { grep '^world tick' "$1" | "$2" -n 1; }
play() { # program name script-text options...
  local exe="$1" name="$2" text="$3"; shift 3
  printf '%s\n' "$text" > "$OUT/$name.script.txt"
  echo "-- $name"
  timeout 420 "$exe" "$@" --script "$OUT/$name.script.txt" --log "$OUT/$name.log" 2> "$OUT/$name.err.txt" | tee "$OUT/$name.out.txt"
  need "$name understood every command" bash -c "! grep -E 'unknown command|cannot set' '$OUT/$name.out.txt'"
}

echo "== Sums"
(cd "$FILES" && sha256sum --check --ignore-missing SHA256SUMS.txt)

echo "== Installing the package"
sudo apt-get install -y "$FILES"/*.deb > "$OUT/install.log" 2>&1 || { cat "$OUT/install.log"; exit 1; }
need "the program is on the path" test -x /usr/bin/mundarium
need "the menu knows it" test -f /usr/share/applications/mundarium.desktop
need "no library is missing" bash -c '! ldd /usr/bin/mundarium | grep "not found"'
mundarium --version

Xvfb :99 -screen 0 1280x800x24 > /dev/null 2>&1 & XVFB=$!
trap 'kill $XVFB 2> /dev/null || true' EXIT
export DISPLAY=:99
sleep 2

WORLD="$HOME/.local/share/mundarium/saves/verify.mun"
play mundarium first "set lang en
wait 6
shot $OUT/1-title.png
new 11 192
speed 4
until 12
speed 1
town 0 34
wait 5
shot $OUT/2-town.png
casttown Atom 0 1
wait 3
shot $OUT/3-atom.png
speed 0
wait 2
print
save $WORLD
wait 2
quit" --size 1024x640
need "the save is where it belongs" test -s "$WORLD"
play mundarium second "load $WORLD paused
wait 3
print
key Space
observe on
wait 15
say
shot $OUT/4-observer.png
quit" --size 1024x640
A="$(print_of "$OUT/first.out.txt" tail)"; B="$(print_of "$OUT/second.out.txt" head)"
need "the loaded world is the same in every detail: $B" test "$A" = "$B"

echo "== A crash on purpose"
rm -f "$HOME"/.local/share/mundarium/saves/auto-*.mun
printf 'wait 5\ncrash\n' > "$OUT/crash.script.txt"
CODE=0; timeout 120 mundarium --size 960x540 --load "$WORLD" --script "$OUT/crash.script.txt" > "$OUT/crash.out.txt" 2>&1 || CODE=$?
need "the game went with its own code, $CODE" test "$CODE" = 3
need "the world was saved before" bash -c "ls '$HOME'/.local/share/mundarium/saves/auto-*.mun"
need "the reason is written down" test -s "$HOME/.local/share/mundarium/crash.txt"

echo "== Removing"
sudo apt-get remove -y mundarium >> "$OUT/install.log" 2>&1
need "the program is gone" test ! -e /usr/bin/mundarium
need "the saved worlds stayed" test -s "$WORLD"

echo "== Archive"
mkdir -p "$OUT/../archive" && tar -C "$OUT/../archive" -xzf "$FILES"/*.tar.gz
EXE="$(find "$OUT/../archive" -name mundarium -type f)"
touch "$(dirname "$EXE")/portable.txt"
play "$EXE" portable "new 5 192
wait 6
shot $OUT/5-portable.png
save
wait 2
quit" --size 960x540
need "its save is in its own folder" bash -c "ls '$(dirname "$EXE")'/data/saves/*.mun"
echo "== Everything works"
