# Collision 2: XnGine's model tests, the Engine's walls

XnGine's tests of a model under colstuff.c's collision layer, the
collision round's open items, and collisions in the Engine.
`src/modeltest.rs`, `harness/gen_modeltest.py`, `tests/modeltest.rs`.

## Map

| routine | what |
|---|---|
| 14A300 | a segment against a model: the model's sphere (14C904), mode 2 stops there; the segment turned into model space (137000/137514); each plane's sphere (14C7E5) merges its face list (mode 1 stops at the first); each face: the plane met (14C2AD), the point inside (15CB00), a hit record (the point and normal turned back, 13749E) |
| 14AA92 | a sphere set against a model: each sphere against the model's sphere (14CA44; mode 2 stops at the first); the set turned into model space (15D2EC transpose, 15D170 product); planes as 14A300; each face against each sphere (14C711, then 15CB00 or the edges 15CE7E) |
| 14B1C7/14B1E0 | a creature's box (135DE4's record, scaled) against a segment: a bounding sphere (14BD94's length), the vertical plane facing the segment (14C2AD), the box's band (14CAEA) |

All are register-for-register: every global they keep (14A100..14A1F0,
14A68F.., 14AF0C.., 14B453, 14BB3C.., 13719F.., 15C500.., 15CC2E,
15CED6, 15D1E9..) is written where the original writes it, and the
tests digest them.

`CollideHooks::segment/sphere/body` now default to these (body's 135DE4
through `call`). `tests/collide.rs`'s hooks still answer from the lines'
queues.

## Kept

- 14AA92 with mode 1 returns into its caller's stack (two pops too
  many). No caller passes mode 1, so the port gives None there.
- 14B1C7's only caller (22526) passes scale 0. The box has no size, so
  14CAEA's band test always fails: in the game a creature's box is never
  met. The generator also tests nonzero scales.
- Plane face lists are merged as if sorted high to low. Unsorted or
  repeated lists keep or drop faces by that order, and aim 2 tests this.
- 15CB00 compares its edge counter as a signed byte. A face of 80h+
  vertices reads the edge table past its end, and aim 2 tests this.
- 15CE7E with a vertex count of 0 loops about 2^32 times. The generator
  keeps counts at 1 or more.

## Vectors (2,640 lines)

The models are synthetic, but they use the converted format. The port
can't build ARCH3D's models yet (the model cache 85407/13FE15 is
unported), so each line carries its model's bytes as hex. The model
kinds are boxes, prisms, fans of planar polygons and degenerate faces
(collinear, repeated or one-point vertices, a zero normal), with random
or axis-aligned headings.

- seg: 253 hits, 730 misses, 326 quick answers (mode 2 and mode 1's
  first plane), 46 faults.
- sph: 268 hits, 379 misses, 103 quick answers, 29 faults.
- body: 82 hits, 347 misses, 77 quick answers.
- Aim 1 (its own stream): exact contacts. Headings are multiples of 200h
  and coordinates sit on 100h steps. The aims are segments through a
  vertex or an edge's middle, segments along an edge, segments in a
  face's plane, vertical segments (14C2AD's second case), zero-length
  segments, and spheres touching a face at their radius ±1/2.
- Aim 2 (its own stream): faults and odd lists. [147954] sits against
  the top of memory (the hit record straddles it). A plane list or the
  model sits there too. Other cases: 10h-vertex faces, unsorted and
  repeated face lists, a model with no planes, positions near ±7FFF0000h.
- Aim 3 (its own stream, 240 lines appended after the first sweep's
  misses; the first 2,400 lines are byte-identical):
  - faces whose normals are only 1..8 long, met by short segments
    (14C2AD's near-parallel test |d| < 8)
  - segments exactly the model's radius from its position (14C904's
    answer exactly 0)
  - box segments starting on the box's plane (14C2AD's fraction 0)
  - four = 18h/19h with scaled boxes

