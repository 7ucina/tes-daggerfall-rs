# Movement round: walking, the frame's time step, the start marker

## Findings
- 77A23/77B9E (listed by the front end as walking) are the step bob
  ([195D70], the eye's drop) and the music picker (6974E with HMI names).
  Walking is intrface.c's 81425, which main's loop calls before the input.
- The frame's time step is 7E097 (XnGine's timer count x 724h / 256, at
  most 100, into [195AB0]; XnGine's clock [1343C0] moves on). Time passing
  per turn is time.rs's real_time (4AB52), already ported: a game minute
  per 90 BIOS ticks, so the Engine's clock moves once per 90 turns.
- 9A6D0 composed from the decompile was right, but the Engine's start was
  wrong: new game's dungeon start calls 9A6D0(kind 8), then 9A663(kind 6)
  and 9A6D0(kind 6) when there is one; the Engine answered 9A663 with 0.

## Ported (bit-exact, vectors against the original)
- src/motion.rs: 7E097 `frame_time`, 77A23 `step_bob`.
- src/objcode.rs: 9A6D0 `place_player`.
- src/walk.rs: 81EF4 `speed` with CAE00's nine direction handlers
  80727..80A22 (`steer`), 820AF `step`, 8227A `rise`, 80CF9 `gravity`,
  80EA4 `lean`, 80F2F `level`, 82376 `ride_sound`, 80B58 `key_direction`,
  812A0 `frame_keys`, 81096 `mouse_turn`, 81425 `frame`.
- Hooks: 234EB (moving with collisions, collision.c - 1407 bytes, 3D), the
  sounds, 80A72 (a click), 81343/804C8 (the screen's steering regions and
  cursor), 5DA1D, 82609, C7FD9 (XnGine), 824C1, and the already-ported
  64589/657B2/3D01C/7242F/4A3EC/2E914/7CBA1 (stubbed in gen_walk).

## Cases
- gen_motion: 3000 (tick, bob, place); XnGine's clock value in the line.
- gen_walk: 3000 random + 400 aimed (own stream) for the pieces, 1200
  controller frames (own stream, movement actions bound and pressed), 1200
  aimed controller frames (own stream: climbing, jumping, swimming, fall
  damage, names, mouse-look); each block leaves the earlier lines
  byte-identical.

## Mutations
- motion.rs 16/16, place_player 3/3.
- walk.rs pieces 64/69: 5 unobservable (equal values stored at the lean's
  and level's bounds, the turn scale's clamp at equality, the heading's
  sign extension under & 7FFh).
- walk.rs controller 78/92: 5 unobservable (see the commit), 9 reachable
  but not aimed: the climbing slip rolls (skill + 1Eh, roll > 5Fh, roll >
  skill, SLIPPED = 1), the boots' jump force, the swim-up limit's edge
  (196D60 - 400h), the swimming weight edge (FAh), the jump's floor edge
  (y - 63h), the splash's rand() < 100. Most need the RNG's draw aimed.

## Engine (src/engine.rs)
- 7E097, 77A23, 9A6D0, 9A663 and 81425 run the ported routines; each
  turn adds 8 to XnGine's timer count (about 140 Hz).
- Stand-ins (documented defaults): 234EB is a flat floor (x, z go through,
  the height stays, [196277] = 1). (81343's middle-region stand-in is gone:
  movement-2 ported the steering; see docs/rounds/movement-2.md.)
- A new game starts at (3590654, -25, 11189641): the original's x, z
  (harness/scene.py on the save-loop round's branch); its y there is -5 -
  the floor height 2455D (collision, not ported) is the difference.
- Held forward (action 0 bound), the player walks (253 units in 30 turns).

## Left
- 234EB itself (collision.c) and 2455D (the floor's height): the real
  collision, so walls stop the player and the height follows the floor.
- 81343/804C8 (mouse steering regions), 80A72's click path in the Engine.
- The 9 unaimed mutants above.

(fin-G, docs/rounds/fin-g.md: the survivors left open here are now caught.)
