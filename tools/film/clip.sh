#!/bin/bash
# clip.sh NAME: film clips/NAME.txt (its first line the game's options) into
# $FILM/NAME/ with the modern renderer (ORIG=1: the original's, NAME_o/), and
# lay four stills out in strip.jpg. Needs the game built with sound:
#   cargo build --release --features audio --manifest-path game/Cargo.toml
# A clip whose first line says --menu starts at the title menu, not in a
# game. Whole film: for each clip clip.sh; ORIG=1 clip.sh gate; then either
# trailer.py (the announcement) or music.sh and edit.py (the feature reel)
cd "$(dirname "$0")/../.." || exit 1
F=${FILM:?a directory for the clips}; n=$1; o=$F/$n; [ -n "$ORIG" ] && o=${o}_o
mkdir -p "$o" "$F/saves"; rm -f "$o"/*.{mkv,wav,png,jpg}
a=$(head -1 tools/film/clips/$n.txt | cut -c2-)
q="--quick --terrain"; case $a in *--menu*) q=""; a=${a/--menu/};; esac
g="--gpu 3 --gpu-size 1920x1080"; [ -n "$ORIG" ] && g=""
timeout 200 tools/capped.sh game/target/release/daggerfall --play <(tail -n +2 tools/film/clips/$n.txt) --out "$o" $g $q --fps 73 --no-fixes --saves "$F/saves" $a > "$o/log" 2>&1
f=$o/$n.mkv; d=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$f")
for i in 0 1 2 3; do ffmpeg -v error -y -ss $(python3 -c "print($d*(0.03+$i*0.31))") -i "$f" -frames:v 1 "$o/s$i.png"; done
montage "$o"/s?.png -resize 640x360 -tile 4x -geometry +2+2 "$o/strip.jpg"; echo "$n $d"
