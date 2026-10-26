# Pictures round: the scene's palette, XnGine's picture path, the model cache

## The scene's palette and camera (harness/scene.py)

- **Palette capture.** scene.py now hooks `out` (UC_HOOK_INSN): writes to
  3C8h set the DAC index, 3C9h feed R, G, B (6-bit) into `Scene.dac`;
  `Scene.png(path, pixels=None)` writes the screen (or any 320x200
  indices) through it. PNGs go to the scratchpad, never into git.
- **Where the palette comes from.** The game's palette lives at [1997F4];
  the intro (4FF2E -> 12D851, waits on vsync, `outsb` to the DAC) loads
  it, and the scene doesn't run the intro. The dungeon load sets only 32
  entries itself (CD33A); the haze entries 1..31 come out 0 and FFh is 0.
  HAZE.000 is a 16 KB bitmap, not a palette. With [1997F4] pushed to the
  DAC the frames render in their true colours.
- **Camera.** The player object at [195AA4]: headings at +1/+3/+5,
  position at +7/+0Bh/+0Fh; [195A98]+3 holds the view heading. Rendering
  at yaw 0/512/1024/1536 shows a campfire at 512, so the position is
  plausible (Privateer's Hold's start).
- **The first frame doesn't draw the 3D view.** Frame 1025B writes only
  rows 140..199 of the screen [143550] (the HUD, background fill
  12A9DC). Rows 0..139 are never written: the surface builder 155508 runs
  0 times while 391 spans are inserted and 6 polygons drawn (viewport 200
  rows). scene.txt's screen digests are therefore mostly stale pixels
  above the HUD. Likely cause: the game-mode view set-up the new-game
  screens (3A3CE) do isn't run. **The renderer rounds must not take
  scene.txt's screen digests as a rendered view until this is fixed.**
- For the renderer: 15C274 builds each picture's span drawer by copying
  code (the 1A2h template at 15C300, below): that's the surface's code
  pointer the textured-drawer port needs.

## XnGine's picture path (src/picture.rs, gen_picture.py, tests/picture.rs)

Ported bit-exact from the disassembly:

| routine | what | port |
|---|---|---|
| 135D00 | fetch a record's picture (frame by argument, or by the clock) | `fetch` |
| 135DE4 | a record's header (saves EBX as the frame argument) | `header` |
| 135E39 | drop every picture (texture.rs) | `texture::reset` |
| 135E90 | clear the frame cache | `texture::clear_uses` |
| 135EAB | read TEXTURE.nnn whole into the heap, fix up records, scan, drawers | `load` |
| 135FCF | see-through scan (flag 100h) | `scan` |
| 136282 / 1362CF | decode a frame into the atlas / place it in a band | `frame` / `frame_place` |
| 1363D9 | the frame cache lookup | `cached` |
| 13641D | decode a first frame into the scratch buffer | `decode_scratch` |
| 15C200 / 15C260 / 15C2F0 | the drawer pool: init, free, reset | `pool_init` / `pool_free` / `pool_reset` |
| 15C274 / 15C2DC | build a drawer (patch the template, copy 1A2h) / repoint it | `pixcomp::compile` / `drawer_patch` |

15C274 was ported in this round as well as in the pixel-compiler round
(pixcomp.rs, merged first, with fault checks in the patch and copy); at
the merge picture.rs dropped its copy and calls `pixcomp::compile`,
reading 15C274's carry (pool full) as the count reaching 300h. The
picture vectors pass through it unchanged.

Kept bugs are listed in the module doc (the cache keyed on the frame
argument, the `repne scasb` last-column miss, wrapping counts, the
NUL-less path copy, the template patched in place). One more found by
the low-memory digest: when the open fails, C0CB0 pops EAX before C0E8C
stores it at CDE2F, so CDE2F gets what 135EAB left in EAX - the slot's
upper half, AH the 16-bit quotient slot / 100, AL the name's NUL - not
DOS's error code.

**Vectors** (tests/vectors/picture.txt, `picture:$G:1:400` in
regen_check.sh): 820 lines - 400 random cases plus 8 aimed blocks (drawer
pool nearly full, atlas filling, tiny heaps, bands with no cache entries,
clock edges, one record's frames in turn, the files with pictures wider
than 100h, slots of four or five digits). Outcomes: 570 ok, 97 fault, 105 bound, 48 exit.
Each case compares the op results, the calls (fatal box, shutdowns), 9 digests
(globals 132F58..135C02, heap, frames, pool, template, scratch, pool
globals, arena, the low megabyte), the open DOS handles and the arena top.

