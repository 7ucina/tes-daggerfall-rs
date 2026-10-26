# Engine completeness (saves, the world updates, the bindings, creation)

On top of the front-end round's `Engine` (src/engine.rs).

## Saving and loading

`Engine::save(slot, name)` / `Engine::load(slot)` run the ported
`save::save_game` (7A638) and `save::load_game` (7A983). `save_files(slot)`
and `put_save_files(slot, files)` move a slot's files out of and into the
DOS model; `Engine::load_dir(img, opts, dir)` starts from a host save
directory (a new game set up first, as the title screen's load starts
from; loaded through slot 5).

- 7A983 sets the region to FFh before the area load, so the load always
  changes region: the engine's default for 1DF7F now loads the region's
  tables for real (map::load_region). Before, the dungeon load found no
  location.
- The engine answers the loader's remaining callees by default (SaveHooks,
  TreeLoadHooks: 20057 place_player, C2FF5 reset_camera; QcomHooks).

tests/engine_save.rs: after 8 turns a save loads back to the same
position, health, clock, region and area, in the same engine and in fresh
engines given only the files; two fresh engines loading the same files
save byte-identical files; file sizes stay put round after round.

Not a byte-for-byte fixed point, and why: each load rebuilds the area (new
object ids, the seed and the BIOS tick count moved), all of which are
saved. The first load also writes ARENA2\AT65535.AMF (the area left during
the load while the world's id is FFFFh - ported routines, tested against
the original elsewhere) and the next save's SAVETREE.DAT is 2936 bytes
larger (54116 -> 57052), stable after that. **Unverified**: whether the
original grows the same way after a load (no generator runs the original
over a whole save-load-save of an engine game).

## FACTION.TXT and main's twelve world updates

New games now read FACTION.TXT (factiontxt::load_text, as main's start-up
does) and run `mainloop::world_updates` before the start, with real
rumours (rumour::write / compact / open / close; 342E3 real for the text,
2CE9E quest symbols by default). Before, a new game had no factions at
all (SAVEVARS.DAT 6096 bytes; a loaded game's 39768). The original's
50E3F also re-reads FACTION.TXT when a game is made new after an ending;
the engine's new game doesn't go through 50E3F.

## Key bindings: init.c's controls (newly ported, differentially checked)

The bindings file is named by Z.CFG (`controls betaplyr.dat` in the shipped
Z.CFG; the default name is controls.dat): src/controls.rs ports init.c's
4F07D..4F19C - the default 26h-byte binding table (18484C) copied into
195EB0, then the file read (36h bytes of settings into 195E7A, 26h of
bindings) with XnGine's mouse sensitivities set (CE88D, x6, at least 6),
or, with no file, read (CE8A0) and divided by 6; XnGine's 152A04/152A02
filled from the settings. harness/gen_controls.py runs the original's
slice: 600 synthetic cases (names, missing/short/exact/long files,
sensitivity edges, garbage around) + 20 with the install's own
BETAPLYR.DAT (aim block on its own stream). DGROUP is digested below
1B4000h (the original's start-up left its stack above), plus XnGine's
152A00..152A34. Mutations 23, 19 caught; the misses are unobservable (the
first copy's checker line and noted size; fd < 0 / <= 1 for < 1 - open
never gives 0 or 1).

The engine runs it after Z.CFG and the disk set-up: `Engine::binding(a)`
and `Engine::input_for(&[actions])` press game actions by the real
bindings (tests/engine_controls.rs compares with BETAPLYR.DAT).

## Character creation (scripted)

`Options::creation = Some(Creation { class, answers })`: the standard
class's CLASSnn.CFG loaded into the class record [195BEC] (6CB53, real),
the eight attributes from the class record +3Ah, level 1, then the
background questionnaire (character::questionnaire, 245EF, real: the
answers from the script, or at random when None as the original answers
an unshown questionnaire) - biography, BIO.DAT, its effects. Item makers
60430/6077F/5F75B by default. tests/engine_create.rs: four classes, the
class record equals the file, attributes from it, BIO.DAT written, the
start unchanged; same script same digest, other answers another.

**Not differentially checked**: the order of these steps (the intro's
screens and the routine sequencing creation aren't ported), and the
attribute roll the original's screen applies after the class is chosen
(not ported: the engine takes the class's base attributes). Race, sex,
name, face, reflexes and the custom-class screens (custom.rs is ported but
needs its screen driver) are not in the script yet.

## Remaining blockers

- Creation's screen sequence (3A3CE's intro and creation screens) and the
  attribute roll; race/sex/name/face.
- Whether the original's saves grow after a first load (above).
- 50E3F (a new game after an ending) not used by the engine.
- The movement round owns walking, time per turn and 9A6D0.
