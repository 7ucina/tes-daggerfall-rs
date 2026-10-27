#!/bin/bash
# Regenerate every vector file into a fresh directory (argument: where to
# make it; default $TMPDIR) and compare with tests/vectors. Each generator's
# command line is listed here; add new generators to GENS.
set -u
X=re/game/FALL.EXE
G=re/game
P=.venv/bin/python
OUT=$(mktemp -d "${1:-${TMPDIR:-/tmp}}/regen.XXXXXX") || exit 1
GENS="image random monhit heap:$G:1:1500 boot:$G tohit enchant blow:$G career:$G progress fileio:$G:1:1500 printf:$G:1:6000 itemmakr cstring:$G:1:2000 spell:1:8000 lands:1:5000 calendar disease:$G:1:3000 archive:$G:1:300 disktables:$G bank:$G:1:6000 itemgen:1:6000 faction:1:8000 object:$G:1:200 inventory:$G:1:6000 potion:1:4000 effect:$G:1:2000 names:$G:1:4000 travel:$G:1 guild:$G:1:6000:200 trade:$G:1:6000:200 crime:1:5000 rest:1:6000 diseaseday:$G:1:1 diseasespell:$G:1:1 text:1:3000 textnames:$G:1:2500 magicitem:$G:1:3000 time:$G:1:1200 money:$G:1:3000 save:$G:1:600 savetree:$G:1:300 loadvars:$G:1:300 factxt:$G:1:600 loadtree:$G:1:300 death:$G:1:2000 quest:$G:1:3000 questmisc qcom:$G:1:1500 talk:$G:1:2500:900 config:$G:1:600 click:$G:1:6000 region:$G:1:3000 maps:$G:1:1200 area:$G:1:2500 enter:$G:1:2000 enterregion:$G:1:2000 monster:$G:1:3000 creature:$G:1:1000 repair:1:3000 giveitem:$G:1:2000 politics:1:3000 qinit:$G:1:600 world:1:4000 quests:$G:1:3000 textrsc:$G:1:1000 equip:$G:1:5000 mix:$G:1:1500 saveload:$G:1:200 custom:1 custominput:$G:1:300 moon:$G:1:2000 guards:$G:1:1500 links:$G:1:400 invuse:$G:1:3000 attack:$G:1:2000 spellmaker:$G:1:3000 spellbook:$G:1:1500 input:$G:1:1500 rumour:$G:1:2000 guildsvc:$G:1:1700 ai:$G:1:3000 frame:$G:1:750 frame2:$G:1:750 mainloop:$G:1:300 newgame:$G:1:1200 story:$G:1:800 shelf:$G:1:2000 crt:$G:1:2500 heading:1:4000 building:$G:1:2000 tavern:$G:1:2000 qmisc:$G:1:2000 missile:$G:1:2000 invwin:$G:1:2500 keep:$G:1:2500 restloop:$G:1:3000 linkmove:$G:1:3000 burial:$G:1:300 loadarea:$G:1:300 court:$G:1:300 linkframe:$G:1:2000 arrive:$G:1:1200 townblock:$G:1:480 dungeonblock:$G:1:300 hud:$G:1:2000 arriveblocks:$G:1:180 stock:$G:1:1500 sweep:$G:1:1500 seen:$G:1:1500 render:$G:1:1500 spans:$G:1:1500 poly:$G:1:1200 qcomload:$G:1 loadtreearea:$G:1:120 restscreen:$G:1:600 hudscreen:$G:1:2000 screen:1:3000 glyphs:$G:1:3000 audiomusic:$G:1:3000 audioopl:$G:1:2000 audiosfx:$G:1:3000 controls:$G:1:600 scene:$G:1:4 texheap:$G:1:800 audiodrv:$G:1:1000 audioseq:$G:1:2000 hitblack:1:160 invscreen:$G:1:400 sprite:$G:1:2000 motion:$G:1:3000 walk:$G:1:3000 rendertex:$G:1:2000 xninit:$G:1:600 collide:$G:1:1500 picture:$G:1:400 doll:$G:1:400 gameinit:$G:1:40 objpass:$G:1:300 flats:$G:1:1000 msgbox:$G:1:600 spellpage:$G:1:800 pickrun:$G:1:1200 spellframe:$G:1:600 charsheet:$G:1:400 logbook:$G:1:600 bankscreen:$G:1:600 bookread:$G:1:600 flatdraw:$G:1:1500 modeltest:$G:1:1500 model:$G:1:300 mainchecks:$G:1:200 setups:$G:1:150 flatpoly:$G:1:1500 screenopen:$G:1:600 boxrun:$G:1:600 options:$G:1:500 itemmaker:$G:1:400 xnmodel:$G:1:1500 terrain:$G:1:600 view:$G:1:12 icons:$G:1:600 bankbook:$G:1:600 clickscreen:$G:1:900 xnworld:$G:1:120 viewparts:$G:1:700 viewobj:$G:1:800 framemisc:$G:1:600 talkscreen:$G:1:700 boxopen:$G:1:600 travelmap:$G:1:600 travelbuttons:$G:1:600 xnvec:1:3000 panel:$G:1:600 encounter:1:1500 xnpick:1:1500 msgline:$G:1:600 textfield:$G:1:400 turns:$G:1:64 fog:1:2000 ambient:1:1500 weapon:1:1200 sky:$G:1:300 typing:$G:1:400 ongoing:1:2000 xnfog:1:1500 chances:1:2000 water:$G:1:600 arrowfly:$G:1:600 personblock:$G:1:1500 weather:1:1200 compass:1:1200 sosez:$G:1:60 sfxcache:$G:1:300 passing:$G:1:2000 skyminute:$G:1:600 spawn:$G:1:1500 objwalk:1:1500 overlay:1:400 banktarget:1:1200 hmiset:$G:1:600 soundinit:$G:1:2000 sosdigi:$G:1:1500 bookbits:1:1200 flc:$G:1:300 turnmisc:$G:1:900 xnhand:1:1200 joystick:1:1200 infoscreen:1:300 thumb:1:600 daysleft:1:300 pointer:1:3000 moninit:1:600 optscreens:$G:1:900 question:$G:1:900 gather:$G:1:600 leftbehind:$G:1:600 potionmaker:$G:1:600 uisupport:1:1500 generate:$G:1:900 rare:$G:1:2000 automap:$G:1:24 townmap:$G:1:60 imbuttons:$G:1:1500 uisupport2:1:1800 intro:$G:1:600 vid:$G:1:200 smallbits:1:1500 fade:1:600 place:1:1500 equipmisc:$G:1:1500 creation:$G:1:24 shutdown:$G:1:300 jmem:$G:1:1500 savescreen:$G:1:600 customclass:$G:1:600 worldbits:1:1200 sscanf:$G:1:3000 services:$G:1:1500 spellshop:$G:1:900 checker:1:1500 bankview:$G:1:60 copyline:$G:1:900 heapwalk:$G:1:600 kludge:1:1200 sheetbuttons:1:1200 biography:1:1200 screenbits:1:1200 vgawait:1:600 mcsite:1:1500 xnleft:1:600 lastports:1:1200 songjump:$G:1:60 palstep:1:300 sysex:$G:1:60"
# ONLY="name name ...": just those generators (the fast loop, tools/quick.sh)
if [ -n "${ONLY:-}" ]; then
    keep=""
    for spec in $GENS; do
        for n in $ONLY; do [ "${spec%%:*}" = "$n" ] && keep="$keep $spec"; done
    done
    GENS=$keep
