# Whole turns part 9: the seventh marker's fall

Goal (priority order): (1) wholeframe-8's unexplained divergence - the
fight by the seventh random-monster marker, where the port's player
lands and dies at turn 27 while the original's still falls; (2) the
death screen after the fall block; (3) entering and leaving a building;
(4) save then load.

## Result

- **(1) found and fixed**: an Engine stand-in, not a port routine.
  tests/turns.rs has an eleventh block - the fight by the seventh marker
  (gen_turns `fight7`), 64 turns, all exact on screen and DGROUP. Ratchet
  `[64, 64, 64, 32, 32, 32, 64, 32, 64, 38, 64]`; the first ten blocks'
  vectors are unchanged (the block is appended).
- **(2), (3), (4) not done** - what each needs is below.

## The divergence

Bisected with whole-memory dumps on both sides (TURN_FULL): after turn
26 all of memory matched but for the known residue (152A20, the flats
queue's stale ECX; the DOS harness's own areas; the C runtime's start-up
stack) and seven bytes of the creature's block (+44h..+4Ah, from turn 5).

- **The seven bytes** are the creature's armour values (block +44h), set
  by 4D195 after its equipment is handed out (the original writes 19h,
  then 4D195 55h, then 792C1 clamps to 3Ch). The Engine answers 4D195
  with a default. defaults-6 (branch worktree-agent-a7f2ef131c6ef112b,
  `armour::refresh`) ports and routes it; with that port tried here the
  bytes match. They are outside the screen and DGROUP, and the block
  matches without it. monster.rs's module doc calls these bytes
  "attribute bytes"; they are armour values (defaults-6's armour.rs).
- **Turn 27**: 234EB's answers matched on both sides (TURN_CALLS against
  a temporary trace in collide.rs), both returning 10h at tick 2Eh - the
  player falling through the open with nothing in reach. The Engine's
  234EB route then applied an old stand-in: a refused move (10h) with no
  list built ([196B0C] 0) moved the object in x and z and set [196277]
  (on the ground) - a flat floor at the object's height, from before the
  dungeon's models were loaded. Grounded in mid-air, the player's fall
  [195AB8] ended at once and the landing's damage killed (195D7C =
  1000, the death screen 50E3F reached in the Engine).
- **Fix** (src/engine.rs): 234EB only runs `collide::walk_move`, as the
  original. The route moved before the defaults' count (234EB had been
  counted as defaulted though always answered). All 17 engine_* tests
  pass without the stand-in - nothing relied on it.

## (2) The death screen: what it needs

Past turn 38 of the fall block the original isn't waiting for input: it
spins in XnGine's palette fade 12D8BD (12D909..12D911: `in al, 3DAh`
until the retrace bit 8 comes and goes) called from the death's ending
2FA97, because the harness answers every IN with the same value. 2FA97
(an Engine default) then fades out, clears the VGA page A0000h (in this
flat layout the game's own code - as crime.rs's and gen_frame's VGA
clears, it has to be a stubbed call on both sides) and the screen, sets
the palette (4FF2E), opens the file at 1709FBh (6D13E), waits for the
mouse's release, plays it through C1500 (the video player - the video
round's), clears again, and sets [195D48] = 10000. Driving the block on
needs: an IN hook that toggles 3DAh's bit 3, 12D8BD and 2FA97 ported,
the A0000h clears made calls, and C1500.

## (3) Entering a building, (4) save and load: not attempted

- The town scene (23, 0) shows no door from its start, and scene.py has
  no start inside a building. Entering needs the player placed before a
  door face (a building model's face whose texture archive is 4Ah, door
  path building::door -> keep::front_door 87281, already ported) and a
  click on it: either the face found from the model's geometry
  (modeltest.rs's layout: planes, faces, vertices) or the pick planted on
  both sides.
- Save/load needs the options screen, the save screen's typing (ported:
  textfield.rs) and the DOS model's files on both sides.

## Harness (debugging aids; vectors unchanged)

gen_turns: TURN_FULL=N (all of memory at global turn N), TURN_PEEK=A,L
(bytes after each turn), TURN_TRACE=A (registers at each entry),
TURN_CALLS=A,.. (each call's EAX/EDX and its EAX back, by BIOS tick),
TURN_WATCH=A,L (writes; unicorn's translations flushed - a hook added
after a translation isn't called by it), TURN_BLOCKWATCH=A (its byte
checked after every basic block: catches the writes in the DPMI arena
TURN_WATCH doesn't), TURN_N (every block's length). tests/turns.rs:
TURN_FULL (by the file's turn index), TURN_PEEK.

## Mutants

234EB's route (engine.rs), against turns and engine_move: 4, 3 caught
(the third argument as the move, the route dropped, the stand-in put
back). Missed: the answer when walk_move faults (`unwrap_or(0)` ->
`0x10`) - no case faults inside 234EB. **Equivalent** (audit-8): walk_move
gives None only at a latched fault or a bound stop, and from there the
run is stopped as at a fault (machine.rs `bound_stop`: the guard gives
None, later writes are undone), so `Engine::turn` returns None with the
state as it was at the fault whatever the answer.

## Checks

- quick.sh: turns and all 17 engine_* tests ok (turns.txt: the eleventh
  block appended, 93 lines; the first 597 lines unchanged).
- gen_turns' new block byte-identical with LEAKCHECK=1.
- After merging master (defaults-4/-5, the video player): quick.sh turns
  (regenerated byte-identical, all 11 blocks) and all 18 engine_* tests
  (engine_movie new) ok.
- LEAKCHECK=1 test_all.sh on turns, engine_move, engine_routes: 0 failed.
- cargo clippy --release --all-targets: clean.
