# Model cache round: XnGine's model preparation 13FE15, and 155200's ties

## Ported: 13FE15 (src/xnmodel.rs)

The cache itself (85163/85407/852A6/eviction/14518) was already ported
(scene-2). What stayed a hook was XnGine's preparation of each loaded
model, `ModelHooks::prepare`. It is now ported bit-exact:

- **13FE15**: an old model (version below "v2.6") of 400h vertices or
  more exits; otherwise its point numbers are scaled to offsets (x3). Then
  the four helpers run, each plane's +0Ch is shifted left 4, a plane of
  more than 18h points exits, and every point is checked to be a vertex
  (offset % 12 == 0, offset / 12 < count, signed).
- **13FF0E / 13FF65**: the textured planes' (word +2 >= 100h) texture
  axes, per animation frame (+10h/+14h; once without frames). They go
  through the scratch at 120288..1202B0, which is memory, as in the
  original. Divisions use the game's handler (0 on a zero divisor or an
  overflow), and the two zero-length early returns are kept.
- **140790**: each plane's distance at +14h and its axes' address at +1Ch.
  These reuse point fields; the normals read here are the file's,
  because 14081C runs after.
- **1407DE**: the radius at +0Ch, using 14BC34 (collide::isqrt, now
  pub(crate)) with the loop counter as the stale ECX.
- **14081C / 140845**: the normals: the cross product 14BD09, then
  14BDF7 (collide::unit), then shifted right by 10h - 8.
- **The exits**: 13FEEB and 13FEC3 (the second also calls 152BA8) run
  the shut-downs through `PrepHooks::shutdown`, then the DOS message
  (int 21h AH=9, `PrepHooks::dos_print`), then exit 0.
- **Order**: reads and writes interleave component by component, as the
  original's do, so a fault mid-vector leaves the same earlier stores.
  A count of 0 walks round the 32 bits (loop/dec-jne), as the original
  does, until it faults.

`ModelHooks` is now `ArchiveHooks + PrepHooks` (blanket impl), and
`model::node_new` runs the port.

**gen_model.py / tests/model.rs** no longer stub 13FE15. They stub its
exits instead (C addr, M msg, X code), and model.txt is regenerated.
The shut-downs are Python stubs, because the native record stubs log out
of order with the int 21h lines.

**Engine wiring**: `Defaults::answer` runs 85163 through
`model::lookup`, so townblock's models are real cache entries read from
ARCH3D.BSA and prepared. Before this it answered 0. The Engine's init
already opens ARCH3D.BSA and builds the pool (gameinit / setups::model_pool).
`Defaults` implements `PrepHooks`: shut-downs answer as any routine, and
the DOS message is kept in `errors`.

## gen_xnmodel.py / tests/xnmodel.rs (1500 cases)

The session is booted with ARCH3D.BSA open. Each case reads a real
record (13260) into a cleared buffer at 700000h; 1 case in 10 places it
so the record ends just under the top of memory. Some cases then alter
the record:

- v2.7 marked v2.5 (the scale path), with or without 400h vertices;
- a plane of 18h/19h/20h points;
- points that aren't vertices;
- a repeated point (13FF65's two zero lengths);
- animation frames with a table past the record (1-3 frames, or FFFFFFFFh);
- planes switched between textured and untextured;
- huge coordinates (the divisions' overflow);
- random bytes (faults).

1 case in 5 picks one of the 142 old records (8 v2.5, 134 v2.6).

The digests are the buffer area, the scratch and the call log (C/M/X).
Cases whose original runs out of budget (a zero count walked round the
32 bits) are drawn again, so the port's walk to the fault in those cases
is untested.

Results: 1145 ok, 282 exits (62 through 13FEEB, 220 through 13FEC3), 73
faults. All pass.

Resetting between cases:
- The archive's reads are DOS's (host) writes, which dos.Snapshot
  doesn't track, so both buffer zones are cleared every case on both
  sides.
- A misparsed model can write anywhere. The generator puts back every
  page a case wrote outside the snapshot's ranges (a write hook over the
  gaps), and the test restores all of memory.
- The vectors are byte-identical with and without LEAKCHECK=1, and the
  test passes in both modes.

Mutants (xnmodel.rs): 47, of which 44 caught. The 3 missed are equivalent:
- **The point check unsigned**: it only differs for a vertex count of
  2^31 or more, and 1407DE would have to walk that many vertices first
  (it faults or runs out of budget before the check).
- **The radius compare unsigned**: 14BC34's result is at most 2^31-1 (it
  starts from the 2^30 bit).
- **isqrt's stale ECX as 0**: ECX only sets the start bit for a zero
  square, and the result is 0 either way.

model.rs's call to the port: caught.

## flatpoly ties (gen_flatpoly.py block 3)

renderer-5 left 155200's depth ties uncovered. A third block, COUNT / 10
cases on stream seed x 1000 + 2, runs each case twice:

1. A 'dense' case runs once. A code hook at 155200 notes the first span
   of each row that is weighed by depth, with ECX and EBX.
2. 3 of 4 of those spans get their depth set to tie: ECX, or ECX - (-edx)
   x gradient where the span starts left of the flat.
3. The case runs again (restored, prepared, its writes replayed plus the
   ties).

The first 1875 lines are unchanged.

Mutants: renderer-5's tie flips in 155200 (all six depth compares, `<`
vs `<=` / `>` vs `>=`): **6 of 6 caught**. The trial vectors before the
per-kind draw and the 'cover' layout caught 1, then 5: a flat inside a
span that starts left of it needs the wide spans of 'cover'. The block
also drops harness/smc.py (the SMC audit's correction). The vectors are
byte-identical with and without LEAKCHECK=1.

## What's left

- Cases where the original runs out of budget on a zero count (see above).
- CE808, a model's size, still answers 100h in the Engine.
- The scene generator's frames still don't load models through the cache.
- The Engine's new game starts in a dungeon; the dungeon builders don't
  ask 85163, so models load only where townblock asks. Its tests pass
  unchanged.
- harness/gen_modeltest.py's docstring still says the cache is unported.
  I left it alone, because editing it would change its regen key.
