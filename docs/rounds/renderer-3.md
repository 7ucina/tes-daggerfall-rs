# Renderer round 3: the polygon pass, clipper and queue sort

## Ported (src/poly.rs)

- **1403AF**, one model's polygon loop (`polygons`): the per-vertex done
  flags cleared by 140A28's unrolled byte stores (a `ret` patched in at
  140A28 + 6n, the 88h put back after; past 400h vertices the run ends at
  the fixed ret 142228), then per polygon the backface test, 1404FA, the
  depth gradient (an idiv whose #DE gives 0), 158420 and, when spans were
  made, the surface at [CEA64] (+0 polygon, +4 object, +18h.. first
  vertex in view space, +40h the texture record from 135D00, +3Ch the
  first drawer from 12A009 by the record's +10h). 135D00 is a hook
  (`PolyHooks::picture`); the drawers belong to rendertex.rs.
- **1404FA** (`vertices`): each vertex not yet done this model through
  13749E (`transform`; 137514 is `transform_t`) into CEAC0.., its outcode
  into D4AC2, and when inside its projection into D1AC0. Returns EBX (BL
  the outcodes' AND, BH their OR).
- **158420's projecting branch** (`polygon`, BH not 0): the ring copy,
  the clipper, the projection (1/z as (100h<<32)/z unsigned), the
  >= 1Ch vertex reject, the walker through 159294 or 1592FC by ring.
- **The clipper 158678** (`clip`): one pass of 1587D4 (`pass`) per plane
  the polygon crosses - near 10h, far 20h, x=-z 1, y=z 4, x=z 2, y=-z 8 -
  each new vertex made by that plane's routine (`intersect`: 158A90..,
  158864/1588F0 among them), rings 158EA0/1590A0 swapped per pass; the
  flags word 158210 (AND low, OR high) re-tested after each.
- **15810E / 15811C**, the queue sort (`sort`, `quick`), and **12A7D0**,
  the queue walk (`queue`; 140284 is a hook, `PolyHooks::object`).

All register-level, the patched immediates as memory at their addresses.

## Harness fix (harness/emu.py)

`_scan_divisions` only hooked divisions inside functions.tsv's listed
functions. Ghidra missed some code - the clipper's plane routines
158864/1588F0, the matrix helpers 1376FB..137804, renderer pieces - and
an unhooked #DE stalls unicorn (the original's divide-error handler
gives EAX=EDX=0). The scan now also covers the gaps between listed
functions (70 more sites); a stray "div" decoded from data in a gap only
acts if execution reaches that exact address. The cache key changed with
it (`gaps`), so other generators' division caches rebuild once.

## Cases (harness/gen_poly.py, tests/vectors/poly.txt)

Synthetic models and rings on the xninit session (the real span reset
12A4F0, the init's projection immediates and drawer table on the first
line). 1800 cases: 1200 random, 400 aimed (clip-plane edges: vertices on
near/far and on x=±z, y=±z exactly; behind-camera vertices; degenerate
polygons of one vertex repeated; sort ties and runs of equal keys;
faults at the top of memory; idiv overflow gradients; 3FFh/400h/401h
vertex counts for the patched ret), and 200 in a second aimed block
for the mutants below (stale 40h/80h outcodes, BH 80h, vertex offsets
with a high half, queue-on values other than 0/1). Outcomes: sort 173,
queue 203, model ok:0 834 / ok:1 6 / fault 40 / hang 10, clip ok:0 291
/ ok:1 211 / fault 25 / hang 7 (model ok:1 is the picture hook's carry
- surfaces are made in most ok:0 lines too); hang lines (the span insert's endless lists) are
checked result-only. Digests: heads, surfaces, vertex arrays, rings,
clip globals, patched immediates, walker, scratch, top of memory, the
queue and 140A28's store run.

## Mutations

86 mutants over src/poly.rs: 80 caught. The 6 missed are unobservable:

- `udiv64`'s overflow test `>` -> `>=`: the dividend is always
  100h<<32, so a quotient of exactly FFFFFFFFh can't happen.
- Plane 1's flag clear FEh -> FFh, plane 8's F0h -> F8h: a pass's new
  vertices lie exactly on its plane (strict compare), kept ones inside
  it, so the plane's own bit is never set in the flags it rebuilds.
- `top` 7FFFFFFFh -> 7FFFFFFEh: the row is a logical >>8, at most FFFFFFh.
- the carry `old < pool` -> `!=`: the pool only grows.
- the sort's `hi > lo` -> `>=`: hi == lo swaps an entry with itself.

The second aimed block was added for the 7 reachable misses of the first
sweep (the 7Fh masks in the clipper's AND/OR tests, BH's high bit, the
88h put back at 140A28, the picture id's high half, the queue-on test);
all 7 are caught now.

## Kept bugs

- 15811C doesn't save ESI round its first recursion: the second starts
  from where the inner call left it, so the queue can come out unsorted
  (and recursion can run away - bounded at `SORT_DEPTH`, a result-only
  `bound_stop`).
- 140A28's cleared run ends at a ret patched at 6n, so a vertex count
  over 400h leaves the rest uncleared; 0 vertices clears none.
- The backface test's `jge` takes the exact (unwrapped) sign of the last
  add, not of the full wrapped sum.
- The picture id (`mov ax, [esi+2]`) keeps EAX's high half from the
  vertex offset, so an offset >= 10000h changes the file number.

## Not done

- **src/objpass.rs**: 140284 (the object pass: 140910's S-buffer
  occlusion test, the heading matrix 137000 times the view matrix,
  14037A, 140790, the lights 140606, 1406D6) is transliterated but NOT in
  lib.rs, not compiled and not tested. Init values its generator needs:
  14030A=4189374, 1406DD=66666666, 1406E2=147AE147, 14072A=36C1846C,
  14072F=2D82D82; CEA30=A0, CEA34=4D, CEA38=C8, CEA40=B4; clip rect
  142940.. 0,0,140h,C8h; 142930=140h, 142934=C8h; the sine/cosine tables
  150200/150A00 are static in the image.

## What remains for a whole frame

- the drawers (renderer-tex round) behind the surfaces' +3Ch;
- 140284 verified and wired into render.rs's 12A7D0 hook (via
  `PolyHooks::object`), and 135D00 behind `PolyHooks::picture`;
- 12A814, the second queue (flats);
- sky and water;
- then the real scene's frame against the original's.
