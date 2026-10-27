# Final round 8d: a whole new game in tests/turns.rs

The last of STATUS round 8's blocks: block 20, 50 turns, every one of
them matching the original's screen and DGROUP.

**Merge after the helpers round (final round 3).** Block 20's tutorial
runs qcom's action 2Bh, whose helper 290DD that round ports
(`qhelp::same_building`). Without it, only turn 0 matches here. With
that round's qhelp.rs and its qcom call sites in the tree, all 50 match;
that is how the vectors and the checks below were made. Those files are
not committed here.

## Block 20

`leave` gives a character and sets [195D7C] negative, so main's loop
leaves its first turn for the death/load screen. It then restarts into
intro.c's 3A3CE, fed `CREATION_FEED` (harness/gen_turns.py), which
makes a whole new character:

- the main menu's S, the province, the sex, the class from the list;
- the background with its questions not shown;
- generate.c: the name "ann", the face, the bonus points held onto the
  first attribute and the skill groups, the summary;
- the new game's movies (C1500 stubbed on both sides) and 4BCFA's start
  quests, _BRISIEN and _TUTOR__.

The game then plays on through the tutorial's boxes, walking.

The feed's list repeats once it runs out. After the creation's tail
(`-*400`) it starts over, so the later turns' boxes take its keys and
clicks again. Both sides take the same input on the same frame.

## What the block needed

The WIP patch from final 8 (feed entries with the mouse, generate.c's
frames, 425F2/3F358 for real in `Restart`) is in. On top of it:

- **`Machine::count_bound` counts each loop on its own** (15ee342).
  harness/bound.py keeps one count per hooked address; the port kept
  one per run for every bounded loop. A whole creation in one turn spent
  area.rs's 300-draw budget for qinit's place picker on the image
  decoders' segments (about 10000 visits). So _TUTOR__'s place pick gave
  up, memory rolled back to there, and the second start quest never
  loaded: this was the "BRISIEN vs TUTOR__" and the zero [18DC0C] and
  [18DC24] of final-8.md. The two sides' find orders were the same all
  along. Each caller now names its loop by the original's address. The
  picture loader's loops and the texture heap's walks keep one shared
  count (`texture::LOOPS`), as gen_picture's `bound_loops` counts them.
- **intro.c's movies honour a stubbed C1500**: `VidHooks::plays`, which
  the Engine's `Vid` answers from `Defaults::stubbed`. gen_turns stubs
  the player, so the original's 3AF3F only waits for the button's
  release. The Engine played the three movies, which cost 5 frames:
  final-8's "5 frames more".
- **2CE9E** (a quest symbol's text) runs for real in `Defaults::answer`
  (quest.rs `symbol`). The tutorial's fast-travel message expands a
  clock's days with it.
- **4BCA6** (the current quest ended, quests.rs `end_current`) is routed
  in enginerare.rs. It is qcom's end action: the tutorial's last quest
  ends in turn 1.
- Debugging aids on both sides: `TURN_FRAMES` prints the ticks, and
  `TURN_DGEVERY=N` dumps DGROUP before every N-th fed frame (the bisect
  that found the last two). gen_turns gains `TURN_WATCH_DEPTH`.

## Checks

- **quick.sh**: turns, creation, intro, vid, text and all 25 `engine_*`
  tests pass. The turns generator regenerated the whole vectors file
  byte-identical, block 20 included: 1053 turns, none differing (with
  the helpers round's qhelp in the tree).
- **qcom**: it fails with the trial qhelp in the tree (the helpers
  round's own vectors carry those changes). It passes on this branch as
  committed.
- **Mutation** (with the trial qhelp), all caught:
  - the count shared again (`find(|_| true)`): turns;
  - the limit off by one: frame, sprite, qinit;
  - `plays` ignored, or ignoring the stub: turns;
  - 2CE9E answered 0, 4BCA6 answered 0: the new `final8d_routes_run` in
    engine_routes.rs, which checks both routes by effect. The turns
    block doesn't catch 2CE9E alone: the symbol's text sits in the box
    mid-turn and is overwritten before the turn ends.
