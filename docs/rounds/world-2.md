# World leftovers (world-2): STATUS.md round 6

Round 6 listed monster.c 6243B/622EB, damage.c 3009A/30275, people.c
41455, camera.c 13AB6, sky.c, object.c, disease.c and mplace.c 2631D as
~4.7 KB reachable-unported. Checked one by one (`coverage.py --classes
-v`, raw references over the whole image, and the port's own uses),
most of it is not unported work.

## Ported here (src/worldbits.rs, routed in src/engineworld.rs)

- 26508 (mplace.c): the night's spawns, 2..5 (7D6AE) creatures of a kind
  drawn from the four at 17A028 by rand() & 3, each placed by 266C7.
  Called from 26476 (`turnmisc::night_events`) by address.
- 3503D (sky.c): the sky's four buffers (198500, 198504, 1970E0, 1970E4)
  freed (A0024, sky.c lines 170h..173h) when set and not freed, then
  marked 97979797h. Called only from init.c 4F5F3 (start-up round).
- 8D9B9 (object.c): the object pool at 195E18 freed through 69F39.
  Called only from 4F5F3.
- 69F39 (jmem.c): any pool's block freed once (A0024, jmem.c line 54h)
  and marked freed. (model.rs's `done` is the same routine on the model
  pool, kept.)
- 686DA (trade.c): haggling's offer settled: a positive offer over the
  player's gold (unsigned, [195BE0]+85h) is refused with box 1C6h and
  taken as 0; the offer stored at [195B0C] and the mode popped (7D12D).
  Called from 685EC (`turnmisc`) by address.

Tests: harness/gen_worldbits.py / tests/worldbits.rs, 1200 cases (all
five ops, a sixth aiming pointers at the top of memory so the pool and
offer paths fault). Stubbed and logged on both sides: 266C7, A0024,
3F09F.

## Not unported (the rest of the list)

- **Ported inline in their callers** (coverage counts them hooked or
  unreached because their doc comments don't open with the address):
  2631D (263D0's visit, `arrive::lights`), 62FBE (63003's marks,
  `creature::free_anim_slot`), 2FB8B / 8EB25 / 8ECEE (visits inside
  damage.rs / object.rs walks), 8E3A7 / 8E649 / 8E721 / 8E7AE / 8E8E9 /
  8EDB8 / 8EAA7 (object.rs's and enter.rs's walk visitors), 2FE02 /
  2FEBC (qacts.rs's visitors), 34F3F (`sky::minute`, wholeframe-6).
- **damage.c 3009A/30275:** ported by quests-2 (`qacts.rs`).
- **No reference anywhere in the image** (raw 4-byte values and E8/E9
  rel32, after the LE fixups): 2F62C (damage.c, 259), 41455 (people.c,
  541), 622EB (monster.c, 336; 6243B, 709, is called only from it),
  684E9 (trade.c's haggling screen, 259, the only setter of mode 0Dh).
  Dead code; not ported.
- **camera.c 13AB6:** the screenshot writer, called only from 13A52
  (the screenshot key), which is stubbed on both sides as hardware.
- Unreached by any reference: sky.c 35A64, damage.c 2FD75/2FDB0, object.c
  8E2CC, 8ED52, 8ED87.

## Engine

src/engineworld.rs routes 26508, 3503D, 8D9B9, 69F39 and 686DA from
`Defaults::answer`; the night's placed spawns 266C7 go to
`spawn::spawn_placed` through the frame's hooks, everything else back to
`Defaults::answer`. `engine_routes::world2_routines_run` checks each by
its effect (the night's creatures made in the object pool, the buffers
and pools freed and marked, the offer against the player's gold and the
mode popped).

## Mutation check

- src/worldbits.rs (test worldbits): 26 mutants, all caught.
- src/engineworld.rs (test engine_routes): 6 mutants, all caught (the
  skipped spawn needed the object-pool check).
