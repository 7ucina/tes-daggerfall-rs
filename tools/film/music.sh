#!/bin/bash
# music.sh: a minute and a half of the game's own music into $FILM/music.wav
cd "$(dirname "$0")/../.." || exit 1
F=${FILM:?a directory for the clips}
timeout 600 tools/capped.sh game/target/release/daggerfall --shot "$F/m.ppm" --turns 1750 --start 11,4CF,t --date 170,700 --weather 0 --wav "$F/music.wav"
