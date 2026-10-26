# Whole turns part 4: outdoors and a town

Goal: the outdoor block of tests/turns.rs (0 turns matching), then a
longer outdoor run and a town.

## Result

All **192** turns match the original's screen and DGROUP: 64 in
Privateer's Hold, 64 outdoors at (17, 179), 64 in the town at (23, 0),
the same script in each (walking, turning, running, a jump, looking up
and down, the sheet, the logbook and the options screen up and closed,
swings, the spellbook). tests/turns.rs's ratchet is `[64, 64, 64]`.

(Merged first: sky-2 and wholeframe-3; the generator list resolved with
merge_gens.py both times.)

## What differed outdoors

- **DGROUP: the rand seed.** 78235, the frame's chance sounds, draws on
  rand() each turn; the Engine answered it with nothing, so the stream
  fell behind. Ported as `ambient::chances` (src/ambient.rs) and routed
  in the Engine: outdoors inside the area's rectangle (8661C) of a town
  of kind 0Ch the bells 10h and 17Fh, by day where the climate's sky
  kind isn't 3, 4, 5 or of bit 80h the birds 12Ch/12Dh, a ghost's
  (player +40h bits 600h) 16Fh; in a dungeon with water 12Eh (699D8); in
  a building of kind 5 178h; anywhere with the player's +43h above 8,
  276Ah. The sounds themselves stay by address (69938, 699D8).
- **The screen: rows 81-82 at the ground's far edge.** XnGine's fog
  pass 150040, which the span loop calls through [CEA58] after each span
  once 50C23 turns the fog on, was answered with nothing. Ported as
  src/xnfog.rs on the span loop's registers as 12A93C..12A940 leave them
  (ESI the span, EDI where it was drawn, EBP the count, EBX the surface);
  render::draw calls it directly. Its distances are the immediates 14D23C
  patches into it, read from there; its unrolled loop 14D320 is read as
  code, the `ret` patched over the entry past the count and the 8Bh put
  back (left patched where the loop faults, as in the original). An entry
  that isn't the loop's pattern (a count off its 641-entry table) is
  `bound_stop`.

The dungeon block had already matched with 150040 answered by nothing:
there the fog never covers a drawn span in those turns.

## Tests

- **gen_xnfog / tests/xnfog.rs: 1500 cases, all exact** (most ok, the rest
  faults). 14D23C sets the fog up from random distances, then 150040 runs
  on a span. Each case puts the unrolled loop's bytes back first: a fault
  inside the loop leaves its `ret` patched, and that had leaked into
  later cases of the first version. Aimed: the one-level path's bound,
  the start's, depths between the least depth and the start, depths
  falling along the span, and spans with no fog set up whose immediates
  are each their own (so swapping two of them shows).
- **gen_chances / tests/chances.rs: 2000 cases, all exact.** Seeds walked
  back so a chosen draw lands under its bound or on either side of it.
  Writing it found a port bug: a record past the top of memory read in
  8661C faults the original before any sound, but the port went on to
  ask one; it now stops at the fault before each sound.
- tests/turns.rs: 192 turns.

## Mutants

- **xnfog.rs: 45, all caught but 6, all equivalent:**
  - dropping the depth's reload on the near path: the port never
    overwrites that variable there;
  - `eax > 0` -> `>= 0` and `eax >= 0` -> `> 0` past the one-level test:
    `eax == 0` already took the one-level path;
  - `ebp > edx` -> `>=`: a tie assigns the same value;
  - going on after a fault inside the loop: writes after a fault are
    rolled back;
  - a bound at 150020 on the loop: no count past the table is passed in.
  The first sweep missed 4 more (the immediates' swaps, a tie); the
  aimed cases above catch them.
- **ambient::chances: 25, all caught** (after the bound-tie seeds; 3
  rewritten with `@@` as their text holds `=>`).

## Still answered by default in the turns (no effect on them)

13A52, 234EB, 26476, 2B5EF, 3FC4B, 3FCBD, 4259C, 44E89, 4BAE2, 4D195,
5DA1D, 5DB95, 64589, 657B2, 685EC, 68C06, 6974E, 6987B, 698EC, 69938,
6A319, 6A54B, 6ABA8, 6B2E2, 7EE38, 7EED8, 8B080, 8F31F, 92903, C7F00,
CDC99, CDD81, 12B136, 12B47E, 152D00 (`TURN_DEFAULTS=1`). Several are
hardware stubs on both sides (gen_turns's STUBS); the rest leave no
trace in these turns' screens or DGROUP. The item wear, break and region
harm routines (60270, 96F95, 2E914, 8E3F7) and 4B796 are never reached
by these 192 turns.

## Open

- Rain and snow (C9A89/C9CB9) are by address; no block has weather.
- The water surface 12F79C (engine3d-4's) - no block shows water.
- A longer town run that enters a building (the door's transition).

## Checks

- quick.sh on xnfog, chances, turns, view, viewobj, viewparts, render,
  rendertex, objpass, flatpoly, sky, fog, ambient and the 14 engine_*
  tests: vectors reproduced, all pass.
- LEAKCHECK: gen_xnfog, gen_chances and gen_turns byte-identical with it
  on; xnfog, chances, turns, view under it: 0 failed. It caught one
  leak first: colour pages based near the top of memory read what
  neither side had set; both sides now clear the top 20000h per case.
- cargo clippy --release --all-targets: clean (crate and view).
