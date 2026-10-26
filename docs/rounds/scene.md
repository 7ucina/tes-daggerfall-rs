# Scene round: a real scene in the harness, XnGine's texture heap

## A real scene (harness/scene.py, gen_scene.py)

`Scene(exe, game)` runs what main (10010) runs before its loop, with
XnGine and every loader real: the C runtime, Z.CFG (827C3), 9DC59, 5A661,
XnGine's init 4FDB8, 44D03, **the game's init 4ED36** (texture memory
136026 with [185208] KB, ARCH3D.BSA / MAPS.BSA / DAGGER.SND / MONSTER.BSA
opened, the model cache 850EF, the region tables, a new world, the
haze/water tables), then a new character's figures 50220 and the start
position 4F4B7 - Privateer's Hold (region 17, [1789FA] = 3, location
0B3h) loaded by 86794 with its blocks, models (85163) and textures
(135D00 -> 135EAB reading TEXTURE.nnn) for real. ~5 s.

Stand-ins (no interrupts, no screen): CE918 and 152B00 (timer waits;
152B00 is XnGine's timer/sound driver start-up, it spun forever), 68A1D
(the sound start-up) answers 1 (4ED36's "Unable to initialize the sound"
box otherwise), 4F3F6 (the character screen) stubbed. 9DC59 answers -1
under dos.py (main would call its exit helpers; the harness goes on).
The intro (4FF11 waits on the display; 4BA70, 3A325) and the new-game
screens 3A3CE aren't run: 50220 + 4F4B7 stand for what 3A3CE decides, as
src/engine.rs does.

Earlier attempt, for the record: building the session by hand
(RegionWorld-style + xninit) faulted in 136173 - the texture heap was
never set up, because 136026 is called only from 4ED36. Running 4ED36
itself is both simpler and faithful.

### One frame (main's loop body 1025B)

- **~23,011,000 instructions** (smallest budget that completes, binary
  search), **~2.5 s** under unicorn.
- **Deterministic**: two runs from one snapshot give the same screen
  (fnv 6b8a2245), and gen_scene.py regenerates byte-identical in two
  separate processes.
- The screen: 64,000 non-zero pixels, 255 distinct indices: the HUD bar,
  the compass, the message lines ("... You pass a stack of firewood"),
  and the 3D view band. Unverified: whether the camera's view is the
  intended one (the view band looks like close-up wall texture), and the
  palette: the harness doesn't capture VGA DAC writes (no port-I/O hook),
  so pictures made with ARENA2's PAL.PAL show wrong colours. The vector
  holds palette indices, so neither affects the digests.

### tests/vectors/scene.txt (the first whole-frame vector)

```
scene | tex 79a50655 heap 5f8205da | dgroup 36d60739 arena 112a1571 top 18b5000 | TMR SND 1 CHR
frame 0 | screen 6b8a2245 | dgroup 2e319831 arena 7e5f94c6
frame 1 | screen 0ef03b3f | dgroup a69c85b0 arena 0dd03e0e
frame 2 | screen 0ef03b3f | ...
frame 3 | screen 0ef03b3f | ...
```

Frame 0 differs from the rest (the first frame's messages/state); 1-3
are the same picture (no input). No test replays it: the port can't build
this session yet (4FDB8 and 4ED36 aren't ported). For the renderer
rounds: build the same state in the port (or load it from a dump of this
session) and match `screen` frame by frame.

## XnGine's texture heap (src/texture.rs, gen_texheap.py, tests/texheap.rs)

Ported from the disassembly (the routines pass arguments in registers
the decompile hides): 136026 init, 135E90 clear uses, 135E39 reset,
1363F8 recount, 136173 victim, 1361B8 alloc, 13622F free, 136145 evict,
1360EE alloc-or-evict, 1360CC release. Header layout and globals are in
the module doc.

Kept bugs:
- 136173 reads the use count at 133F6C + slot's byte offset / 4 (a
  different word from the one 135D00 counts).
- 136145's `stc` is followed by `clc`: never reports failure, so 1360EE's
  "out of texture memory" exit is unreachable from there.
- 13622F tests the next block's in-use word even when there is none
  (address 0Ch).
- 1361B8 splits when size > n+16h but carves n+2Ch: n+17h <= size < n+2Ch
  leaves a free block of negative size overlapping the next header (the
  list can go cyclic; the original's walks never end - the port's stop
  at WALK_LIMIT visits as a bound stop).

**Port bug found and fixed**: a carve smaller than a header (n+2Ch
wrapping small) lays the new header over the old one; the original
re-reads [b+8] and [r] after its writes, the port had read them once
before. Found by aim block 2 (case 1017), now in the original's order.

Cases: 800 random + aim block 1 (200, own stream: tiny heaps, requests at
the split's edges) + aim block 2 (200, own stream: use counts and 1362CF's
globals planted before 136026, use words at owned slots - 136173's wrong
word and the right one, high-byte-only values - and heaps too big for
malloc: the exit path, 29 lines). Outcomes: 173 fault lines (state
compared; faultcheck: 692 digests, compared), 15 hangs (result only; the
port bounded), 29 exits (code 0, the shutdowns' calls compared). ~12 s.

Mutations (tools/mutate.py, texheap), final code and vectors: 52 written
(44 + 8 more on the misses and the rewritten split, including reverting
to the read-once order and the shutdown list), 49 caught; 3 equivalent:
- reset not setting HEAD = heap: the head never moves (no routine
  here changes [1343E4]; a free never merges into the head);
- free's previous-block test skipping the head explicitly: the head reads
  as in use ([1343F0] bit 0, set by 136026 and 135E39, cleared by none);
- 1360EE's `n > free` as `>=`: at equality 136145's loop exits at once.

## What remains

- Port the rest of the picture path: 135D00/135DE4 (record fetch, the
  animation pick 136282 and 1362CF's frame allocator), 135EAB (the
  TEXTURE.nnn reader through C0C8C/C0DC4 and 135FCF/13641D's RLE and
  15C274/15C2DC's shading builders), so tests can build a scene's
  textures.
- XnGine's init 4FDB8 and the game's init 4ED36 in the port, so a test
  can build the scene session and replay scene.txt.
- The model cache (850EF, 85163) - loaded for real in the scene but not
  ported.
- Palette capture (a UC_HOOK_INSN for OUT 3C8h/3C9h) to judge frames
  visually.