**Bounds.** A height/count of 0 or an overshooting run walks memory
until the width wraps to 0 exactly; the port stops at `LOOP_LIMIT`
(10000h) visits of the scan's row loop and the decoders' pair loops,
through Machine's one per-run counter - which texture.rs's heap walks
(WALK_LIMIT) share. The generator counts the same sites (13600D, 1362A1,
136434 against LOOP_LIMIT; 136184, 1361C5, 136405 against WALK_LIMIT) in
one counter, so a load's heap walks count on both sides.

**Generator fix this round:** a runaway decoder writes far above the DPMI
arena's top, where `leakcheck.fresh` doesn't restore; the next case's
runaway then read those bytes (case 785 decoded 8 literal bytes the
port, booting fresh per case, saw as zeros). gen_picture now zeroes
memory from the arena top to MEM_TOP per case. Other generators with
bound lines over runaway writes may want the same.

**Mutations** (tools/mutate.py src/picture.rs picture): 75 mutants in the
first sweep, 15 missed; after the low-MB and handle digests and aimed
blocks 5-7, the re-sweep of those 15 (+3 on the CDE2F value):
11 caught, 7 missed. Aimed block 8 (slots of four or five digits) was
added for the hundreds digit and the CDE2F value. The 7 misses:
- `skip & 0xFFFF` -> `& 0xFF` (135FCF): differs only for pictures wider
  than 100h whose scan gets past a row without a zero; block 7 loads
  the 7 shipped wide pictures and still misses it (not checked further:
  presumably each has a zero in its first row).
- frame count `as i16 > 1` -> unsigned: no shipped record has a count
  over 7FFFh (the most is 21).
- the atlas end `dst >= end` -> `>`: a band starting exactly at the
  atlas's end needs the atlas filled to the byte; not reached.
- the path copy without its NUL -> with: the path buffer past the name
  is never anything but 0 here, so the kept bug can't show.
- `code != 0` -> `!= 1` before drawer_patch: differs only for a code of
  0 or 1; no case reaches the patch with either (a drawer code is a pool
  address, or 0 for a record that never got one).
- LOOP_LIMIT +-1 (two sites): moves the stop by one pair; in the bound
  cases that pair is, as far as checked, a (0, 0) pair read from zero
  memory, which writes nothing.

## The model cache (85xxx; analysed, not ported)

- **850EF** init: a jmem pool at 1A944C (69E9E); [1A942C] = its size;
  [1A9430] = the node table 1A5C2C (root's +0Ch = 50000).
- **85141** frees the pool (69F39).
- **85163** lookup: a binary search tree, nodes at 1A5C2C, 200h x 14h:
  +0 left, +4 right, +8 last-use tick ([1959AC]), +0Ch id, +10h data.
  Hit: tick refreshed, data returned; miss: 852A6 loads.
- **85407** free node: searches the table for an unused node; when none:
  1. **85612**, the first eviction pass: an age threshold starting at
     C8h, halved each round while [1A942C] <= 32000h, each round walking
     the tree recursively (85714) and releasing the nodes older than it;
  2. then **85666**, the second pass: inc [1A949D], release every node's
     data (8600F, 6A0D4 back to [1A942C]), zero the root's links, fill
     1A5C40.. (27ECh bytes) through A0040;
  3. then the fatal box 176C6B.
- **852A6** load: ARCH3D record id & 1FFFFh through the archive
  (12FCE / 13131), pool alloc 69F8A - on failure evict and retry
  (depending on [1A949D]), else fatal 176C29; read 13260 (sprintf'd error
  + fatal on failure); [1A942C] -= the size rounded even.
- After the load: **13FE15** prepares the model (version 362E3276
  checked, vertices scaled x3, then 13FF0E, 140790, 1407DE, 14081C);
  then `rand()` (9DC25) is saved, `srand(data+0Ch)` (9DC49), **14518**
  runs on the data, and `srand(saved)` restores the stream - so model
  preparation never perturbs the game's random stream, but 14518's own
  draws depend on the model.

## What remains

- The model cache port (above), with 13FE15's helpers and 14518.
- The scene's 3D view: run (or port) the game-mode view set-up so frame
  1025B draws rows 0..139; then scene.txt's screen digests become a
  real target. The port also can't build the scene itself yet (4FDB8 /
  4ED36 unported); the picture path is one piece of 4ED36's loads.
- The drawers' code (the 1A2h template's instructions) is copied, not
  ported: the textured span drawer round interprets or ports it.