## Collision round's open items

- The 9 mutants that weren't applied were rewritten with enough
  preceding lines to be unique, one per occurrence (30), and re-swept.
  23 were caught. The 7 misses were the loops over a 2Bh list's or a
  38h object's entries (`<` → `<=`) and 22174's `or_flag(m, 8)`.
  gen_collide's aim block 4 (its own stream, 120 lines appended after
  block 3) gives every 2Bh/38h object a model in the entry past its
  count, and that catches 4 more. Still missed:
  - 21B04's (missile) two entry loops. A missile reaches a 2Bh/38h
    object's past-count entry only while its move is open (flag 4, no
    wall yet), and the aims don't hit that.
  - 22174's 12h branch `or_flag(m, 8)`, which is unreachable (see
    collision.md).
- 14C021's quotient at exactly 7FFFFFFFh: gen_collide's aim block 3 (its
  own stream, 30 lines appended; the first 2,200 lines are
  byte-identical, and the file is now 2,350 lines) sets a
  cell's three levels so that the lower triangle's quotient is
  FFh·e1 + FEh·e2 for chosen e1, e2. The targets are 7FFFFFFFh,
  7FFFFFFEh, ±80000000h, -7FFFFFFFh and -80000001h. Both idiv64 bound
  mutants (`<=`→`<`, `>=`→`>`) are now caught.

## The Engine

engine.rs's 234EB arm now runs `collide::walk_move` with `Defaults` as
the `CollideHooks`, so XnGine's model tests come from this round. One
stand-in is left. In a dungeon the models' references (+47h) stay 0
until the model cache is ported, so nothing is in reach. 234EB reads
that as nowhere to stand and refuses the move (10h, [196B0C] = 0). Only
in that case does the old flat-floor stand-in move the object.

`tests/engine.rs` `walking_into_a_wall_stops`: a room model (a floor
30h below the start, four walls 100h away, inward normals) is given to
a kind-6 object in the player's cell. Holding forward for 600 turns,
the player walks 232 units (E8h) towards the wall 100h ahead and then
stays put. Their radius keeps them short of the wall.

For the merge: the Engine doesn't run XnGine's init (xninit.rs), so
[147954] is 0 and hit lists go to address 0. The test plants it. Once the
Engine runs xninit (R27?), that's handled.

## Mutants

modeltest.rs: 335 mutants. The first sweep caught 313; 3 didn't build
(`x as i32 < 0` parses as a generic) and were rewritten. Aim 3 then
caught 6 more. 16 remain, and none can be told apart:

- 15CB00's cross products `>> 16` → `>> 15`: only their signs are used
  (the callers test the sign of the answer).
- 15CB00/15CE7E answer 1, FFFFFFFFh or a negative high dword, so
  `>= 0` ↔ `> 0` and `< 0` ↔ `<= 0` at the callers (3) can't differ.
- 14BD94's ties (3) and its abs at 0: on a tie the kept component has
  the same value either way.
- 14C711's abs at 0, and 14C2AD's `(lo ^ lo+10h) >= 0` → `> 0` (never 0).
- 14CAEA's dx, dz `-` → `+`: the box's centre offset (14A1C0/C8) is
  always 0 in x and z.
- 14B1E0's `& 0Fh` → `& 7`: the shift table at 14A249 repeats every 4
  entries (1, 0, 1Fh, 1).
- 14C904/14C7E5's `dot < 0` → `<= 0` (2): at dot 0 the answer is r² less
  the far end's distance², and that end already tested outside r. Both
  answers are negative.
- idiv's `q <= 7FFFFFFFh`: 14C904/14C7E5's quotient is at most dot ≤
  len. 14C2AD's would need num/d exactly 7FFFFFFFh, a 16.16 fraction
  of 32768, which is not aimed.

(fin-G, docs/rounds/fin-g.md: the survivors left open here are now caught.)
