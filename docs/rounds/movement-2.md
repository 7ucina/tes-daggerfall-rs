# Movement round 2: the unaimed controller mutants, mouse steering

## The nine unaimed walk.rs controller mutants: all caught

gen_walk's fourth aimed block (`frameb`, its own stream seed*1000+4, 160
frames) aims each frame at one edge of 81425. A frame is drawn from its
own seed, run once dry with probes at the original's compares, and printed
when it lands on its edge (else its last attempt; every one lands):

| edge | probe | how it's reached |
|---|---|---|
| the slip roll > 5Fh | 818A5 (EAX) | the planted seed [1889F0]: the climbing rolls are the frame's first rand() draws, so a searched seed gives roll 1 = 60h |
| roll > skill | 818BB | roll 2 = the skill (32h) |
| skill + 1Eh (kind 6) | 818BB | roll 2 = skill + 1Fh |
| SLIPPED = 1 | (any slip) | the slips above |
| the boots' force (>> 1) | 81A19 | a jump with boots and FALL left nonzero |
| the swim-up limit (>) | 81AD6 | [196D60] - 400h = y, swimming, action 6 held |
| the weight (> FAh) | 81B45 | 4A3EC answering FAh while swimming |
| the jump's floor (<) | 81CA3 | the floor planted at y - 63h after the rise, and y moved |
| the splash (rand() < 100) | 81ECE | a seed whose first draw is 100 |

No earlier case planted a seed: every frame drew the same rolls. The
floor's edge also needed 234EB to move: the stub never moved anything, so
y after the rise was always y0 and the mutant (which puts y back to y0)
couldn't show. In `frameb` lines the stub moves the object to its target
(x, y, z from the move buffer) on both sides (tests/walk.rs: `through`).

## Mouse steering: ported and wired

- `walk::region` - 81343: the 3x3 steering region under the cursor (rows
  at [1A5B1C]/[1A5B1E], columns at [1A5B20]/[1A5B22], signed words) and
  each axis's corner.
- `walk::cursor` - 804C8: the region's cursor picture (the list at
  [1A5B18] walked `dir` records on), or nothing, or the arrow, by the mode
  flags; XnGine's 144FB4 draws it (a hook).
- `walk::arrow` - 8059B: the arrow (XnGine's 144E84 save, 144FB4 draw),
  the cursor kept at [1A5B14]/[1A5ACC], the mouse's motion read (12B47E)
  and dropped.
- `walk::click` - 80A72: a click in the view: the pick (13F4B, a hook here,
  filling `CLICK_BUF`) at the cursor (+6, +6 off mouse-look) or, for the
  key's click, at the view's centre ([CEA30]/[CEA34], the cursor moved
  there); a hit activates (74024, a hook), else a held spell is let go
  (5BCDE, a hook).
- `walk::set_regions` - 8036E: the region edges from the view's size and
  corner (intrface.c's init calls it).
- `WalkHooks::region`, `cursor` and `click` now default to these ports.
  The Engine drops its middle-region stand-in and calls `set_regions` at a
  new game, so the mouse steers.

Cases (each block on its own stream; the first 6040 lines byte-identical):
- `framec` (seed*1000+5, 200 frames): 81343/804C8/8059B/80A72 run for real
  in the original (their stubs pass through), XnGine's cursor and mouse
  calls and the pick, 74024 and 5BCDE stubbed and logged; the region edges
  with the cursor on and beside them, the cursor list, the arrow's modes,
  clicks with and without a hit or a held spell. These lines carry the
  cursor words [12AC04] as a last field (XnGine's, below DGROUP: no digest
  covers them).
- `framec` aimed (seed*1000+6, 80 frames): the cursor in the middle region
  with button 1 (steer's click), mouse-look on and off, [187CA8] at other
  values, the key's click.
- `regions` (seed*1000+7, 100 cases): 8036E on planted view sizes and
  corners (negative, 0..5, 320x200, the words' edges).

Mutations (`tools/mutate.py`, on the final vectors): see the commit.
Equivalent misses:
- 804C8's record count compared as a dword (`c == FFFFFFFFh`) instead of
  its low word: `dir` is always the region (0..8) - the frame calls the
  cursor before the keys' direction overrides it.
- 80A72's mouse-look test without [195E7F]: a kind-0 click in mouse-look
  with [195E7F] clear never happens - the frame's end needs [195E7F], and
  steer's middle-region click needs region 4, which in mouse-look only the
  keys' direction can give, and 80B58 never answers 4.
- `kind != 1` for `kind == 0`: the kind is 0 or 1.
- 8036E's corner read unsigned: only the low 16 bits of the sum are kept.

## Left

- The pick 13F4B, 74024 (activate) and 5BCDE (let go) stay hooks from the
  click: the Engine's defaults answer the pick with no hit.
- Collision (234EB, 2455D) - the collision round.
