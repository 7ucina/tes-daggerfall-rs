# Scenes: more places for the 3D view's vectors

## What gen_view covers now

gen_view's blocks after Z.CFG's start (Privateer's Hold) were outside
two places in region 17, one in 5 and a town in 23 - the climate bytes
E6h/E7h (C2881 0) only, and no water. Added (`MORE` in gen_view.py),
each its own random stream after the old lines (the first 46 lines are
byte-identical):

| start | what | cases |
|---|---|---|
| 0, 15 t | desert (climate byte E0h, C2881 2) | 6 |
| 1, 53 t | mountains (E2h, C2881 1) | 6 |
| 22, 5 t | climate byte E3h | 5 |
| 20, 2 t | climate byte E5h | 5 |
| 32, 9 t | climate byte E8h | 5 |
| 17, 1231 t | Daggerfall (the city) | 6 |
| 1, 279 d | a flooded dungeon (level -496) | 8 |
| 16, 270 d | a flooded dungeon (level -360) | 6 |

**Water.** [12DE00] is set every frame by 3478D from the dungeon block
under the camera (+19h); the scene session ends before any frame, so it
is 10000 there. A `start R L d water X Z LEVEL` line: gen_view puts the
camera in the grid cell (9A915's 32x32 of 400h) nearest the start whose
block has water and sets the level from that block's +19h, as 3478D
would, then snapshots; tests/view.rs writes the same three values after
Engine::scene_at. frame.rs's camera then draws the surface (12F79C).

How the places were found (scratch scripts, not committed): MAPS.BSA's
MAPTABLE types (low 5 bits: 0 city, 4/7/10 dungeons) and a scan running
4F4B7 from a snapshot just before it for each candidate, reading the
climate bytes and every value the block builder copies from [1995FC]
into a block's +19h (most dungeons have some water).

**All 89 cases exact** (screen and XnGine's state C0000..160000). No
divergence showed up: the ported path already handled the new climates,
Daggerfall's blocks and the water.

17 of the 47 new cases draw the same uniform screen (38c165c5, as some
old outdoor ones do): a random offset that puts the camera below the
ground or in a wall. They still compare XnGine's state.

## Mutants (re-aimed survivors)

Run against `view` (and `viewobj` for view.rs) with the new vectors.

**view.rs, the "not reached by the data" survivors of engine3d-3: 10,
7 caught.**
- Caught now: the climate's variant in model_of (both `* 4` and the
  climate byte), file 0D2h's light scale (the file test and the 3Fh),
  record 3E6h's model test, the in-flight frame bound (`>=`), kind 7's
  flicker level shift.
- Still missed (not reached): the 262h/20h heading or (no model
  262h with sub-record 20h in these places); kind 9's in-flight scale
  3F0100h and the parent's +17h halving (no flat in flight with frames:
  needs a missile or a spell in the air in the scene).
- Later (fin-E): all three are caught by gen_viewobj's aimed cases (model
  262h/20h, and kind 9 in flight over the scene's pictures). See
  docs/rounds/fin-E.md.

**water.rs against `view` alone: 4, 2 caught** (the run's shade lookup
and its empty-count test), so the full view reaches the surface. Missed:
the shade table's mask `!0xFF` against `!0x1FF` (the game's shade
tables are 200h-aligned: equivalent on its data) and the row's rounding
80h against 7Fh (no row lands on that tie; gen_water's aimed cases catch
it).

## Not done

- **An interior** (a building): scene.py's start only takes a region,
  a location and 'd'/'t'; entering a building (876AD) from a town start
  isn't modelled in the session. Left.
- A swamp-heavy or snow start beyond the climate bytes above: the scan
  found E0h, E2h, E3h, E5h-E8h among the first city of each region; all
  are now covered. E4h showed only for regions 2-8, which have no
  locations in MAPS.BSA (the starts there end the game).

## Checks

quick (view): exact; gen_view byte-identical under LEAKCHECK=1; the
leak-checked view test passes; clippy clean.
