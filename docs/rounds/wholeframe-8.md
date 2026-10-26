# Whole turns part 8: a fight, a fall to the death

Goal: three more tests/turns.rs blocks driven to full screen+DGROUP
parity - entering and leaving a building in town, a fight to the death,
save then load.

## Result

- **tests/turns.rs: 10 blocks, 486 turns, all exact** (screen and
  DGROUP), ratchet `[64, 64, 64, 32, 32, 32, 64, 32, 64, 38]` (the rest
  and pass-out blocks at full length from defaults-1's 8B3EA on master).
  The first 384 turns' vectors are byte-identical to before.
  - **A fight** (64 turns, Privateer's Hold): the character as
    `character` at 10 health, the camera and the player's object stood
    60h before the fourth random-monster marker (its +17h cleared: the
    sweep makes its creature at once, in front), the weapon readied
    ([1940D6] bit 40h - the right button then swings instead of the
    info click), swinging (the right button held, the mouse across and
    back). The creature - an archer - stands and is swung at; it never
    hurts the player (the original's own play: the player's health
    stays at 10 there too).
  - **A fall to the death** (38 turns, Privateer's Hold): the character
    at 2 health lifted 100h, walking: it falls 20 turns, the landing's
    damage kills (2E914 -> 2ECBE: the death sound, [195D7C] = 1000),
    the hurt flash and the screen shake, and the dying's countdown runs
    57 a turn to its end. Turn 38 would be the death/load screen 50E3F,
    which waits for input in a loop the harness doesn't feed - left out.
- **Not added: the building and save/load blocks.** The town scene
  (23, 0) shows no door from its start; entering needs a door face of a
  building model (texture arch 4Ah, building.rs `door`) under the
  cursor, i.e. the player placed and turned before one from the model's
  geometry - not attempted. Save/load needs the options screen, the
  save screen's typing and the DOS model's files on both sides - not
  attempted.

## Ported / routed (each a first difference the blocks showed)

- **XnGine's weapon hand** (src/xnhand.rs, routed in enginedraw.rs):
  CB473 the hand at rest (a record's rows through the light table [195B80]
  - 256-aligned, its page and the byte make the address - 0 not drawn;
  rows above the clip's top [142944] skipped from the source, the screen
  row then looked up at the negative difference, as the original does),
  CB381 a swing's frame (+0Ah to the first from +0Ch, each +4Ah to the
  next), CB39A a frame drawn (run-length rows: below 80h n+1 literal
  bytes, drawn when the run starts at or past the screen; 80h and up a
  repeated byte, drawn when past the screen and not 0; a negative row
  looked up at its negation, negated back). CB39A also draws the riding
  picture (frame.rs's call at 1129). Before, a readied weapon was
  undrawn in the Engine.
  **gen_xnhand / tests/xnhand.rs: 1200 cases, all exact** (656 ok
  draws, 320 frames picked, 224 faults: pictures and screens at the top
  of memory, the clip's negative row lookups).
- **99922** (attack::set_moving): a creature walking into a shut door
  starts it (collide.rs calls it by address) - answered 0, the door
  never joined the moving list [1AA604].
- **82609** (walk::climbable, new: texture word 0 or FBh..108h, signed)
  and **C7FD9** (attack::across): the wall-climb test in walk.rs - 82609
  answered 0 made every wall unclimbable ([1A5AE4] stamped each frame).
- **CE6D4** (xnvec::sine_times, new: a x [150200h + 4 angle], bits
  28..59 of the signed product): the screen shake's offset
  (frame::shake) after the fall's hurt flash - answered 0 the view
  stood still where the original's shook.

## Found, not fixed

- With the fight stood by the seventh marker (TURN_MARKER=6) the
  creature opens a door and walks off; at turn 27 the port's player
  lands from a fall and dies where the original's is still falling
  (FALL [195AB8] 25B48h): the port finds a floor the original doesn't -
  after the door moved. Not pursued (the fourth marker's fight is the
  block).

## Harness

- gen_turns: `objects(e, keep)` / `random_monsters(e)` walk the world;
  `fight`, `fall` (TURN_DY, hex, default 100) and their scripts;
  TURN_MARKER / TURN_DZ move the fight (debugging aids; the vectors use
  the defaults); TURN_DEBUG=EXPR prints an expression of the emulator
  after each turn (stderr).

## Mutants

- xnhand.rs: 27, first sweep 2 missed - the runs' screen compares (a
  literal drawn at or past the screen, `>=`; a repeat past it, `>`):
  never at the screen's very address. A stream of frames whose first row
  starts there (x 0, row 0) catches both on re-sweep: **27 of 27**.
- walk::climbable (82609): 4 of 4; xnvec::sine_times (CE6D4): 4 of 4
  (gen_xnhand checks both against the original: 82609 about its bounds,
  CE6D4 over the angles, past 7FFh included - the angle isn't masked).
- Engine routes: 99922 (2), 82609, C7FD9, CE6D4 (enginemove.rs) and
  CB473, CB381, CB39A (enginedraw.rs, 5): all caught by engine_routes
  and turns together. The fight block draws only the hand at rest, so
  new engine_routes tests (`a_door_starts_moving`,
  `walls_and_distances_answer`, `a_swing_frame_is_drawn`) cover the
  routes the blocks don't reach.

## Checks

- quick.sh after merging master (defaults-1, -2, -3): xnhand, turns
  (regenerated the same), engine_routes, engine, engine_move,
  engine_travel, engine_modal, engine_talk, engine_cast, engine_audio,
  view, frame, walk: all ok.
- LEAKCHECK: gen_xnhand and gen_turns (the new blocks 8, 9) byte-identical
  with it on; xnhand, turns and engine_routes under it: 0 failed.
- cargo clippy --release --all-targets: clean.
