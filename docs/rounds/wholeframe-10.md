# Whole turns part 10: the dying's end; a door clicked

Goal (in order): (1) the fall block through the death's ending (the
palette fade 12D8BD's retrace waits, 2FA97, the VGA page's clears); (2)
entering and leaving a building in town; (3) save then load.

## Result

- **(1) done.** The fall block runs one turn further, through the
  dying's end 2FA97 and the death/load screen 50E3F, to the intro's
  3A3CE (not ported: the chargen-2 round's), where both sides stop and
  compare: 39 turns, all exact on screen and DGROUP (ratchet 38 -> 39).
- **(2) started, not matching.** A twelfth block clicks a house's door
  in the town (gen_turns `door`): the original reaches the door (7461D),
  but that house has no building record ("nothing of value"), and the
  Engine already differs at turn 0. Ratchet 0 for it.
- **(3) not attempted.**

## The dying's end

- **IN 3DAh.** XnGine's palette routines wait on the VGA status port's
  retrace bit 3 (12D851, the fade 12D8BD: first for it to go, then to
  come). Unicorn answers an unhooked IN with 0, so the original spun at
  turn 38. gen_turns (and gen_fade) hook IN and toggle the bit on each
  read of 3DAh (docs/HARNESS.md, "The VGA status port"); the port never
  waits.
- **12D8BD** (`enginedraw::fade`, routed): the palette [12B500] faded to
  EAX's over EDX steps - each value 16.16 at 12BB78 with its step (the
  difference over the steps, `idiv`) at 12C778, each step sent then
  stepped, then 12D851(EAX). Only the last palette stays on the DAC.
- **2FA97** (`damage::death_ending`, routed): the fade to the black at
  196DC4 over 32h, the clears (the VGA page a call; the screen [143550]
  the checked memset, a call where it is the VGA page), 4FF2E, the death
  movie's path (6D13E "anim0012.vid") played by C1500 once the mouse is
  let go, the clears and the palette again, [195D48] = 10000, [19629B] =
  0. C1500 (the video player, the video-2 round's) and the VGA clears are
  stubbed on both sides.
- **gen_fade / tests/fade.rs: 600 cases, all exact** (fade 352 ok / 48
  fault; the end 131 ok / 69 fault: the screen near the top, the
  palettes reaching past it). Each case puts DGROUP back as loaded: the
  checker's records and [195D48] otherwise leaked from case to case.
- **50E3F** (`newgame::reset_world`, ported before, now routed): EAX its
  last clear's pointer 190504h.
- **The stop.** A block may name a routine whose entry ends it (`stop
  ADDR`; the turn reaching it is `bound ADDR | screen .. dg ..`, compared
  there): gen_turns' stub stops the emulator; the Engine's
  `Defaults::stop_at` calls `bound_stop`, and Engine::turn gives None
  with the machine `bounded`.
- **Engine fixes the block showed:**
  - No answers once the machine has stopped (the original made no calls
    past its fault). Without it the restart after the stop ran time
    passing on rolled-back state (an 8 GB allocation).
  - The scene sessions keep the info screen 4F3F6 unshown for good:
    scene.py stubs it for the whole session, and 50E3F's 50220 calls it
    (the doll's slots and the sheet's background were loaded).
- **engine_encounter** keeps the player alive (health full, no dying's
  countdown before each turn): a death now runs 2FA97 and 50E3F, whose
  restart needs the intro's 3A3CE, and the Engine's world then passes
  out without end (the booted character's figures).

## The door (block 12)

The town (23, 0) start shows a house's door face (texture archive 4Ah,
face 1632AAEh) only turned to headings 180h..200h, 427h away
(doorscan-style grid of 12A608 picks). The block: the character as
`character`, the camera, the player's object and the view's +3 turned to
150h, then moved 3D0h along it (x by XnGine's sine at 150200h, z by its
cosine at 150A00h: 1.0 = 1 << 28) - the face fills x 86..118, y 54..146
- and the right button clicked at (96, 94) (a click in the view with the
weapon sheathed picks 6 right and down of the cursor). The block is not
fed: a fed block's first mouse read takes the next frame, which lets the
button go before the walk's click test.

In the original the pick hits (13F4B), 74024 runs, within reach the door
7461D: it returns 0 - this house has no building record ("nothing of
value"). Entering needs another house's door (one with a record).

The Engine differs at turn 0: the original's turn 0 already runs the
click (13F4B, 7461D, 80A72 traced at tick 14, the turn's input holding no
button) and leaves the rand seed [1889F0] and [190504] changed; the
Engine's doesn't click. Not found why (the first turn's button state as
the session leaves it, or the click's path); the next step for (2).

## Mutants

- `enginedraw::fade` (12D8BD), against fade: 9 of 9 caught.
- `damage::death_ending` / `clears` (2FA97), against fade: 11 of 11.
- Engine routes against turns (and engine_encounter): 2FA97's route
  dropped, 50E3F's route dropped, the stop's `bound_stop` dropped, the
  stopped-answers check dropped, 4F3F6 shown again after the scene's
  set-up: all caught. Missed: 50E3F's EAX (190504h -> 190500h) - it only
  reaches 3A3CE, where the block stops (equivalent here).

## Checks

- Before and after merging master (5bc312c): quick.sh turns (all twelve
  blocks regenerated byte-identical), fade and all 18 engine_* tests ok.
- gen_fade byte-identical with LEAKCHECK=1; LEAKCHECK=1 test_all.sh on
  fade, turns, engine_encounter: 0 failed.
- cargo clippy --release --all-targets: clean.

## Left

- The door block's turn-0 difference (above), then a house with a
  building record: entering, the interior, leaving.
- Past the fall block's stop: the intro's 3A3CE (chargen-2's) and the
  death movie C1500 (video-2's).
- Save then load: not attempted (the options/save screens, a typed name,
  the DOS model's files on both sides).
