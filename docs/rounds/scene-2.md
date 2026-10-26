# Scene round 2: the scene's real frame, the model cache

## What the scene's frame was missing

Nothing main does between init and its loop: the scene's frame does
draw the 3D view. Main's steps after 3A3CE (the sound start 4AB2F,
[195C40]/[18DC0C]/[12AA04]/[18DC24] flags, 12A254(8), CE8C4) don't touch
the view. 4AB2F faults in SOS (A61A7) without a sound driver, so it stays
unrun. (The pictures round's "155508 is never called" looked at the wrong
routine: the view is drawn through drawers 15C274 copies into the DPMI
arena.)

(Superseded: the SMC audit, docs/rounds/smc.md, showed the hook below was
the artifact and the plain frame 6b8a2245 the original's; smc.py is gone.)

What was wrong was the **emulator**. XnGine patches its own code while it
draws (loop bounds, drawer immediates, the per-texture drawers it copies
into the arena). Unicorn maps guest memory from a host buffer and
doesn't notice those writes, so a patched instruction could run with
its old bytes. `harness/smc.py` drops the translation covering any
written byte in XnGine's object (C0000..170000) or the arena
(1000000..2000000). The checks:

| run of frame 0                         | screen   |
|----------------------------------------|----------|
| plain (old scene.txt)                  | 6b8a2245 |
| SMC-safe (drop translation on write)   | f5371181 |
| arena code single-stepped + SMC-safe   | f5371181 |

The arena code is stepped one instruction per `emu_start`, so no stale
translation can run there. Dropping translations on write is therefore
exact. `Scene` installs it after the set-up. `SMC=1` installs it in any
`Emu`.

The cost is a Python callback per write: a frame goes from ~2.5 s to
~15–17 s.

## The new scene.txt (gen_scene.py, SMC-safe)

```
frame 0 | screen 6b8a2245 -> f5371181 | dgroup 2e319831 (same) | arena 7e5f94c6 -> f506836a
frame 1 | screen 0ef03b3f -> 0f3d751f | dgroup a69c85b0 (same) | arena 0dd03e0e -> 1a06ca4e
frames 2, 3: as frame 1's screen and arena; dgroup unchanged
```

Only the pixels and the arena (drawer code, screen buffers) changed. The
game's data group is identical, so the stale code never reached game
state.

- **Cost:** 4 frames in 65 s and 75 s, including the ~5 s set-up.
- **Determinism:** two processes gave byte-identical output.

The PNG with the true palette ([1997F4] to the DAC) shows the HUD, the
compass and the 3D view of Privateer's Hold.

**Still unexplained:** a screen-space band at rows ~45–90 persists even
SMC-safe and single-stepped. It is drawn by generated drawer code in the
arena (count 0 at the snapshot). Likely cause: state the session lacks.
It is not an emulator artifact, because stepping gives the same pixels.

**The other generators under SMC=1:** texheap, spans, xninit, restscreen,
hudscreen, glyphs, invscreen, screen, picture and poly regenerate
identical. sprite was identical over the 1597 of its 2000 lines it
reached before the 3000 s timeout. **render and rendertex differ** (this
is for the renderer rounds):

- render: 13 of its first 1816 lines differ, from case 1801 on.
- rendertex: 524 of its first 1125 lines differ. Case 0 is "ok" plainly
  but "hang" SMC-safe (out of its 5M budget), with different screen and
  code digests. The drawer patches its own code (155800..157400).

To check case 0 I single-stepped it, flushing every translation after
each write to code. That run had not finished after 40 min (millions of
instructions), which points to the long loop being real, not something
the hook causes. One limit remains: a patch inside the block being
executed takes effect only at the block's end under the hook, but at
once when stepped. Until a stepped run finishes, render.txt and
rendertex.txt may hold stale-code behaviour. scratch/rtx0.py (not
committed) runs case 0 plain, SMC-safe or stepped.

## The model cache (src/model.rs, tests/model.rs, harness/gen_model.py)

objlib.c's cache of ARCH3D.BSA models is ported bit-exact:

- 850EF init, 85141 free;
- 85163 lookup, 8523E (kind/number/variant to an id);
- 85407 node allocation: free-node scan, then the age pass, then the full
  eviction, then the "BNODE" box;
- 852A6 load (its two retry paths, the read-error sprintf);
- 85612/85714/8579F, the age pass and BST removal (a two-children node
  takes its successor's model);
- 85666, the full eviction;
- 8600F/85EF8, world objects letting go of a released model (kinds 6,
  20h, 2Bh, 38h);
- 14518/145CD/1FFF1/CE45E, the plane textures remapped for climate and
  area kind. These run between `rand()` save and `srand` restore. Kept
  bug: the "restore" seeds with rand's output.

13FE15 (XnGine's preparation) is the hook `ModelHooks::prepare`.

The kept bugs are listed in the module docs:

- the age pass reads dwords 0 and 4 as the root's parent ("Invalid tree
  data" when they're equal and set);
- a failed load leaves the id in the node;
- 145CD's 4Ah case multiplies with the quotient's high half.

`object::pool_release_boxed` lets a hooked caller see 6A0D4's bad-pointer
box. `pool_release` itself is unchanged.

**gen_model.py:** 300 cases on one booted object session (ARCH3D.BSA open,
pools 3000h..300000h). They cover:

- lookups, 8523E, tick steps, world objects referencing loaded models,
  direct age/full passes, and 85141;
- 6% "big" cases with 560–620 lookups that exhaust the 200h nodes.

Ends: 85 exit (fatal boxes) and 33 fault (use after 85141); the rest
run to the end. An earlier seed also produced a hang: a link written into
a node the full eviction cleared closes a loop. The port bounds that
(`count_bound`), and the test maps it to "hang", but the shipped vectors
don't include one.

**Mutants:** 65 (`python3 -I tools/mutate.py src/model.rs model -f LIST`):
59 caught, 6 missed. All 6 are equivalent:

- lookup's tick write on a new node: 85407 has just written the same
  tick;
- srand(data+0Ch) vs another seed: 14518 draws nothing, and the restore
  overwrites the seed;
- FREE's even rounding: no ARCH3D record has an odd size (10251
  records);
- 85666's id test: no node holds data with id 0;
- the dungeon swap table 17995C maps each of its five words (77h, 78h,
  7Ah, 7Bh, 7Ch) to itself, so both its count and its result are
  invisible.

Two more batches of cases were added to catch mutants: big cases in a
shuffled order with the pool just short, and 85141 run twice.
