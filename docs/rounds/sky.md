# Round: "the sky pass" 13E600 - it is the ground

## Correction: 13E600 draws the ground, not the sky

frame.rs's `camera` calls 13E600 outdoors after the location under the
player is found. The pass reads no sky art (no SKY*.DAT, no sky buffers).
It is XnGine's ground pass:

- the 32 x 32 cells around the camera;
- the height, tile and rotation maps at [C28BC]/[C28C0]/[C28C4];
- the 128 height levels [C29B8];
- the result: the cells' triangles and quads into the S-buffer, plus the
  tiles' flats (trees, rocks) into the flats queue.

So the module is **src/terrain.rs** and the generator
**harness/gen_terrain.py** (tests/terrain.rs, tests/vectors/terrain.txt).

Where the sky is drawn is still open: it is not 13E600. The outdoor
renderer call 12A870(2) is the next place to look.

## Ported (src/terrain.rs, `terrain::pass`)

All of 13E600's own routines are ported. The callees it shares come from
existing modules: 13758A is flats::rotate, 13749E is poly::transform,
158678 is poly::clip and 15B9A0 is spans::walk.

| Routine | What it does |
|---|---|
| 137657 | The view matrix applied to each scaled axis. |
| 13E744 | The texture steps; the axes rounded down 8 bits. |
| 13E84F | The height levels along y, written twice. |
| 13E8C8 | The grid's corners. |
| 13E69C | The tiles' flats, through 154DA5. |
| 13EFD7 | The cells' polygons (detail below). |
| 13E63C | The kind-8 lights into the light list. |

13E8C8 computes, per corner: x and y before the view's scale, the view
space position, the outcode with the height's bit 7, the projection and
the flag bytes.

13EFD7 covers:
- 13F3C1, the texture origins;
- the eight texture routines of 138538/138558;
- the planes 13EB21 and 13EC22;
- the projected paths 13ED23, 13EDCD and 13F2B7;
- the clipped paths 13EE77, 13EF27 and 13F1D5, through 1585C0.

The pass keeps its state in the immediates of its own instructions:
- the corner and row positions, their steps, and the row and grid ends;
- the drawers and texture files;
- 13E8C8's projection and 1585C0's projection, both patched by the
  view's set-up.

Those immediates are memory here, as they are in the original.

135D00 (the picture record) is the one hook, `TerrainHooks::picture`.
Only the first call's carry matters, the texture file's: it ends the pass
before the cells and the lights. The tiles' carries are ignored, as in
the original.

**Not wired into the Engine:** `Defaults` answers 13E600 with 0, as
before. The Engine doesn't run the span reset 12A4F0 or any of the 3D
back end, so [CEA64] and [CEA60] are 0 there. Running the pass alone
would write surfaces and spans over low memory. It belongs with the
renderer's wiring, 12A4F0 through 12A870, as one step.

## Self-modifying code

The pass patches immediates inside the block it is running. For example,
13E8FF..13E97A writes 13E98A.., which 13E984 reads further on in the same
block.

This round's first generator copied smc.py's approach (drop the written
translation, then restart). The audit has since shown smc.py was wrong
and plain unicorn follows guest writes. gen_terrain uses the plain
`e.call`. It has a `STEP=1` mode (one instruction per emu_start, the
translations flushed after each). That mode did not finish one case in
50 minutes: a pass is millions of instructions. So the check against it
was never run.

What the vectors rest on:
- the audit's finding that plain unicorn follows guest writes;
- the port, written from the disassembly with the immediates read back
  from memory, matching all 720 cases.

## Cases (gen_terrain.py, 600 + 120 aimed, ~110 s)

Setup:
- Booted session plus XnGine's init (the init line).
- 135D00 stubbed.
- Before the real span reset, each case fills:
  - the vertex arrays, surfaces and S-buffer;
  - the light list;
  - the grid tables, corners and lights;
  - the rings, the clipper's globals and the flats queue;
  - the edge globals and the top of memory;
  - the three 64 KB maps (heights: flat, hills, steep or noise).

Planted per case:
- camera, view rotation, levels (step and jitter);
- projection scales, near/far, texture scales;
- flats' kind and texture file;
- light count and kinds;
- flats count near the 200h cap.

The aimed block adds:
- faults: maps, surface pool, light list and flats queue at the top of
  memory;
- negative light counts;
- wild levels;
- the z-step rounding (see Mutants);
- the **lattice**: an identity view, scales 4000h, the camera on the
  cell grid and far on a multiple of 10000h. Here corners tie exactly
  on x = +-z, y = +-z, z = far and z = -12C00h.

Results:
- 720 lines: 663 ok, 35 ok:carry, 22 faults.
- The calls compared: count and fnv of the log.
- Digests: 15 regions plus the globals.
- LEAKCHECK=1: the generator is byte-identical and the test passes.

## Mutants

86 over src/terrain.rs (tools/mutate.py, test `terrain`), all caught but
two equivalent:

- **`top` starting at 7FFFFFFEh in 1585C0:** a projected row is shifted
  down 8 bits, so it can never be 7FFFFFFFh.
- **`udiv64(0x100, 1, z)` in 13E8C8:** it differs only when z divides
  2^40+1 (z = 257 or 4278255361).

The outcode's ties and the -12C00h cut-off were caught once the lattice
block was added. 13F3C1's z-step rounding (+400h) needed its own aim: the
texture scale 1000000h and matrix entries v << 12 with v 4 mod 8 (or one
off) put the step's low 11 bits at 400h.

## What's left

- The sky itself, which isn't here.
- Wiring the pass with the 3D back end (12A4F0, 137000, 137725, 12A870)
  into the Engine.
- 135D00, still a hook everywhere.
