# Whole-frame round 3: the dungeon's turns, screen and DGROUP

Goal: DGROUP matching in the dungeon's turns, a longer dungeon block, and
the touch-spell test exact again.

## How many turns match

| Block | Turns | Screen and DGROUP matching |
|---|---|---|
| Privateer's Hold | 64 (was 8) | all 64 |
| Outdoors (17, 179) | 8 | none (the sky: the sky-2 round) |

`MATCHING` is `[64, 0]`, and it now counts a turn only when its screen
and DGROUP both match, after a matching set-up.

DGROUP is digested with 1B53D8..1B5520 zeroed on both sides: the C
runtime's start-up stack, residue of the DOS start-up the Engine doesn't
run (nothing reads it). That is the only range excluded. The save name
[1A5B88] matches now: the Engine kept Z.CFG's "maps mapsave.sav" (the
config port reads it) and then overwrote it with "MAPSAVE.SAV"; the
overwrite is gone (the DOS model upper-cases paths, so the files are
found the same).

## The longer block (harness/gen_turns.py)

The dungeon's 64 turns: the first 8 as before, then walking, a turn, the
character sheet (F5) up and Escape, the logbook (L) up and Escape,
swings (the right button held, the mouse across), the spellbook
(Backspace), Enter on its spell and Escape, walking back, running
(Shift), turning with the mouse, a jump, looking up and down, diagonal
walks. The outdoor block keeps its 8 turns.

The original spins on a held key at 31 places (`cmp byte [key], 0; jne`
to itself: the sheet's close 3B4AF, the logbook's 6A86A, ...); nothing
lets go of the key inside a turn, so it hung at the sheet's Escape. The
generator now finds those spins and lets the key go there at once,
which is what the Engine's defaults do without a front end's feed.

## Why DGROUP differed, and the fixes

- **[195B44]**: 67D4F (the player's ongoing effects) was a default.
  Ported with 680DD (one effect) in `src/ongoing.rs`.
- **[1A59D4]**: 80051 (the room notice's countdown) was a default.
  Ported in `src/ongoing.rs`.
- **The trail (1A4CA0.., 1A4FB8..) and [1940D7] bit 40h**: 76B50 (a
  footstep each 100 units walked) was a default. Ported with 76DB9 (a
  step of the trail) in `src/ambient.rs`.
- **1A5A68 (100 bytes)**: the arrow's save under it. walk.rs's port of
  8059B asks 144E84 (the screen read back) by address, which the Engine
  answered with nothing. 144E84 now goes to `screen::read_back`; 80637
  (the save put back) and 8059B itself are routed too.
- **[196484] and [195AE0]**: the click's pick (walk.rs asks 13F4B with x
  and y only) reached pick.rs with an out buffer of 0: it cleared 12h
  bytes at address 0 and filled nothing. The route now gives the click
  its buffer, `walk::CLICK_BUF`, which moved to 3EFB50: 80A72's local
  where the original's stack has it with main's loop entered at ESP
  3EFC00, as the harness's turns run it. (The pick keeps the buffer's
  address at [196484] and 74024 at [195AE0], so the address shows.)
- The swing's pick (733AD's 13F4B, `FrameHooks::stale`) got 0 for its
  buffer in the Engine too; it now gets the same buffer and the two
  dwords held there. No turn reaches it yet.

## Ported (bit-exact)

| Module | Routines | Generator / test | Cases |
|---|---|---|---|
| `src/ongoing.rs` | 67D4F, 680DD (4B1FB inline: 7DF35's building of kind Eh), 80051 | `gen_ongoing.py` / `tests/ongoing.rs` | 2000 (with the two below) |
| `src/ambient.rs` | 76B50 (footsteps), 76DB9 (a trail step) | (in `gen_ongoing.py`) | |

Callees by address: 2E914, 60270, 96F95, 8E3F7, 67A1D, 4B796, 8BD50,
7CBA1, 69938. In the Engine: 67A1D goes to `disease::add_condition`
(XnGine's C7FD9 as `attack::across`), 8BD50 to `names::building_name`,
the rest to the defaults (2E914, 60270, 96F95, 8E3F7 are still defaults
there: an item's wear, breaking and the region's harm aren't applied in
the Engine yet).

76B50's ground kind for an area byte other than 1..3 is a stack word the
original leaves (`stale`); the generator keeps the area in 1..3 and the
Engine passes 0.

## Tests

- `tests/turns.rs`: [64, 0] with DGROUP.
- `tests/ongoing.rs`: 2000 cases, all exact (faults compared).
- `tests/engine_routes.rs`: the routes by address - 76DB9, 8059B and
  80637, 67D4F with a condition's bonus through 67A1D, 80051 with a
  rented room (the inn named through 8BD50), the swing's pick buffer.
- `tests/engine_move.rs`'s touch spell is exact again: under the game's
  random stream (the original's), laid at once the creature saves; laid
  a turn later it takes it. (The Engine's outcome; the original's
  outcome for this set-up isn't generated.)

## Mutants

- **`ongoing.rs`**: 84 + 11 re-run. Missed, all equivalent:
  - `limit != MAX && strength != 0` without the strength, and `+7 != 0 &&
    strength != 0` without it: 680DD returns at once for any kind but 3
    at strength 0;
  - the region's `& 1 && sun`, `& 2 && !sun` without the sun test: 680DD
    kind 5 makes the same test on its argument;
  - an enchantment's kind not sign-extended: kinds of 8000h and up match
    no case either way;
  - 4B1FB's `b != 0` dropped: the building record 0 reads low memory,
    whose byte 18h isn't Eh.
  Gaps found and aimed at (now caught): 0x11 with argument 0 in a kind-Eh
  building; 80051's kinds 4 and 9 and its area / rectangle tests.
- **`ambient.rs` (footsteps, trail step)**: 28 + 7 re-run. Missed, all
  equivalent: the trail index's `rem0` as an unsigned `%` (they differ
  only for indices whose table write faults first); the floor kind's
  sign (a byte of 80h..FFh is out of 0..4 signed or not). One didn't
  build and was rewritten. Gaps aimed at (caught): the distance at
  exactly 100, the camera at the floor (and around 2^31), the ghost bits
  200h / 400h, a floor kind of 4.
- **Engine routes**: 13, all caught (`engine_routes`, `turns`,
  `engine_move`): 67D4F, 80051, 76B50, 76DB9, 8059B, 80637, 144E84, the
  swing's buffer, 67A1D, 8BD50, the save name, the click's buffer and the
  pick's out argument.

## Checks

- quick.sh after merging master (engine3d-3): turns, ongoing, ambient,
  walk, frame, view, viewobj and all 13 engine tests pass (engine_talk
  too, now).
- LEAKCHECK: gen_ongoing and gen_turns are byte-identical with it on;
  the leak-checked run of turns, ongoing, engine_routes, engine_move and
  walk has 0 failures. It caught one leak first: cases planting records
  near the top of memory read what earlier cases left there; the top
  200h bytes are now cleared on both sides each case.
- clippy (crate, all targets): clean.

## Still differing / left

- Outdoors: the sky (sky-2 round).
- The dungeon's still-defaulted routines in these 64 turns change
  neither screen nor DGROUP; the item effects' callees (wear, break,
  harm) and 4B796 are among the defaults.
- engine_talk fails on master as merged (another round's fix).