fi
# one generator per core at a time (JOBS, default: all cores)
JOBS=${JOBS:-$(nproc)}
run_one() {
    spec=$1
    name=${spec%%:*}
    args=$(printf '%s' "$spec" | cut -s -d: -f2- | tr ':' ' ')
    # skip a generator whose inputs (tools/regen_key.py) and vector file
    # both match a run that reproduced it; FULL=1 runs everything
    key=$($P -I tools/regen_key.py "$spec" $X)-$(sha256sum "tests/vectors/$name.txt" | cut -c1-24)
    if [ -z "${FULL:-}" ] && [ -e "$CACHE/$name-$key" ]; then
        echo "cached $name"
        return
    fi
    start=$(date +%s)
    # shellcheck disable=SC2086
    MEMCAP=3G timeout 3600 tools/capped.sh $P -I harness/gen_$name.py $X $args > "$OUT/$name.txt"
    took=$(( $(date +%s) - start ))
    if cmp -s "$OUT/$name.txt" "tests/vectors/$name.txt"; then
        echo "same $name (${took}s)"
        touch "$CACHE/$name-$key"
    else
        echo "DIFF $name (${took}s): $OUT/$name.txt"
    fi
}
# shared by every worktree (git's common dir), never committed
CACHE="$(git rev-parse --path-format=absolute --git-common-dir)/regen-cache"
mkdir -p "$CACHE"
export -f run_one
export OUT P X CACHE
printf '%s\n' $GENS | xargs -P "$JOBS" -I{} bash -c 'run_one "$@"' _ {} | tee "$OUT/summary"
! grep -q '^DIFF' "$OUT/summary"
