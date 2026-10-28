# fin-G: movement, collision and the renderer's depth ties (audit-6 row G)

## Result

Of the 13 survivors on row G, 13 are now caught: 11 by the new aimed cases
and 2 confirmed caught by cases already in the vectors. None are left open,
equivalent or unreachable.

| Doc | Survivors | Now |
|---|---|---|
| movement.md:41 (walk.rs) | 9 | 9 caught (2 needed new aims) |
| collision-2.md:77/132 | 3 (21B04's two entry loops, 14C2AD's quotient at 7FFFFFFFh) | 3 caught, plus the matching lower bound |
| renderer-5.md:86 | 1 item (155200's depth ties: six compares) | 6 of 6 caught |

## Movement (gen_walk.py, tests/walk.rs)

movement-2's edge block (`frameb`, 160 frames) was still catching 7 of
the 9. Two mutants survived because the aim was one step off the edge:

- `roll > 5Fh` → `>= 5Fh`: movement-2 aimed roll 1 at 60h. That catches
  `> 60h` but not the tie, which needs roll 1 = 5Fh.
- `skill + 1Eh` → `+ 1Dh`: movement-2 aimed roll 2 at skill + 1Fh. That
  catches `+ 1Fh` but not this mutant, which needs roll 2 = skill + 1Eh.

**New block:** 40 `frameb` frames, appended after 824C1's block on their
own stream (seed × 1000 + 9), alternating two targets:

- `r1e`: roll 1 = 5Fh.
- `r2c`: kind 6, with roll 2 = skill + 1Eh.

Each frame is chosen the same way as movement-2's: search for a seed,
probe at 818A5/818BB, and keep the frame only if it lands on the edge.
All 40 landed. The vectors' first 6,490 lines are unchanged and the file
is now 6,530 lines.

**Mutation sweep:** I reran all 10 of the climbing, jump, swim and
splash mutants against `walk`. 8 were caught before the new block. With
the new block both of the other two are caught too: 10/10.

## Collision (gen_collide.py, gen_modeltest.py)

**21B04's entry loops** (`<` → `<=` over a 2Bh list and over a 38h
object's inline entries). gen_collide's aim block 4 already put a model
in the entry past each count. Its missile cases still missed, for three
reasons:
- a creature stood in the way (result 8), or the area-1 terrain ended
  the move;
- the things weren't in the blocks the dungeon walk visits;
- the visit never ran.

Aim block 5 fixes this: 40 missiles on stream seed × 1000 + 5, set up as
- a dungeon (area 3);
- every thing's parent the first cell block, and +15h = 0;
- no creatures listed;
- flag 4 set;
- every 14A300 answer 0, so flag 2 never gets set.

21B04 then walks each entry with the move open. Under the mutant, the
entry past the count shows up as an extra 14A300 call in the logged
calls. 2/2 caught. The first 2,350 lines are unchanged; the file is now
2,390 lines.

**14C2AD's quotient at idiv's edges** (modeltest.rs `idiv`: `q <=
7FFFFFFFh` → `<` and `q >= -80000000h` → `>`). collision-2 called this
"not aimed": the segment's fraction lies between 0 and 1, so the
quotient is normally at most 10000h. It can be reached, though, because
the differences wrap at 32 bits and only the high dwords are compared
for sign.

gen_modeltest's aim block 4 (24 cases on stream seed × 1000 + 4, with
headings 0) builds the following:
- **Face:** one face with normal (1, 0, −1). Shifted by 8 that is
  (100h, 0, −100h).
- **First vertex:** q = (q0, y, q2), with q0 − q2 = T, the quotient
  aimed at.
- **Segment:**
  - A sits at the model's position.
  - B sits at (B0, ·, B2)/100h from it, with B0 − B2 = 10000h. That makes
    d = 1000000h, so the divisor is 100h.
  - |B| < 2²⁷, so 13749E's `<< 4` keeps B whole.
  - B is searched so that q0 − B0 wraps and the two ends' signs differ.
- **Result:** num = 100h·T, so the quotient is exactly T.

The targets are 7FFFFFFFh, 7FFFFFFEh, 80000000h (overflow → 0),
−80000000h, −7FFFFFFFh and −80000001h (overflow). Both bound mutants are
caught against `modeltest` alone. The first 2,640 lines are unchanged;
the file is now 2,664 lines.

## The renderer's depth ties (flatpoly.rs 155200)

These were already fixed after renderer-5. The model-cache round
(docs/rounds/modelcache.md, "flatpoly ties") added gen_flatpoly's tie
block, which plants span depths equal to the flat's ECX read in a dry run.
renderer-5.md was never updated, so audit-6 still counted the ties as
open.

Swept again here: all six depth compares in `row` (`>` vs `>=` at
155259 and 15523E, `<=` vs `<` at 155259's clip, and the three `lt` as
`<=`) are caught, 6/6.

## Checks

All on 79343e3. Master hadn't moved, so the merge was already up to date.

- `tools/quick.sh walk collide modeltest flatpoly`: exit 0. Each
  generator is the same and each test passes.
- `TESTS=... LEAKCHECK=1 tools/test_all.sh`: 4 binaries, 0 failed, exit 0.
- `LEAKCHECK=1 FULL=1` regen of walk, collide and modeltest:
  byte-identical, exit 0.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
