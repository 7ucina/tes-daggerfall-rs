# chargen-4: character creation end to end against the original

Scope asked: (1) the original's 3A3CE run through a whole creation (the
real background 245EF and generate.c's 9063D) on scripted input,
compared with the Engine's `Creation::intro` run of the same script;
(2) custom.c's screens 52DC3, 53494, 537B6; (3) a mutation sweep of the
`Intro` adapter's routes; (4) a dagger-view switch to create a character
through the intro screens.

## (1) Done: `harness/gen_creation.py` / `tests/creation.rs`

The original's 3A3CE runs with the class questionnaire 51026, the
background 245EF and generate.c's 9063D all for real. The Rust side runs
the same scripts through enginequiz.rs's `Intro`, the adapter
`Creation::intro` uses, with a plain `Defaults`. Compared: the result,
the player's block, the class record, the rand seed, the screen, the
work buffer, DGROUP and the heap. All 24 cases match (16 whole creations,
8 that stop where their scripts run out, on both sides).

The input goes where the Engine's adapters take it from, a queue per
stage (the innermost of 51026, 245EF, 9063D running, tracked by their
entries and return addresses):
- intro: 12B136 the next mouse state, 1427A8 the next menu key, each
  yes/no box (3F09F kind 5 opened, or 425F2 while [196271] is 0) the
  next box answer;
- quiz: the answer keys a, b, c held one a read, 3B0B4 (the class
  offered) taken;
- gen: the next mouse state and the BIOS ticks + 7; the name's field
  (8C566 / 8C5C9) filled at once;
- story: 24AB1 the next scripted answer into [190D66] when the questions
  are shown (butn02's second button; half the cases).

Cases vary the province, provinces refused in their boxes first, boxes
answered as they open or by a later frame's input, the sex, the
questionnaire's answers, the background shown or not (and its answers),
generate.c's points spread, the name.

Stubbed in the original as the Engine has them: the cursor; the mouse
hidden or shown in the questionnaire and generate.c; the flips to and
clears of the VGA page A0000h; the films (3AF3F, 3B1D6, 51B3E); CD367
(the palette shifted to six bits, no DAC); 12D851 (the DAC itself); the
start's own steps (50220, 4F4B7, 4BCFA, the Engine's set-up's); and what
the Engine answers by default in creation: 3F358 (present) and 3F181
(notice), besides the boxes 3F09F and 425F2.

### Why chargen-3's attempt stalled (set-up, not the port)

- **"Unable to allocate OBJECT memory" in 245EF** (from 8DCE3, the
  background's starting items): the object system wasn't started. The
  cases run on a PoolWorld session, the player object sized to the block
  the case fills (0x47 + 260h): filling a 200h object's block overran
  the next pool block's header and the free list.
- **The background's record loads**: 3D412 reads [195D6C], which the
  nested loads point at TEXT.RSC's start-up handle [195D78] (4A6B5).
  Left 0, both sides read fd 0, which the two DOS models answer
  differently. Both handles set to TEXT.RSC's on both sides.
- 12D851 (the palette to the DAC) waits on the retrace bit: stubbed.
- TEXT.RSC opened once (9DC59) for the questionnaire's record 9000.

### Port gap found and fixed: the Engine's list popup

uisupport.rs's port of 7D3CA / 7D5D9 (the class list, and every list
popup engineui routes) reaches 8CA9A (set up the window), 8CCC8 (add an
entry) and 7D53F (run it) by address; the Engine answered them by
default, so the list showed and picked nothing. engineui.rs's `By` now
runs picklist.rs's ports for them (`setup`, `add`, `run`). The creation
cases where a mistimed click lands on the list button exercise it.

## (3) Mutants (`Intro` adapter, enginequiz.rs; the list routes, engineui.rs)

Swept against tests/creation.rs. enginequiz.rs's `Intro`: 22 mutants
over two sweeps. The first sweep (5 didn't build and 3 didn't apply:
lines holding `=>` and texts found twice, rewritten) showed the scripts
never refused a province, never answered a box late, and the screen
wasn't digested; the generator now does all three. Of the second sweep's
15, 7 are caught and 8 survive:
- the box answer taken at any 3F09F or 425F2 (not only an opened box or
  a frame while [196271] is 0): equivalent. 3A3CE's frames (425F2) run
  only inside a box's wait loop, which ends once [196271] is set;
- the box "opened" test without its kind 5: equivalent (3A3CE opens only
  kind-5 boxes: intro.rs's two 3F09F calls);
- the palette (CD367) dropped: its six-bit shift lands in a buffer
  reloaded before anything reads it, and the DAC isn't compared;
- the screen clear (143914) dropped: the screen is drawn over whole
  afterwards;
- the start's steps (50220, 4F4B7, 4BCFA) to `Defaults`: equivalent here
  (`Defaults` answers them by default too);
- the write-backs of the unused quiz answers, screens states and
  background answers between passes: unreached. Only a second pass (9063D
  returning 1, generate.c's DONE) reads them back, and no script reaches
  DONE.

engineui.rs's list routes (8CA9A, 8CCC8, 7D53F): 3 of 3 caught.

## (4) dagger-view `--create`

`dagger-view --create [--name NAME]` (`--intro` is the intro movie, video-2's) makes the character through intro.c's
whole new game on the window's input: the main menu, the province map,
the boxes, the class (questionnaire or list), generate.c's screens. The
game thread builds the Engine with `Engine::new_game_fed` (new: the
front end's feed set before creation runs, so every creation adapter
takes the window's input instead of its script). Limits: the background
is answered at random (its shown questions take `Creation::answers`,
not the feed); the name comes from `--name` (generate.c's text field is
filled at once); during creation the window keeps its own palette
(the feed sees memory, not the DAC). Not run interactively here (no
display); the crate and the view build and pass clippy. `--shot` with
`--create` has no input and stops.

## Not done

- **(2) custom.c's screens 52DC3, 53494, 537B6**: not started (about
  3 KB: 52DC3 1745 bytes, 53494 802, 537B6 540; their callees 53E83,
  54526, 54DC5, 5506F are in custom.rs). Still by address; the Engine's
  custom class is a stand-in.
- generate.c's DONE (a second pass back to the province, 9063D returning
  1) is never reached by the scripts, so the adapter's write-backs of the
  unused quiz answers and screens states between passes are unchecked.
