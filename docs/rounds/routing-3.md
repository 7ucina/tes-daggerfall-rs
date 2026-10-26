# Routing, round 3 (R54)

On top of screens-10.md, screens-11.md and routing-2.md (and master's
fast travel, travelmap-2.md).

## The frame's last three by address (src/frame.rs)

1025B now runs the spellmaker's frame 37014 (spellmaker.rs), the court's
step 2118B (crime.rs `court_step`) and starting a picked quest 4C242
(qinit.rs `start_picked`) as their ports, each under its own `guard` (a
fault inside ends the frame there, as the original's does). `ByCall`
gained `SpellmakerHooks`: each hook the call it stands for, with the
registers gen_spellmaker.py logs (7CA1F's second colour, CE31C's stack
argument and 7D62B's three not passed; 37740, the spin on the closing
key, a call: the test's and the Engine's let the key go).

gen_frame.py (`INSIDE`): while one of the three runs (a code hook at its
entry, cleared at its return address), what its port calls by address is
stubbed with the arguments the port passes (registers, logged stack
dwords, ret N) and answered from the case's queue; everything else is as
outside them. Inside 4C242, 6CB53 and the path builder 6D13E run for real
(`INSIDE_REAL`: qinit.rs loads the quest file with disk::load_file, as
REAL_FROM does for 78566).

Two harness findings on the way:
- The court copies its picture to [143550] (64000 bytes). The cases leave
  [143550] at A0000h, which in this flat layout is game code - the copy
  overwrote the memcpy itself (AD326..) and the original faulted at a
  garbage address. crime.rs now makes a copy (and the prison's clear) to
  the VGA page a call (ScreenHooks `0xA_1023` / `0xA_0040`), as its other
  clears of that page already were; gen_frame.py's `vga_copy` stubs A1023
  there, only inside the court (hud.c's copies to A0000h - zero bytes in
  these cases - stay real). tests/crime.rs and tests/death.rs unchanged
  and passing.
- In 14 of frame2's monster-block frames the guild pick ([1961F5]) loads a
  quest for real, and the load runs AB6C0's fill off the address space
  one dword at a time (B720B; its destination never 20h-aligned): past
  the 40M budget. Those frames are `hang` lines (the result only, the
  case ends there); a budget of 100M does not finish them either
  (HANGPROBE: 'open'). Left as is.

frame, frame2 and mainloop regenerated: frame and mainloop keep their
outcome counts; frame2 trades 28 ok, 5 exit and 4 fault frames (in the
cases after a hang) for 14 hangs and one more bound.

## Conversations in the Engine (src/engine.rs)

- 15674 (talk.rs `start`: refusals, disposition, the language fee or the
  conversation 14AE8, which puts the game in mode 0Ch) and 756C6
  (building.rs `person`: plain talk, quest events first) run for real; a
  click on a person (75EA2 -> 751DB, building.rs, routed by xnmove-2)
  reaches them. The frame's conversation screen 14EA8 then draws.
- The Engine's 2118B and 4C242 arms are gone: the frame runs both itself.
- tests/engine_talk.rs: a creature of a career speaking the common tongue
  talked to through 756C6: mode 0Ch, TALK01I0.IMG on the screen (80% of
  its bytes: the face, log and lists drawn over it), escape ends it.

## Mutants

src/engine.rs routing (tests engine_routes, engine_talk, engine_modal,
engine, engine_screens, engine_cast, engine_travel): 16 mutants.
- First pass: 4AB2F, 94FA8 and 37740 were reached by no Engine test
  (missed): tests/engine_routes.rs now checks minutes passing (the clock
  moves by them), the chosen item used (marked used, +2Bh bit 1) and the
  spellmaker's key let go; all caught.
- `FrameHooks::screen`'s list: dropping click.c's three or their popup was
  missed (no Engine test opens them; the buildings' services do):
  `the_engine_runs_the_frames_screens_itself` checks the list; caught.
- 15674, 756C6, 14EA8: caught.

src/frame.rs routing (tests/frame.rs: frame, frame2, mainloop): 40
mutants, 12 caught, 26 missed, 2 not applied (their text occurs twice).
The misses are real gaps, not equivalents - the frame's cases seldom put
the game in these modes (screens-11 noted the same: "none of these is up
in the cases"):
- dropping 1025B's calls of the conversation 14EA8, the item maker
  56004, the magic-item list 5D876, click.c's four, the text panel, the
  ticker, and framemisc's level_up, timers, training and pictures: no
  case has their state set (each is checked pixel-exact by its own
  vectors; only the call from the frame is unchecked);
- running the spellmaker, the court or a quest's start without their own
  `guard`: no case faults inside them;
- the spellmaker adapter's hooks other than its drawing (37740, 3F181,
  7CAEB, 392AD, 39C09, 7D62B, 7D24F, the button handler, 12B49E, 3F358):
  the 33 frames that run 37014 only draw the page. The adapter follows
  gen_spellmaker.py's logged registers, but nothing here checks it.
Caught: dropping the three new ports, the spellbook 4193C, options
433DA, the ambience, and the spellmaker's drawing hooks (CB552, 7CA1F,
CE31C, CD20E, 5A5D2, 7EC8F).
Closing these needs aimed frame cases that set each mode's state (its
pictures loaded, the spellmaker's page and pick, a panel text, the
ticker): not done in this round.

## Left

- frame: trade 685EC and 8B080 by address.
- Engine: the spellmaker's frame draws through the frame's adapter (its
  drawing defaults: not on the Engine's screen); 59973 (a person's block)
  is still a default, so talking to people (kind 8) rather than creatures
  meets an empty block.
