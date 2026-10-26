# Renderer round 2: polygon to spans, and straddling stores

## Ported (src/spans.rs)

- **Reciprocal tables** 147980/148980 (`reciprocals`): 0FFFFh/n and
  0FFFFFFFFh/n for n from 0 (as 1) to 3FEh, entry 3FFh 0 - matched
  against XnGine's init (4FDB8, harness/xninit.py) over all 1024 entries;
  gen_spans's first line carries their digests and the test checks its
  own against them, so the Rust tests don't need the init.
- **Edge walker 15B9A0** (`walk`): the left edge forward through the
  vertex-pointer list, the right edge backward, one span per row from
  bits 21 up of each edge's 16.16 x (vertices: +0 x in 1/32 pixel, +4
  row, +8 depth); the steps live in its own patched immediates (15B9C4,
  15BA68 list pointers; 15BA3C, 15BA42 x steps; 15BA48 depth step).
- **S-buffer insert 158D04** (`insert`): against each span of the row
  the new one overlaps, the nearer stays - the old trimmed at either end,
  the new one cut, or the old split round a nearer new one (two pool
  spans). Span: +0 next, +4 end x, +6 start x, +8 depth at its start,
  +0Ch surface; surface +5Ch its depth gradient, the new polygon's in
  [15B980]; new spans from [CEA60] (after the row heads - not [CEA70])
  with the surface at [CEA64].
- **158420 for projected vertices** (`polygon`, EBX's high byte 0): the
  record's vertices (offsets into D1AC0: x, row, depth) copied into the
  ring 158EA0, the topmost found (the last of equal rows), [15B984] the
  count, the walker run through the static lists at 159294 (each the
  ring's pointers three times round); EAX the pool's start before less
  after. The other branch (project and clip: 158678, and the lists at
  1592FC) is not ported.

All register-level transliterations: each label a state, each compare in
its signed or 16-bit form.

## Corrections to round 1's map

- 155508 is not the surface builder: it walks the second queue (flats)
  for a screen point through 135DE4.
- Surfaces are built in 1403AF's per-polygon loop (backface test, clip
  1404FA, depth gradient into +58h/+5Ch and [15B980], 158420, then the
  surface: +0 polygon, +40h texture record from 135D00, +3Ch the first
  drawer from the table at 12A009 indexed by the texture's +10h).
- 155610 is the textured surface's drawer pick (light from +44h plus the
  point lights at 136540 - [13690D] of them, 1Dh bytes each, distance via
  15F50C; picks 157620/157800/157B20/157E20, light at +10h, fog at +4Ch).

## Straddling stores (Machine)

Unicorn splits a word/dword store that crosses into the unmapped page:
the bytes below the top are written, then it faults (checked directly:
a dword at 1FFFFFEh leaves 11 22; a word at 1FFFFFFh its low byte). Real
hardware writes neither, but the vectors come from unicorn, so
`Machine::w16`/`w32` now do the same inside a guard (the bytes before the
fault are pre-fault state, not journalled); render.rs's private
byte-by-byte store is gone. HARNESS.md's fault convention says so.
quick.sh on render, text, cstring, rumour, talk: same and passing;
gen_spans's pool-at-the-top cases exercise it (span stores straddling).
The gate's full suite checks the rest.

## Cases (harness/gen_spans.py, tests/spans.rs)

On the xninit session, each case on the real reset 12A4F0:
- 1500 random cases, 1..6 polygons each (each with its own surface and
  gradient, so spans meet);
- aim block 1 (300, own stream): repeats, the span pool or a vertex
  against the top of memory (64 faults);
- aim block 2 (200, own stream): ties (coplanar polygons at one constant
  depth round a common centre, wound down the left side), edges over 100h
  rows tall, edge counts 40h and up;
- aim block 3 (200, own stream): whole polygons through 158420 with
  projected vertices, some past memory, some at negative rows.
Earlier lines stayed byte-identical as each block was added.

Generator note: emu.call zeroes EBP and ESI, so the walker and 158420 are
entered through fixed thunks that load them from data words - a thunk
whose code changed per call was run stale by unicorn's translation cache
(the first symptom: the walker's list pointers off by a polygon).

## Mutations (tools/mutate.py)

- walker + insert: 47 written, 41 caught; the 6 misses can't change
  behaviour: an old span's end equal to the new start, or the new end
  equal to an old start (the other path trims or advances by 0; two);
  EBX's high word is 0 after >> 21 (two); the split's a < ebp vs
  a <= ebp after the equal case; the split copy's fault check (its write
  is rolled back). Aim block 2 was needed for the edge-count test, the
  row count's low word and the five ties.
- 158420: 16 written, 15 caught; the miss is the fault check in its copy
  loop (bounded by the count; everything after a fault is rolled back).
  The top search's signed compare needed block 3's negative rows.
- Negative rows: a row above the heads takes the sentinel for its head;
  an insert there rewrites the sentinel's next and the row lists become
  cycles the original goes round for ever (7 of block 3's lines are
  `hang`). The insert stops after 100000h visits (a modelled stop,
  `bound_stop`; those lines compare the result only); the limit's value
  is unobservable by design.

## Next phase

Phase 2, the textured drawers, is a round of its own: the first-call
drawers from 12A009's table (12A700, 15BB8C, 12A740, 155920, 155D20,
156460, 156A80, 155F60, 1566B4, 156E60, 157240) set a surface up and draw
16-pixel runs with a perspective divide per run (div by the span's
depth), a texture-coordinate routine called through the surface's +14h,
doubled pixel pairs and a dozen self-patched immediates; then 155610's
picks 157620/157800/157B20/157E20. Then 1403AF's polygon loop (backface,
the clipper 1404FA/14037A, the projecting branch of 158420 with 158678).
