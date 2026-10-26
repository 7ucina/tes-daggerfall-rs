# Whole turns part 6: clicks, a rest, a fed box; fatigue

Goal: teach the turns harness clicks and modal input, add blocks for a
building, a fight to the death, resting and save/load, route fatigue
72360, shrink the defaults.

## Result

- **tests/turns.rs: 8 blocks, 384 turns**, ratchet
  `[64, 64, 64, 32, 32, 32, 14, 0]`. The first 288 turns' vectors are
  byte-identical to before.
  - **Resting** (64 turns, outdoors at 17, 179): the rest key (action
    0Ch's binding), "until healed" clicked at (9Fh, 4Ah), then resting.
    **14 leading turns exact** (screen and DGROUP): the rest screen, the
    click, the state-3 screen with its hours. Turn 14 is the first hour
    passing: DGROUP differs in the seed and [195B84] only.
  - **Passing out, fed** (32 turns, Privateer's Hold): the character's
    fatigue at 5/64 and a minute's ticks due, so the first turn's minute
    exhausts it ("You awaken an hour later": passing out, not death -
    [195B14] is clear in the scene). The box (3F09F 42Fh) is shown and
    closed through fed frames. **31 of 32 turns exact; turn 0 differs in
    [195B84] only**, so the ratchet is 0.
  - Both stop on **26565**, the per-minute encounter roll (rand, 25BDD,
    the spawns 266C7/2675D): still a default. In the original the hour's
    minutes leave [195B84] (7DC28's 186A0h) at 0 and the seed moved on.
    Porting 26565 with its spawns is the next step for both blocks.
- **Not added**: entering a building, a fight to the death (the player
  killing a creature; the death screen), save and load. Each needs more
  than this round had: the door's screen point and the interior's load,
  a creature in reach, the save screen's typing.
- **Fatigue 72360 routed** (and the rest key 717EC). The journey wasn't
  the difference: the travel map's mode is 13h on both sides while time
  passes, so 72360 returns at once. engine_travel's scene character is
  the booted data's, every attribute 0: full fatigue (STR + END) x 64 is
  0, the journey rests it to 0 and the next moment exhausts it, and
  passing out recurses without end - as the original does (rest.rs's
  MAX_DEPTH bound). The test now gives the character attributes of 50.
- **Defaults hit** by turns.rs and every engine_* test: **76 -> 72**
  (ENGINE_DEFAULTS). Gone: 72360, 5A72F, 12B136, 34F3F. The new blocks
  reached 6CB53, 143914 and 7CA85 for the first time; all three now run.

## The harness (gen_turns.py, tests/turns.rs)

- A turn may carry the cursor: `turn N | keys buttons dx dy x,y | ...`
  (MOUSE +4/+6 written; the Engine's `Input::at`).
- A block may have its own script and pokes (functions of the session:
  the binding of the rest key, the player's block for the character).
  `character` gives attributes and maxima 50, fatigue full, health 40 of
  100 (the booted character's are 0).
- **`feed` blocks**: the frames shown inside a turn take Enter held on
  the even ones, nothing on the odd (a counter per block), on both sides:
  - gen_turns: CDD81 called from the message box's code (3E800..3FA00),
    each spin on a held key (its let-go hook), a held button's 12B136;
  - turns.rs: `Defaults::feed`, which the Engine calls at the same
    points (ModalHooks' CDD81, `let_go`, `mouse_read`).
- **12B136, the mouse driver's read**, the same on both sides
  (`Defaults::mouse_read`, gen_turns' stub): the turn's first read finds
  the buttons as the turn holds them; a later read in the same turn (a
  wait for a click's release, `while [12AC00]`) finds them let go. A
  first try let every read let go: the dungeon's swings changed from turn
  21, so it was taken back.
- Debugging aids: TURN_BLOCKS (generate only some blocks), TURN_BUDGET
  (a smaller budget; a hang prints EIP and the stack), TURN_VECTORS (the
  test on another file), TURN_MSGS (the Engine's messages per turn).

## Routed / ported

- Engine (`Defaults::answer`): 6CB53 (a file onto the heap, for real),
  143914 (screen::clear: the rest screen clears the view with it),
  7CA85 (screen::text_centred_in: the rest's hours), 12B136 (above),
  72360 (rest::tick_fatigue), 717EC (rest::start_rest), 5A72F
  (enginecast::tick: effect::tick_effects), 3F09F under a feed
  (msgbox::open_record; the frame's hooks log the id alone, so a kind not
  given is 1, as 3EC2A's - rest.c passes EDX 1 at its calls).
- **Ported: the sky's minute 34F3F** (sky::minute, with the orbit
  351B6): the view turned as the player looks (the pitch to 11 bits),
  the sun 1000 out on a 9C4h-minute orbit, the moon -1000 out on DACh,
  their phases [198580]/[198588] (day / 5A0h, the moon's from 1680h on).
  **gen_skyminute / tests/skyminute.rs: 600 cases, all exact** (minutes
  near each orbit's turn and the day's, past the top, the view turns and
  headings at their edges).

## Mutants

- sky.rs minute/orbit: 16, 15 caught. Missed: the angle's division
  unsigned instead of signed - equivalent (t < period <= DACh, so t << 11
  is under 2^31).
- The routes in engine.rs weren't swept; the turns blocks and
  engine_routes's `a_moment_tires` (72360) exercise them.

## Checks

- After merging master (the generator list resolved by merge_gens.py):
  quick.sh on turns, skyminute, engine_routes, engine_travel, engine,
  engine_modal, engine_move, engine_talk, engine_typing, sky, frame -
  turns and skyminute regenerate the same, all ok. The other engine_*
  tests, boxrun and frame also pass.
- LEAKCHECK: gen_skyminute and gen_turns byte-identical with it on; turns, skyminute,
  engine_routes and engine_travel under it: 0 failed.
- cargo clippy --release --all-targets: clean.
