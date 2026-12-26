#!/bin/bash
# Takes the published files as a player would: packaging/macos/verify.sh DOWNLOADS PICTURES
set -euo pipefail
FILES="$(cd "$1" && pwd)"; mkdir -p "$2"; OUT="$(cd "$2" && pwd)"
need() { local what="$1"; shift; if "$@"; then echo "   ok: $what"; else echo "FAILED: $what"; exit 1; fi; }
print_of() { grep '^world tick' "$1" | "$2" -n 1; }
play() { # name script-text options...
  local name="$1" text="$2"; shift 2
  printf '%s\n' "$text" > "$OUT/$name.script.txt"
  echo "-- $name"
  "$EXE" "$@" --script "$OUT/$name.script.txt" --log "$OUT/$name.log" 2> "$OUT/$name.err.txt" | tee "$OUT/$name.out.txt"
  need "$name understood every command" bash -c "! grep -E 'unknown command|cannot set' '$OUT/$name.out.txt'"
}

echo "== Sums"
(cd "$FILES" && for f in mundarium-*; do need "$f has its published SHA-256" grep -q "$(shasum -a 256 "$f" | cut -d' ' -f1)  $f" SHA256SUMS.txt; done)

echo "== Unpacking"
ditto -x -k "$FILES"/*-macos-universal.zip "$HOME/Applications"
APP="$HOME/Applications/Mundarium.app"
EXE="$APP/Contents/MacOS/mundarium"
codesign --verify --verbose "$APP"
lipo -info "$EXE"
"$EXE" --version

WORLD="$HOME/Library/Application Support/Mundarium/saves/verify.mun"
SHORT="$HOME/mundarium-data"
play first "set lang en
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
say
speed 0
wait 2
print
save $SHORT/saves/verify.mun
wait 2
quit" --size 1024x640 --data "$SHORT"
need "the save is there" test -s "$SHORT/saves/verify.mun"
play second "load $SHORT/saves/verify.mun paused
wait 3
print
key Space
observe on
wait 15
say
lose
wait 12
say
waste
wait 8
say
shot $OUT/4-observer.png
save
wait 2
quit" --size 1024x640
A="$(print_of "$OUT/first.out.txt" tail)"; B="$(print_of "$OUT/second.out.txt" head)"
need "the loaded world is the same in every detail: $B" test "$A" = "$B"
need "the game went on after the card was lost" test "$(grep '^year' "$OUT/second.out.txt" | sort -u | wc -l | tr -d ' ')" = 3
need "a picture the card has thrown away is noticed" grep -q "threw a picture away" "$OUT/second.out.txt"
need "without --data worlds go to the usual place" test -d "$(dirname "$WORLD")"
play processor "wait 3
town 0 40
wait 5
say
shot $OUT/5-processor.png
quit" --cpu --size 960x540 --load "$SHORT/saves/verify.mun"
rm -rf "$APP"
echo "== Everything works"
