# Whole-frame round 2: the dungeon's turns

The goal was to raise `tests/turns.rs`'s run of matching leading turns in
the dungeon (Privateer's Hold), with DGROUP matching too.

## How many turns match

| Block | Screens matching | DGROUP |
|---|---|---|
| Privateer's Hold | all 8 (was 1) | set-up: all but two ranges (below); turns: two more bytes |
| Outdoors (17, 179) | none (no sky) | - |

`MATCHING` is now `[8, 0]`.

**DGROUP before the first turn** now differs from the original's only in:

- [1A5B88], "MAPSAVE.SAV" in the Engine where the original has
  "mapsave.sav" (left, as round 1 left it: the save files are named from
  it);
- 1B53D8..1B551F, the C runtime's start-up stack: residue of code the
  Engine doesn't run, nothing reads it.

**In the turns**, two more:

- [195B44] (67D4F, the player's ongoing effects each minute: its last
  minute; 67D4F still a default, with 680DD, 67A1D, 60270 behind it);
- [1A59D4] (80051, a countdown to a check of the location's quest
  markers; still a default).

Outside DGROUP, XnGine's state (C0000..160000, `TURN_PNG` now dumps it as
`.xn`) differs only in the flats queue entries' +0 dword (DB834, DB898 ..):
154D20 `pop`s its caller's ECX there, a stale register the port doesn't
model. Nothing reads it back; the screens match.

## Why the dungeon's second turn differed

- **3478D**, the light, was a default. In a dungeon it moves the camera
  under the block it stands in and takes the light [136911] towards the
  block's (+17h), with the floor [12DE00]: [136911] stayed 0, so every
  shade from turn 1 was a step off (14060 pixels).
- **50C23**, the hour's far distance, fog and background colour, was a
  default; [196283] (the next frame's background fill [12B504]) and
  [199808] stayed 0.
- **77B9E**, the music chooser, was a default: its rand() / srand() pair
  re-seeds the game's random stream, so [1889F0] differed from turn 0.

## Ported (bit-exact) and routed in the Engine

| Module | Routines | Generator / test | Cases |
|---|---|---|---|
| `src/fog.rs` | 50C23; XnGine's 14D23C (the fog's span code patched); 3478D's dungeon and building arms | `gen_fog.py` / `tests/fog.rs` | 2000 (with C9C70) |
| `src/pace.rs` | C9C70, the frame's turning steps (C7DE3..C7DF0) | (in `gen_fog.py`) | |
| `src/ambient.rs` | 69B7F (ambient loops), 69A62 (a looping sound), 69D36 / 69DAA (all sounds off, channels let go), 76CF7 (the camera's trail) | `gen_ambient.py` / `tests/ambient.rs` | 1500 |
| `src/weapon.rs` | 728D2 (the hands' pictures again), 73EDB (freed), 72916 (one hand: weapon, frame script, `weapo1%02d.cif` / `weapon%02d.cif` loaded) | `gen_weapon.py` / `tests/weapon.rs` | 1200 |

Routed only (already ported): 77B9E (`music::choose`, 6974E by address).

3478D in the open air (the sky, the sun: 359B4, 137000.., 35129, 35B3A,
35476, 356EF) is not ported: `fog::inside_light` answers false there and
the Engine keeps its default. The parallel round owns the sky.

The set-up's heap pointers ([18D761], [196A81], [196A9D], [1A4A58]) were
the weapon pictures: the Engine never loaded them (728D2 a default), so
every later allocation sat 260h lower. The sound marks (12345678h at
1A3BD8..), [1A5AD0] and the trail at 1A4CA0 were 69D36 / 76CF7.

## Mutants

- **`fog.rs`:** 63 + 5 re-run. Missed, all equivalent:
  - `c & 0x7F == 3` as `c & 0xFF == 3`: 83h passes on its bit 80h anyway;
  - `target as i32 >> 8 == cur as i32 >> 8` unsigned: the target is at
    most FFFF00h, so neither side's shift of a negative light can equal
    it;
  - a building's night 18h as 19h: halved, both 0Ch;
  - `t < 2Dh` as `<=` and `t > 2A3h` as `>=`: both arms give 3Fh there;
  - the light's `< A00h` as `<=`: A00h either way.
  Two real gaps (the camera exactly 4Ch above the floor, a building at
  minute 168h) got aimed cases and are caught on the re-run. Not checked:
  three mutants that didn't build or apply (the divide's quotient bound,
  its #DE answer, the building arm's pattern).
- **`pace.rs`:** 6; the miss (the slow step written as a dword) is caught
  now that C7DF1 is compared.
- **`ambient.rs`:** 40, all caught after the re-run. The first sweep's 3
  misses were gaps: the loops' handles seldom 0 (channel 3's check never
  mattered), A2460 never answering 10000h (its 16-bit test), and the
  trail's counts already 0 after the case's reset; the generator now
  plants them.
- **`weapon.rs`:** 25, all caught.

## Other tests

- `tests/engine_move.rs`'s touch spell: whether the spell hurts is its
  rolls, and with 77B9E running the random stream is the original's (a
  re-seed each turn), under which this test's creature took nothing. The
  test now lays the spell under the stream as it stands, then under seeds
  1..7, and asks that one of them hurts; the routing asserts are
  unchanged.
- `tests/engine_talk.rs` fails on master as merged (bd9e754) as well, with
  master's own engine.rs and lib.rs in place: after a turn the
  conversation's mode 0Ch is gone (line 118). Not this round's; left for
  the routing-3 round.

## Checks

quick.sh on fog, ambient, weapon, turns, view, frame, mainloop and the 13
engine tests (all pass but engine_talk, above); the three generators are
byte-identical under LEAKCHECK=1 and their tests, turns and engine_move
pass under it; clippy clean for the crate and the view.

## Still answered by default in the dungeon's turns

26476, 3533F, 37014, 3FC4B, 3FCBD, 4259C, 44E89, 4BAE2, 5DA1D, 5DB95,
64589 / 657B2, 67D4F, 685EC, 68C06, 6987B, 698EC, 6A319, 6A54B, 76B50,
78235, 7EED8, 80051, 8B080, 8F31F, 92903, 99A37, CDC99, 152D00, 234EB
(and the hardware stubs). None of them changes the dungeon's screen in
these eight turns; 67D4F and 80051 are the two that still change DGROUP.
