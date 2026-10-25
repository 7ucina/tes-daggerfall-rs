# Renderer round 1: XnGine's 3D pipeline probe and the span back end

## Pipeline map (as far as the probe went)

The view is drawn from the frame's camera step (10B11, frame.rs
`camera`), which today calls these by address:

| step | routine | what it is |
|---|---|---|
| 1 | 135E90 | per-frame reset (no callees) |
| 2 | 12A4F0 | **S-buffer reset** - span/surface/vertex pools, sentinel, row heads (ported) |
| 3 | 136AB4, 137000(h, p, roll, 136E00), 137725(136E00, 136E24) | view matrix from the three headings, then its derived form |
| 4 | 82DF6 (game) | the objects pass: cell walks 7E815/7EB0B (ported in sweep.rs), lights, and 136AD8 per visible object - queues it for the renderer (13F784.., 8 bytes each: key, object) |
| 5 | 13E600 | outdoors: the sky - 13E69C (154DA5: sky spans, drawer 155610) and 13EFD7 (polygons through 15B9A0) |
| 6 | **12A870(mode)** | the renderer proper (below) |
| 7 | 12F79C | the water's surface (its own span pass, F39F0 heads) |

12A870:
- 12A7D0: if [13F76C], sort the queued objects (15810E) and draw each
  with 140284: transform (137000/137514/137804), clip (14037A, 1403AF,
  140A28 - 6 KB), project, then each polygon through 140910 -> **15B9A0**
  (the edge walker: both edges stepped with the reciprocal tables
  147980/148980, one span per row) -> **158D04** (the span insert into the
  row's sorted list - the S-buffer's occlusion) with its surface from
  **155508** (picks the drawer by texture mode: 157620/157800/157B20/
  157E20 perspective-textured variants, 155820/155800 solid, ...);
- 12A98B: background fill between spans ([12B504]) unless mode bit 1;
- the span loop: rows [142944] .. 2 x [CEA34] - [142944], each span drawn
  by its surface's +3Ch drawer, [CEA58] after each (14D300 nothing,
  150040 set by 14D23C - not looked at);
- 12A814: if [154C48], the second queue (155415, 136BD8, sort, 154E20 per
  item - likely flats/billboards drawn after the S-buffer).

Self-modifying code throughout: 12A870 patches its loop bound/step and
six drawer immediates per row from 1218C0; the drawers and the edge
walker carry patched immediates (the reciprocal table's address, 186A0h
placeholders). Unicorn handles it, but a generator that restores memory
must flush translations (`e.uc.ctl_flush_tb()`) each case.

Other large XnGine routines found but not placed in the pipeline:
12F9E0 (13 KB, reached only by pointer), 14501C (10 KB, from 144FC8 /
12B3ED - 2D blits?), CB552 (7 KB, from the UI screens: 2D).

Limits seen: the span pool D7AC0..DB320 holds ~900 spans per frame
(overrunning it writes over the surfaces; the polygon pass presumably
checks).

## Cost and determinism

- Span back end (12A870) on a full 320x200 view, 600 solid spans:
  **54,571 instructions**; two runs from the same snapshot give identical
  screen and renderer state (deterministic given its inputs).
- Textured drawers (157620 etc.): ~6 instructions per pixel plus ~20 per
  8-pixel run -> ~0.6M instructions for a fully textured screen
  (estimate from the disassembly, not measured).
- The scene pass (transform/clip/edge walk/insert for a real area) isn't
  measured: it needs a real scene (blocker 1). Within the generators'
  50M budget a frame should fit.
- **XnGine's init runs in the harness** (new harness/xninit.py): main's
  boot step 4FDB8 completes on a booted session once CE918 (wait N ticks
  of [46C], which needs a timer interrupt) is stubbed and dos.py answers
  an lseek with a bad origin (AL 1Ch from XnGine's seek helper C0DE7) with
  DOS's error 1 instead of crashing. It fills every table the renderer
  reads (147980/148980 reciprocals, 149980 colour dwords, 1218C0 per-row,
  142950 row offsets, the screen base) and is deterministic across runs.
  The tests can't run it (a booted Machine stops at main): a renderer
  test needing these tables builds them from a vector or from the port.

## Plan (each phase: per-routine vectors on generated input, then the
frame-buffer digest of a real view against the original)

1. Done: the back end - reset, fill, span loop, solid and span-end
   drawers (src/render.rs, gen_render).
2. Textured drawers 157620/157800/157B20/157E20, the sky's 155610, the
   post-span 150040, with surfaces made by the real 155508 from generated
   polygons (so the surface layout comes from the original).
3. Polygon to spans: the edge walker 15B9A0 and the S-buffer insert
   158D04 (vectors: the row lists' digests after N polygons).
4. The object pass: queue sort 15810E, 140284 (transform, clip 1403AF /
   140A28, project), 12A7D0/12A814 for real; 136AD8/136AF0 queueing.
5. A real view: 10B11's chain on a real area - RegionWorld + xninit +
   the model/texture loaders (85163, 135D00/135E39) run for real - with the
   frame buffer digested against the original (the Arena method).
6. The rest of the view: sky 13E600, water 12F79C, terrain/outdoor
   blocks, the second queue's flats (154E20).

## Blockers / open

1. A real scene needs the area's models and textures actually loaded:
   today every generator stubs 85163 (model objects) and 135D00/135E39
   (textures). Phase 5 must run those loaders for real on top of
   RegionWorld and xninit.
2. Straddling stores: unicorn writes the bytes of a word/dword store
   below the top of memory before faulting on the rest (real hardware
   writes neither). render.rs stores byte by byte to match the reference;
   `Machine`'s w16/w32 are atomic. Worth one decision for the whole port
   (no other vector has hit it yet).
3. The tests can't run XnGine's init (no 4FDB8 port): renderer tests
   needing real tables must take them from vectors until it's ported or
   its tables are built by the port.

## Mutations (render.rs)

41 of 44 caught. The 3 misses are unobservable: the span-start argument
(EBX) only reaches unported drawers; reading a row head before the
drawer patches - a head address (F39F0 + 16 x row) can't fault on any
reachable path; stosb's return value after a fault is never used.
The aim block (own stream, 300 cases) caught the reset's planted globals
([CEA54], [147954], [136911] clamp, [136915]) and non-aligned shade
tables. faultcheck: render's 64 fault lines are compared.
