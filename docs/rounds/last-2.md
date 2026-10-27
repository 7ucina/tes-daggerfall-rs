# Last 2: the conversation and travel-map whole-turn blocks

Audit 5's remaining item 2: two whole-turn blocks the playable path
lacked. Both are in `harness/gen_turns.py` / `tests/turns.rs` and match
the original's screen and DGROUP on every turn (`MATCHING` ends
`[..., 50, 84, 40]`).

| block | turns | start | what |
|---|---|---|---|
| 21 | 84 | Daggerfall (17, 1231), `buy`'s pokes | the shop entered, the clerk clicked (the selling menu), its Talk button 769C6 (76952 closes it, 756C6 talks: mode 0Ch); in the conversation (talk.c's buttons at 179B78) the polite tone, "where is" Banks, OKAY (the banks' list), OKAY (the question asked: the clerk's answer logged), the second heading's first row asked the same way, GOODBYE (mode 0), walking off |
| 22 | 40 | outdoors (17, 179), `character` | the travel map's key (action 1Bh: 9A993, mode 13h), the whole map clicked in the region (its map), location 1 clicked (the journey's dialog), CAUTIOUSLY and CAMP OUT, BEGIN (9C3E7: the fare, 9CEC4, the map closed, 876AD entering the Ashwyns Farmstead), walking there |

The scripts are fixed (`talk_script`, `travel_script`); the click
positions come from the button tables in DGROUP (the menu's 187620, the
conversation's 179B78, the journey dialog's 1887F4) and the region's
location table (a place with its known bit, as engine_travel finds one).
Both blocks run `feed view`: each turn's first mouse read finds the
turn's click.

## What differed, and the fixes (src/engine.rs)

The conversation matched at once. The journey found two Engine
differences:

1. **The region's discovery bits.** The click on the whole map leaves
   the home region's table for the clicked one; the original saves the
   old region's bits first (1DC12, maploads.c: a rand() a location,
   1331 here). The Engine's `MapHooks::save_bits` was an empty body, so
   the rand seed fell 1331 draws behind. It now runs the port
   (`map::save_bits`, already tested by the save and crime generators).
   The empty body answered nothing by address, so audit 5's defaults
   inventory could not see it.
2. **CDD81 in the travel buttons.** The Engine's travel `ButtonHooks`
   fed a frame at CDD81 (the map closed by the journey, its fades),
   which took the next input inside the turn: the begin click's button
   was let go before 81425 read it. The original takes no input there:
   gen_turns presents frames only in the message boxes', the save
   screen's and the automap's loops. CDD81 there is now answered by
   default, as everywhere outside those loops.

## Checks

- The full gen_turns regeneration (quick.sh turns, 1180 s) reproduced
  `tests/vectors/turns.txt` byte for byte with the two blocks appended.
- quick.sh passed on turns, engine_travel, engine_talk, engine_routes,
  travelmap, travelbuttons, creation, intro and every other engine_*
  test; again on turns and the engine tests after merging master
  (last round 3).
- Mutation check (src/engine.rs, test turns): 2 mutants, both caught -
  `save_bits` back to doing nothing, and the travel hooks' CDD81 feeding
  a frame again.
- `TESTS="turns engine_travel engine_talk" LEAKCHECK=1 tools/test_all.sh`:
  0 failed. gen_turns doesn't use LEAKCHECK, so its output can't differ.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
