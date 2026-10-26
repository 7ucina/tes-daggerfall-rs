# SMC audit: does unicorn run XnGine's self-modifying code right?

Scene round 2 found that render.txt, rendertex.txt and the scene's frame
change under `harness/smc.py`, a hook that dropped a translation whenever
code was written. It concluded that plain unicorn ran stale code. This
round checked that claim against exact single-stepping.

**Verdict: plain unicorn was right and the hook was wrong.** No port
code changes. scene.txt goes back to its plain digests.

## Micro-probes (guest code patching guest code)

| patch                                         | plain | hook  |
|-----------------------------------------------|-------|-------|
| store into the next instruction, same block   | right | stale |
| store into another, already translated block  | right | right |
| rep movsb / rep movsd / stosd / mov dword     | right | right |
| store to a page whose TLB entry predates the code | right | - |
| host write (`e.write`) to translated code     | stale | stale |

QEMU (x86 has precise SMC) drops a translation on a guest store, even
inside the running block: it restarts the store in a fresh block. The
hook removed the running block from inside a write hook. That defeated
the restart, so the rest of the block ran the old bytes. Neither mode
noticed a host write.

## Ground truth: harness/steprun.py

The tool runs a generator with every emu_start after the boot replaced
by one-instruction steps. Each written byte's translations are dropped
as it is written. A step that hits QEMU's restart (count=1 returns with
no progress) is rerun from a scratch copy.

Scene round 2's stepper (scratch/rtx0.py) never advanced past such a
store: it re-ran `mov [156774], eax` forever. That is the "40 min,
didn't finish" run.

| run                   | plain (committed) | hook               | stepped               |
|-----------------------|-------------------|--------------------|-----------------------|
| rendertex case 0      | ok, 220 insns     | hang (5M budget)   | ok, same trace & digests |
| rendertex.txt (4100)  | -                 | 524/1125 differ    | identical, 1.95M steps, 11396 restarts (FLUSH=1); identical again in the default mode |
| render.txt 1790..1885 | -                 | 13 differ from 1801 | identical             |
| scene frame 0         | 6b8a2245          | f5371181           | 6b8a2245 (23M steps, 8 min) |
| scene frame 1         | 0ef03b3f          | 0f3d751f           | 0ef03b3f              |

## What changed

- `harness/smc.py` and `SMC=1` are removed. scene.py no longer installs
  the hook.
- `Emu.write` drops the translations covering what it writes, via
  `Emu.dropped(a, n)`. leakcheck's direct `e.ram` writes, Snapshot's
  LEAKCHECK gap restore and fastcopy now call it. Host writes were the
  one real hazard.
- regen_check FULL (every generator, 141) ran with the host-write drop:
  every vector file reproduced. The drop changes no vectors, because the
  generators already flushed after their own host writes to code.
- tests/vectors/scene.txt regenerated: frames 0..3 are back to the plain
  digests. The data group is unchanged; only the screen and arena differ.
  No test reads scene.txt.
- The rule is in docs/HARNESS.md under "Self-modifying code".

**Cost.** One uc_ctl call per host write, ~4–9 µs on the loaded machine.
gen_bank (stub-heavy) took 44–46 s before and 36–61 s after: the
difference is within the load's noise. Without the hook, the scene's
frame is ~3 s again (it was ~17 s under smc.py). steprun runs about 50k
instructions/s.

**For the parallel rounds:** render.txt, rendertex.txt and the screens'
vectors do not change. Renderer part 5 and screens part 5 can keep
their files.

**Still open:** scene round 2's "screen band at rows ~45–90" was seen
under the hook. Look again with the plain frame.

## Renderer part 5's generators (after re-merging master)

gen_flatpoly.py and gen_poly.py's objpass session installed smc.py
themselves. Those installs are removed. Regenerated plainly, flatpoly.txt
and objpass.txt are byte-identical to the committed files. steprun
spot-check, cut off at 25 min: objpass's first 954 of 1021 lines and
flatpoly's first 440 of 1875 lines are identical to the vectors.
