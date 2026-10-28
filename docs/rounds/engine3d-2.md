# Engine 3D round 2: outdoors and towns, the view's state, xnworld

## What the Engine draws exactly now

**Outdoors and in towns, pixel-exact, and in XnGine's whole state.**
tests/view.rs (harness/gen_view.py) now runs 42 cases:

- 12 at Z.CFG's start (Privateer's Hold, a dungeon);
- 8 outside Privateer's Hold (17, 179, 't');
- 6 outside (17, 0) and 6 outside (5, 3);
- 10 in a town with its buildings (23, 0).

Each case compares the 320x200 screen and also a digest of XnGine's data
and code C0000..160000 after the frame: the queues, the lights, the
surfaces, the patched immediates. The DOS model's last read length at
C0BA8 is taken as 0. Odd cases show the markers ([1A5C25]). All 42 match.

Eight outdoor cases (yaw about 5C0h..6FFh) give an all-black screen on both
sides; their state digests still differ from case to case.

## Why the ground was black: three Engine defaults

None of the three was a port bug: each was a routine reached by address
that the Engine's defaults answered.

- **C3FCB** (the heights' bit 7: which of a cell's two triangles).
  enter.rs's 88732 levels a location's ground, then calls C3FCB. The
  default skipped it, so 239 height bytes lost bit 7.
- **14B45B** (the ground's height under a point, collide::height).
  87878 puts XnGine's eye height [C23C8] from it; the default answered 0.
  The engine3d notes called C28DC "stale fractal scratch" and listed
  14A105 as set-up differences: both were 14B45B's own writes.
- **15C2F0** (the pixel routines' pool emptied: [15C158] = 0, at the end
  of texture::reset 135E39). The dungeon's set-up left 13h there, so
  every later routine went to another slot. The screen was the same; the
  surfaces' +44h and the pool were not. Found by the state digest.

All three now go through `view::route` to their ports.

## New ports

- **34EC1** (outdoors, in 82DF6) is now `view::sun`: while the sun's
  count [19857C] is set, a kind-8 light along the camera's place plus the
  sun's offset [1985C8].. made a unit vector (collide::unit, 14BDF7), x
  and z negated.
- The scene sessions here have a sun count of 0. Only viewparts's `sun`
  cases run it.

## New vectors

- **gen_xnworld / tests/xnworld**: 120 cases, all exact, on the outdoor
  session. Each case runs:
  - the camera set C2FF5;
  - the scroll C2E05 (some cases);
  - a second set (some cases);
  - the quarter tiles C3A60.

  The four maps, the scratch and C2300..C2A00 are compared. The places
  are random, plus these aimed ones:
  - scrolled inside the world's edge cells past a mark (the edge
    refusals);
  - a corner past both marks (two loads in one pass);
  - exactly on [C28AB]/[C28AF];
  - a second set at the cell just past the cell-table window;
  - the 200 highest-seeded fractal cells of WOODS.WLD.
- **gen_viewparts / tests/viewparts**: 700 cases, all exact, of:
  - the sphere test 15CF18;
  - a light 136AD8;
  - 1401D4 (a model into the object queue);
  - 154D00 (a flat into the flats queue);
  - the noise C5280;
  - the arcsine 1371D5;
  - the headings C7F14/C7F98;
  - CE808;
  - the sun 34EC1.

  The counts run at and about their limits. In half the cases the view
  matrix is the identity (diagonal 2^20), so positions sit exactly on the
  planes and sides. The test keeps one session and puts its memory back
  per case (4 s).

## Mutants

**xnworld.rs: 53 mutants, 48 caught, 4 missed, 1 not applied (a
duplicate pattern).**

- The noise clamp at FFh is unreachable: the highest seed in WOODS.WLD is
  EEh, and mean + noise is at most EEh + 3.
- `k != 2Eh` in C3D14 (steep cells keep kind 2Eh) needs a steep kind-2Eh
  cell. None appears in the vectors' cells (data-dependent).
- The far-x edge test at the last column, and `LOADED |= bit` against
  `LOADED = bit`, are aimed at by kinds 1 and 3. These were the last
  sweep's results before those kinds were tightened; the tightened
  vectors have not been re-swept.

**view.rs: 66 mutants (with viewparts), 42 caught, 23 missed, 1 did not
build.**

- **Equivalent or unreachable here:**
  - side()'s `if d >= 0 { neg }`: d is only compared after `d + r <= 0`,
    and r is never negative.
  - The FAR test `d >= FAR` against `>`: the first test already refused
    any depth over FAR.
  - arcsine's upper clamp 10000000h against 0FFFFFFFh: both give the same
    nearest angle.
  - half_angle's `>` against `>=`: needs |v| rounded exactly |c|.
- **Not reached by any vector:** object kinds the scenes don't hold, or
  hold only one way (no generator yet). These need an 830C7 generator
  over synthetic objects of every kind, with its callees answered alike
  on both sides:
  - kind 2's 0C8h picture;
  - kind 6/20h's own-record headings (+3, +5);
  - kind 35h's flags 4000h and its frame for pictures 4 and up;
  - the town block flats' +0Eh word and its light;
  - creatures (kind 12h);
  - a world-level object with flags bit 1;
  - the 200h hide flag;
  - kind 9's +2Fh clear;
  - the climate table byte;
  - AREA 2.
- **Missed by the sun's zero-count test:** with count 0, light() returns
  at once (`count <= 0`), so the early return is equivalent.
- **Later (fin-E):** gen_viewobj's random and aimed cases, among them the
  whole objects pass under other areas, climate bytes and world flags,
  now catch every "not reached" item above. See docs/rounds/fin-E.md.

## Not done

- **Water** 12F79C (the water surface's own span pass) and **door
  animation** 99A37 are still by address. 99A37 does nothing while no
  door moves.
- **830C7's rarer kinds' callees** still go by address:
  - 73B3E/73ADF
  - 85DE4
  - C013B
  - 5C6A2
  - 7E1A7, 7E246, 7D6EA
  - 86149
- **Set-up** still differs outside XnGine's state: the start's messages
  (7CBA1), 1A4CA0's table, the encounter table 25BDD and the sound
  structures. None of these reaches the view.

## Commits

- 9da0c77: route C3FCB and 14B45B; outdoor/town gen_view blocks;
  gen_xnworld.
- 2d04e42: the state digest; 15C2F0; aimed gen_xnworld.
- e64b647: the sun 34EC1; gen_viewparts.
- 0663270: merge of master (GENS line by merge_gens.py).
