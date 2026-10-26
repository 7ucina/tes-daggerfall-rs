# Routing 6: the frame's spellmaker, court and quest-start survivors

Goal: catch the frame.rs routing mutants routing-5 and defaults-7 left -
the three guards (spellmaker 37014, court 2118B, quest start 4C242) and
the spellmaker adapter's hooks EC2A (3EC2A), 7D24F, 39C09, 12B49E, 7D62B.

## What changed (harness/gen_frame.py, PART 1's modes block only)

- **Equipment slots cleared.** In every modes case the player's and the
  four creatures' 27 equipment slots (block + 16Fh) are written 0. Left as
  the pool's words, 67C04 (67C62), 2F9EE (2FA1D) and the hit 2D62F
  (2D7ED) followed them as objects and faulted before the spellmaker was
  reached (defaults-7's finding). The writes draw nothing from the case's
  stream.
- **Aimed spellmaker clicks** (drawn after the existing draws, inside the
  70% that set a spell record): the font height [12DA44] set to 9 (no
  font is loaded; 0 left no effect row clickable), the record current,
  the settings page shut, no list open, then one of:
  - `slot`: the mouse on effect row 0, left down - slot_clicks opens the
    menu (7D62B);
  - `add`: Add Effect (383CC) with a free slot - the list (7D24F);
  - `buy`: Buy (37E07) with a name, the costs 0, the player's things
    emptied and gold 0 or 1000 - the no-spellbook notice (3EC2A);
  - `drag`: the settings page up with a drag in progress and the button
    let go - the cursor (12B49E);
  - `lib`: New Spell (38067) right-clicked with the library allowed - the
    pick (39C09);
  - `fault`: the record at the top of memory - a fault inside 37014.
- **A `quest` kind**: a picked quest (00B00Y00.QBN, $CUREVAM.QBN, or one
  not on disk) with the quests' list [195A00] at the top of memory - its
  object made there faults inside 4C242 (4CED4).
- The kind list gained 'quest', so the modes block's 240 cases redraw
  their kinds; the lines before it are byte-identical, as are frame2.txt
  and mainloop.txt. frame.txt still has no `hang` line.

Reached now in the modes block (FRAME_MODES_ONLY=1 FRAME_DEBUG=1):
3EC2A 6 frames, 7D24F 3, 39C09 6, 12B49E 1, 7D62B 5 (all 0 before);
spellmaker faults inside 37014, court faults inside 2118B (3), quest
faults inside 4C242 (12).

## Mutants (src/frame.rs, test `frame`)

| Mutant | Result |
|---|---|
| notice EC2A call dropped | caught |
| list 7D24F call dropped | caught |
| pick 39C09 answers 0 | caught |
| cursor 12B49E call dropped | caught |
| menu 7D62B call dropped | caught |
| guard around spellmaker::frame dropped | missed - equivalent |
| guard around crime::court_step dropped | missed - equivalent |
| guard around qinit::start_picked dropped | missed - equivalent |

**Why the guards are equivalent:** the frame runs inside the test's own
`m.guard` (tests/frame.rs). A fault inside the port latches the machine:
from then on the hooks log no calls (tests/frame.rs skips a stopped
machine) and every write is journalled and rolled back when the outermost
guard returns, which also gives None. Without the inner guard the port
runs on past the fault with the machine stopped, but nothing it does is
observable - the line compares the state at the fault and the calls
before it, the same either way. The faults inside each routine are now
generated (above), and the mutants still survive: they are equivalent
under the outer guard, not unreached.

A wider sweep of the frame's routing (the screens it runs by address,
the framemisc stages, panel, ticker, the click screens) on the new
vectors: see the table below.

| Mutant (each dropping the frame's call) | Result |
|---|---|
| spellbook 4193C, item maker 56004, travel map 9AC43, magic-item list 5D876, options 433DA, talk 14EA8 (`screen`) | 6 of 6 caught |
| framemisc level_up, pending, timers, training, ambience, pictures | 6 of 6 caught |
| panel 7CD98, ticker 13C56 | 2 of 2 caught |
| each of the four click screens 75968, 75BF2, 76826, 75101 | 4 of 4 caught |

All 18 still caught on the new modes block (1821 s).

## Checks

- Master merged in (the generator list resolved with merge_gens.py).
- `tools/quick.sh frame frame2 mainloop`: all three regenerate the same,
  the frame test passes.
- `gen_frame` is byte-identical with `LEAKCHECK=1`;
  `TESTS=frame LEAKCHECK=1 tools/test_all.sh`: 1 binary, 0 failed.
- `cargo clippy --release --all-targets`: clean.
- No Rust changed this round.
