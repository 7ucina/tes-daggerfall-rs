# Collision (colstuff.c)

The piece between the movement controller (77A23/77B9E/81425) and real
play: moving with collisions, line of sight, the floor under an object,
XnGine's ground height. `src/collide.rs`, `harness/gen_collide.py`,
`tests/collide.rs`.

## Map

Game code (colstuff.c, ported):

| routine | what | reads |
|---|---|---|
| 234EB | the walking mover's move (the player's) | the move record, the object pool about the mover, the collision state 196B0C..196D64 |
| 2257C | a creature's move with collisions (fall 23FA5, slide) | same, plus 195AB8 fall speed |
| 2294E | 234EB's step (climb up to 1Eh, slide along the wall) | |
| 2325A | broad phase: each model's sphere test; the list (max 80h, else the "no room" fatal box) | models at +47h (6/20h), 2Bh entry lists (+4Ch), 38h inline entries |
| 21B04/21D97/22174/23A6A | per-object visits: missile, floor, walls (doors opened via 99922), sight | the hit records XnGine returns |
| 231F5 | the objects about `o`: dungeon cells / town cells / the camera's walker ([195CD0]) | cells, walkers 8E4A8/8E5C4/8E357 |
| 219B8 | a missile's move | |
| 23C72 | line of sight between two objects | |
| 23D16, 23DE0/23EC2 | nearest creature; a creature at a spot | 190504 list, [195B14] |
| 234AE, 2455D | what stands under `o`; the floor under `o` over the whole world | |
| 8DEB4/8DFA1 (+8DD7E) | objlib place/shift, children carried | |

XnGine (ported here): 14B45B ground height (the cell's triangle at
14A100, plane at 14C021, rows at 14BB00; terrain map [C28BC], levels
C29B8), 14BDDD/14BDF7 unit vector, 14BC34 isqrt.

XnGine **not** ported (hooks): 14A300 segment vs model, 14AA92 sphere vs
model, 14B1C7 box vs segment; their callees 137000, 13749E, 137514,
14C2AD, 14C7E5, 14C904, 14C711, 14CA44, 15CB00, 15CE7E, 15D170, 15D2EC,
14B1E0 (model face/plane geometry). Cost: the game layer is cheap
(a cell walk plus one hook call per model in reach). The face tests
are where the real work is, and they're the next round.

## Ported

`collide::{walk_move, creature_move, missile, sight, under, floor_under,
nearest, creature_at, place, shift, height, plane_height, unit,
normalize}`. Geometry goes through `CollideHooks` (`segment`, `sphere`,
`body`, plus `call` for 99922 door opening and 50069 fatal-box text).
The moves return None when the game ended in the fatal box (exit 10)
or on a latched fault.

## Cases

2,200 (1,500 random, plus aim block 1: 400 on seed*1000+1, plus aim
block 2: 300 on seed*1000+2). Each case runs on a PoolWorld with real
8DCE3 objects; the hooks answer from per-address queues of hit records.
Aim block 2 adds:

- broad lists past 80h: a 38h object with 80h..90h entries, the sphere
  answering 0, and [1962AA] at 0 and 1. This gives 7 exits and several
  continues after the box.
- faults: a 2Bh list, a hit record or a parent past memory (30
  faults).
- terrain levels large enough to overflow 14C021's idiv.
- unit vectors aimed at 14BC34's first bit, plus the zero vector.
- a 12h mover bumping a shut door, so 99922 is asked.
- a floor face exactly at the kept floor, with [190BE4] at 0 and 1.

The first 1,900 lines are byte-identical to before.

## Mutants

162 in the first sweep. 137 were caught the first time. The aims then
caught 11 of the misses (broad > 80h, door opening ×4, equal floor,
isqrt start bit). 9 were not applied because their text appears more
than once.

The remaining misses can't be told apart:

- `ROWS+18h/20h` sub→add: 14B45B's v0 is always (0, ·, 0).
- 14BC34 `sf` `<`→`<=`: the result is 0 there, and ZF decides first.
- `borrow` `<`→`<=`: only differs for the zero vector, where 14BDF7's
  0<<16/len is still 0.
- 22174's 12h branch (`MOVER == o`, flag 8): it's unreachable from
  these entry points. 2325A lists only 6/20h/2Bh/38h objects, and
  22174 only visits the list.
- idiv64 `q <= i32::MAX`: this is the one real gap. It needs a quotient
  of exactly 7FFFFFFFh.

## For the Engine

In the Engine's `0x2_34EB` arm (engine.rs, the flat-floor stand-in),
use `collide::walk_move(m, &mut hooks, args[0], args[2]).unwrap_or(0)`.
walk.rs calls it as (cam, 0, MOVE, 1): EAX is the object and EBX the
move, and 234EB doesn't read EDX or ECX. The move record is walk.rs's
MOVE: x, y, z, a1, a2, a3, then the shape pointer at +18h and the
flags word at +1Ch. Outdoors, `collide::height(m, x, z)` is the
ground. `hooks` must implement `CollideHooks`:

- `call(0x99922, [door, 0])`: start the door opening.
- `call(0x50069, [msg])`: the fatal box's text.
- `segment`, `sphere` and `body`: XnGine's model tests. Until they're
  ported, returning FFFFFFFFh everywhere gives free movement with
  terrain-only floors outdoors. Don't return 0: the broad phase reads 0
  as "in reach" and lists the object.
