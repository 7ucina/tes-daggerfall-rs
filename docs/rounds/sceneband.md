# The scene band: the HUD's face drawn from an unfilled buffer

Task: find why every scene frame (harness/scene.py, the turns blocks and
the view vectors, original and port alike) has a band of garbage across
rows ~45..110, fix the scene set-up on both sides, and bring the vectors
back to parity.

## Cause

Not the renderer. The 3D view draws those rows correctly; the HUD then
covers them.

- Watching single screen bytes through frame 0: row 60's first pixels are
  written `dc dc dc ...` by the wall's per-texture routine (pool slot 1,
  through the lit textured drawer 156A94), which is right, and only later
  become `01 dc dc 1c ...`. The later writer is XnGine's unrolled copy run
  14501C, from 144FB4, called from 5CE17 (icons.c, the HUD) at 5CF92.
- That call is 5CE17's face: 144FB4(17h - w/2, B0h - h/2, w, h, [195B78] +
  0Ch), the picture at [195B78]. Its header read width 9028h, height
  100h, x FFFFB803h: 256 rows, at a 9028h source stride, of whatever
  follows the buffer, over the middle of the view.
- [195B78] is an 800h-byte buffer the game's init (4ED36, init.c line 5Fh)
  allocates and never fills. The only writer is the paper doll 58E15
  (char.c line 63h: the face picked from the race's CIF copied in). In a
  real start the doll runs from the info screen 4F3F6, which 50220 calls
  (and 4579D, the starting equipment). scene.py stubbed 4F3F6 ("CHR") and
  `Engine::scene_at` mirrored that with `skip_info`, so the face was never
  loaded and 5CE17 copied heap junk every frame.
- routing.md's sampling had pinned the arena drawer 15AD1E2 as "the
  writer" because it sampled only band bytes the drawer changed; the
  copy's later writes to the same bytes were missed. The earlier guesses
  (unloaded textures, span drawers fed bad pointers, patched strides) were
  wrong: the textures, shade tables and span lists were all sane.

## Fix

- harness/scene.py: 4F3F6 runs for real (no stub). Its doll loads the
  face; the info screen it draws is drawn over by the first frame.
- src/engine.rs: `skip_info` removed; `Engine::scene_at` runs 4F3F6 as
  every other Engine session does (charsheet::info_screen).

Frame 0 of Privateer's Hold now shows the plain dungeon walls and the
character's face in the HUD's corner.

## Vectors

Every generator that builds the scene was regenerated. Eleven changed:
scene, view, viewparts, viewobj, xnworld, water, arrowfly, townmap,
bankview, automap and turns (726 of turns' 962 lines). sky, skyminute and
typing came out identical: they don't digest the rows the face covered.

All of those tests pass on the port with no port change beyond dropping
`skip_info`. All 15 turns blocks keep their full counts. No port
divergence was hiding under the band: the 3D view rows it covered match
on both sides, now that they are compared.

## Checks

- Tests: the 14 scene tests and all 25 `engine_*` tests pass, before and
  after merging master.
- LEAKCHECK: the 10 scene test binaries pass under it (0 failed). The
  scene, viewparts, viewobj, bankview, water and view generators are
  byte-identical with it on (FULL=1).
- Clippy: clean.
- Mutation: no new port code. The only change is the removed
  `skip_info`, and the turns and view vectors catch its return: with
  4F3F6 skipped, the face goes missing again.

## The shopkeeper (not done)

With the band gone, wholeframe-16's in-store click grid (12 turns left, 8
steps, a 144-point grid run as real turns) still picks only the store's
interior model (kind 2Bh); no person is picked and no talk starts. So the
band was not what stopped the pick. That needs its own round, starting
from wholeframe-16.md's notes on 12A608.
