# Front end foundation: Engine, headless driver, view skeleton

## Engine API (src/engine.rs)

- `Engine::new_game(&Image, &Options) -> Result<Engine, String>`: FALL.EXE's
  start-up (boot.rs), Z.CFG read for real (config.rs), the disk tables
  and MAPS.BSA / MONSTER.BSA opened, POLITIC/CLIMATE/REGFLAT loaded, a new
  world and character (newgame.rs), the start position with the real
  dungeon load, blocks and automap (arrive.rs, dungeonblock.rs, keep.rs),
  main's restart, the new-game clock (7EC2Ah). `Options` overrides Z.CFG's
  region / startMap / mapfile and sets the default `Character`
  (attributes, hit die, level).
- `Engine::turn(&Input) -> Option<()>`: the input held (key states by
  scan code, the two buttons, mouse motion), one BIOS tick, then
  `mainloop::iteration` (frame, then input). None where the game stopped
  (a fault, or a fatal box: `m.exit_code`, `h.errors`).
- `Engine::bind(action, code)`, `state() -> State` (position, health,
  clock, frame, region, area kind), `digest()` (DGROUP + arena),
  `defaulted()` (routines answered by default, with counts),
  `h.messages` (text the game asked to show), `h.errors` (error boxes).

With the shipped Z.CFG (region 17, startMap 179, mapfile d) a new game
lands in Privateer's Hold (area 3, a dungeon) with its blocks built and
runs turns of main's loop; 40 turns run without a stop.

Needed on the way (all found by running it): the region tables (without
them every place reads as region 9 and the start's location is missing),
MONSTER.BSA open (creature making's ANIM/ENEMY records: "Code: 8 not
found"), C2D81 answering the location under the player, and 9A6D0
placing the player at the start marker ("Invalid start marker.").

## Defaults that are more than 0 (Defaults::answer)

- message text kept: 7CBA1, 3F09F, 3EC2A, 7CA1F; the fatal box 50069's text
- 135DE4 / 135D00: zeroed picture records (135D00's +0Ch part set), as
  gen_arrive's REAL_BLOCKS answers them; CE808 model size 100h; 25BDD
  light level 40h
- C2D81 (XnGine: location id at x, z): the loaded region's location whose
  rectangle holds the point, else 0 - not XnGine's map lookup
- 9A6D0: objcode::nearest (9A5EF, ported) then the player at the marker
  and [1940D5] bit 2 - composed from the decompile, **not differentially
  checked**; it belongs in objcode.rs with vectors
- FrameHooks::stale: 0 (no stale stack to model)

## Answered by default (40 turns from the new game: 106 routines)

The front end's remaining work, by source module (re/modules.txt; XnGine
is everything from C0000h):

- **XnGine** (renderer, camera, palette, mouse, textures, terrain):
  C2D81 C2FF5 C7F00 C7F07 C808D C9C70 CD33A CDC99 CDD81 CE8C4 12A254
  12A4F0 12A870 12B47E 12DB50 135D00 135E39 135E90 136AB4 137000 137725
  144ED8 144F68 144FB4 14B45B
- **collision / movement** (colstuff.c): 2257C 23C72 23D16; 2455D (floor)
  - the player does not move yet: walking is in the unported 77A23/77B9E
  (sound and input first in the frame) and the collision move
- **screens and interface**: intro 3A3CE, sheet 3B59E 3CA57, pickbook
  4193C, spells 37014, inven 92903, book 59C84, logbook 6A75C, icons
  5D876 5DB95, options-range 433DA 44E89 4BAE2 4C242 4F3F6 50C23 56004,
  click 75101 75968 75BF2 76826, talk 14EA8, camera 13A52 (screenshot),
  automap 81425
- **messages / text**: support 7CBA1 7CC66 7CD98, 4A6B5 (TEXT.RSC)
- **sound / music**: sound 68C06, 6987B 698EC 69B7F 69D36, jmem 6A54B
- **time**: 4AB2F (minutes of time), 7E097 - the clock does not advance
  per turn yet (real time 4AB52 is reached through these)
- **game state still by address** (ported elsewhere or small): maplogic
  86D37 (leave), objcode 9A663 9A6D0, 9A915, equip 60430, mplace 25BDD
  26476, sky 3478D 3533F, crime 2118B, damage 2F992, qmisc 30D02, rumor
  13C56, potions 8F31F, bank 6B6BB, travel 9AC43, 2B5EF (qcom debug),
  3CFB9 3FC4B 3FCBD 4259C 67D4F 685EC 728D2 76AF4 76B50 76CF7 78235
  80051 82DF6 8B080 99A37

## Not done

- main's boot before the loop beyond what's listed (C runtime
  initialisers, XnGine start-up, the start-up's scan of ARENA2: the disk
  tables take a fixed file list), the intro screens and character creation
  (a fixed default character), the twelve world updates (need FACTION.TXT
  and the world's faction data), loading a save (save.rs load_game is
  ported; not wired into the Engine yet), BETAPLYR.DAT bindings (`bind`
  sets them by hand).

## view/ (dagger-view)

A separate crate (winit 0.30 + softbuffer 0.4) over the Engine: a 320x200
framebuffer scaled 3x, the game's palette (ARENA2\PAL.PAL), the Engine
turned every 55 ms, window keys passed as scan codes. The placeholder
frame plots the world's objects top-down around the player (coloured by
object kind). `--shot OUT.ppm --turns N` runs headless and writes the
frame (checked: Privateer's Hold's blocks plot as the dungeon's cross).
The window itself was built but not opened here (no display in the
round). The view crate is outside the root package, so the gate does not
build it: `cd view && cargo build --release`.

## Tests

tests/engine.rs: a new game reaches region 17, a dungeon, full health, no
error boxes; 12 scripted turns; two runs digest equal turn for turn.
