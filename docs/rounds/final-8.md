# Final round 8: the playable-path blocks in tests/turns.rs

STATUS round 8 asked for four whole-turn blocks. Three are in, and
every turn of each matches the original's screen and DGROUP. The fourth
is not in yet.

## Landed (tests/turns.rs, harness/gen_turns.py)

| block | turns | what it does |
|---|---|---|
| 17 | 16 | Privateer's Hold: the automap opened twice by its key; its frames are fed the arrows, then escape (`feed seq`); walking between |
| 18 | 17 | The house of block 13 entered, then its own automap opened twice (26904's area-2 path: the arrow is a child of the camera's parent) |
| 19 | 60 | A quick save to slot 0; the fall to the death; the death/load screen 50E3F; main's restart into intro.c's 3A3CE (the main menu's L, the load screen loading slot 0); then the saved game played on |

The turns test runs 1003 turns and none of them differ.

What the blocks needed:

- **`feed seq A;B;..`**, a new feed line on both sides: the k-th frame
  takes the k-th entry's keys, and the list repeats.
- **XnGine 12B2EB / 12B2D3** (the pointer hidden and moved) are ported
  (xninit.rs `hide_pointer`, `move_pointer`) and routed in
  `Defaults::answer`. Without them, the original's arrow cursor was
  missing from the automap's last frame. gen_pointer.py and
  tests/pointer.rs now have 1000 cases of the two, and all 5 mutants are
  caught. The turns blocks alone missed the shown-bit guard, because the
  next frame's background copy covers its effect.
- **3A3CE on the feed**: enginequiz.rs `Restart` runs it. Each mouse
  read is a frame, the cursor is moved for real, and the start steps
  (50220, 4F4B7, 4BCFA) and generate.c (`RestartGen`) run for real. The
  Engine's own set-up restart still answers 3A3CE with 0 (`in_setup`).
  On the original's side, gen_turns feeds a frame at each mouse read
  inside intro.c and support.c's 7CF6D. It also stubs A1023's flips to
  the VGA page, which is game code in this flat layout.

Note for rounds 3/5: 12B2D3 and 12B2EB are done here.

## Not landed: (d) intro → creation → first turns

A WIP patch is kept uncommitted:
`/tmp/claude-1000/-home-lucina/219309da-c883-4c5b-b42e-29f85997e432/scratchpad/final8-creation-wip.patch`.
It applies to 39545d5; drop its gen_pointer/pointer hunks, which are
committed.

What the patch does:

- Block 20 sets [195D7C] negative, so main's loop restarts into 3A3CE.
- It adds mouse entries to `feed seq` (`KEYS/B@X,Y`, `*N` to repeat).
- The feed (`CREATION_FEED`) drives a whole creation on the original:
  - S on the main menu, the province click, Y, then M;
  - the class list with Enter, then Y;
  - the background with its questions not shown;
  - the name "ann" typed;
  - the bonus points spent by holding + (step_due needs 6 ticks a step);
  - each OK.
- It adds a `TURN_FRAMES` debug aid.
- It adds generate.c to the frame ranges.
- It routes 425F2 and 3F358 for real in `Restart`/`RestartGen`, because
  the yes/no boxes are answered through them.

Where it stands:

- On the original, the creation completes in turn 0 and the game plays
  on with the tutorial quest's boxes.
- On the Engine, the whole creation also runs.
- Turn 0's screen matches. DGROUP differs (88 bytes).

The differences I found in DGROUP:

- **The start quest loaded:** the original has `TUTOR__`, the Engine
  `BRISIEN`. 4BCFA's "_*.qbn" find order differs between the DOS model
  and the Engine's disk model.
- **Frame counts:** the Engine took 5 more frames (+5 ticks at [195C40],
  XN_TICKS +28h).
- **The restart's tail:** [18DC0C] and [18DC24] were still 0 on the
  Engine side after 3A3CE returned. Not traced yet.

Two more points for whoever continues:

- The feed's tail should close the tutorial's yes/no boxes, for example
  with `1c;-;31;-` repeating. As written, it runs out and the sequence
  wraps around.
- The block takes about 20 minutes to generate.

**Landed since**: block (d) is block 20; see final-8d.md. The causes above
turned out to be the shared bound count and the movies played under a
stubbed C1500.
