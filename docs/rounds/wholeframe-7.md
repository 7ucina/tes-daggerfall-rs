# Whole turns part 7: the encounter roll; the rest and pass-out blocks

Goal: port the per-minute encounter roll 26565 with its spawns and
raise the rest and pass-out blocks to full parity; add a building, a
fight to the death and save/load blocks; mutation-check the routes
wholeframe-6 added.

## Result

- **Ported: 26565 and its spawns 266C7 / 2675D** (src/spawn.rs), routed
  in the Engine through the frame's hook set (`frame::ByCall`, whose
  `SpawnHooks::place_near` is 77960(180h, 300h) by address).
  - 26565(t, now): nothing with [1962A0]; a roll that isn't `now` only
    on the twelfth minutes and not with [196294]. Outdoors (area 1):
    inside the town's area (8661C, arrive::in_area) only at night
    (before 168h / after 438h of the day), 1 in 24 unless `now`, a
    creature placed (266C7); outside it 1 in 24 by night, 1 in 36 by day
    (unless `now`), a creature ahead (2675D). In a dungeon (area 3) only
    resting ([196274] 10h), 1 in 36: one of the six at [1951ED].
  - 266C7 / 2675D(kind): none for FFFFFFFFh; a 293h-byte kind-12h child
    of the world, +15h bit 0, a fresh id of the world's kind, 78566, +270h
    1. 266C7: 77960 placement, deleted when there's no room, else
    [196299] set. 2675D: CE6E2 400h out at the camera's heading (the
    word sign-extended), plus the camera's x/z, on 14B45B's ground,
    [196299] set.
  - **gen_spawn / tests/spawn.rs: 1500 cases, all exact** (538 spawn
    through 78566; seeds aimed so half the rolls pass; minutes on the
    twelfths and the day's edges; inside/outside/on the area's edges;
    direct spawns of every creature kind, classes and FFFFFFFFh), on
    gen_guards' booted object session. Generator byte-identical under
    LEAKCHECK.
- **The rest and pass-out blocks**: with 26565 routed their rand seed now
  follows the original's; the only DGROUP difference left is [195B84],
  which the original's 8B3EA (expired timed items, at 8B3F8) clears. That
  routine is ported on the parallel defaults-1 branch (passing.rs,
  a37ba79). **Trial: this branch with a37ba79 cherry-picked matches all
  384 turns, ratchet `[64, 64, 64, 32, 32, 32, 64, 32]`.** The ratchet
  here stays `[.., 14, 0]` so this branch passes on its own:
  **whichever of this branch and defaults-1 merges second must raise
  tests/turns.rs's MATCHING to `[64, 64, 64, 32, 32, 32, 64, 32]`** (the
  assertion is an equality, so the merged tree fails it until then).
- **Not added: the building, fight-to-death and save/load blocks.** A
  "death" block tried first (the pass-out block with [195B14] set, so
  passing out kills) is identical to the pass-out block: [195B14] is
  recomputed before the minute's fatigue, so it needs creatures really
  about - a fight, which the turns harness doesn't script yet (a creature
  in reach, aimed swings). The building needs a door's screen point and
  the interior's load; save/load the save screen's typing. Left.

## Mutants

- spawn.rs: 38 - 36 caught; 1 build (rewritten as `3 | 2` would be
  needed; not re-run); **missed: 78566's stale stack word (0 -> 1)** -
  the word is read only for kinds 2Bh..7Fh, which no encounter table
  holds (encounter.rs: monsters < 2Bh, classes >= 80h); the original's
  value there is its own frame's garbage, not modelled.
- Engine routes (engine.rs) for wholeframe-6's 717EC, 6CB53, 7CA85,
  143914, 5A72F, 3F09F and this round's 26565: 11, first sweep 3 missed
  (3F09F's box dropped, 5A72F dropped, 26565's `now` forced) - new
  engine_routes tests (`an_encounter_comes`, `effects_count_down`,
  `a_record_box_is_shown_under_a_feed`) catch all three on re-sweep. One
  not applied (3F09F's kind default: its text occurs twice).

## Checks

- quick.sh (spawn, turns, engine_routes, engine, engine_travel, engine_modal,
  engine_move, engine_talk, engine_encounter, engine_pick, engine_cast): all
  ok, vectors reproduce. LEAKCHECK on spawn, turns, engine_routes,
  engine_travel: 0 failed. cargo clippy --release --all-targets: clean.
