# Renderer round: the "sky" drawers (they are the flats' drawers)

Follows docs/rounds/renderer-tex-3.md, which listed 155610 and the drawers
157620, 157800, 157B20, 157E20 as "the sky's family, not reached".

## Correction: these are the flats (billboard) drawers

Nothing in the span loop (13E600's two queues included) reaches them. The
flats queue (12A814 -> 154E20) stores 155610 in a flat's surface (+3Ch)
and inserts its polygon through 158360. Each span of the flat then goes
through 155200's `call [esi+3Ch]` (15527B), with its own register
convention: ESI the surface, EDI the destination less one, EBP the count,
EBX the start x, ECX the depth. So the port is a new module,
**src/flatdraw.rs**, entered through `flatdraw::span` (mirroring 15527B's call),
and not through `render::span`. The first span reaches 155610, which only
picks the drawer and returns, so that span draws nothing. That is kept.

## Ported (src/flatdraw.rs)

- **155610** (`setup`): +4Ch nonzero takes 157E20 (blend). Otherwise:
  - The shade starts at (+44h >> 8 & FF00h) + 186A0h.
  - It grows with the scene's lights: records at 136540, 1Dh bytes apart.
    The count is [13690D], capped at 32; a negative count is kept.
  - A kind-8 light adds +0Ch << 8 and repeats without advancing. The port
    gives up (bound_stop) after 2^20 repeats. That is past what the
    generator's 5M-instruction budget runs (a hang there). A real light
    needs at most 32K repeats; the aimed wraps need under 1K or over 4M.
  - Any other light kind adds `idiv(sqrt(d2) << 16 x +0Ch, d2)` when the
    squared distance d2 (`sar 8` per axis, truncated products) is under
    its +14h. sqrt is 15F50C's table square root. The divide runs under
    the game's divide-error handler, which gives 0.
  - Reaching [13691D] picks 157620; otherwise +10h gets the shade and the
    pick is 157800.
  - Past the fog start, (+58h >> 8) - [14CC10] > 0, the fog value is
    [14CC0C] - z x [14CC14]. From 157620 it picks 157800 with +10h the fog;
    from 157800 it picks 157B20 with +4Ch the fog.
- **The four drawers** share a prologue: the texel position and steps,
  from the depth's reciprocal at the table XnGine's init patches in.
  - Each draws 8 pixels per run, then the remainder through a template
    whose pixel n gets a patched `ret` (C3h, then 8Bh restored).
  - A texel of 0 is transparent.
  - What each writes: 157620 the texel; 157800 the shade entry; 157B20
    that entry through the fog table (ECX's low byte, left over from the
    previous pixel, is overwritten before it is read); 157E20 the blend entry (texel x 100h + the pixel under).
  - Self-modified run and pixel steps are written into the code and read
    back.
- Not modelled (bound_stop): a remainder offset that puts the `ret`
  inside a pixel's code. An offset past the template runs all 8 pixels,
  and the stray C3 lands in memory that is digested (XN covers it).

## Cases (harness/gen_flatdraw.py, tests/vectors/flatdraw.txt, 1650)

- The session is a booted one, plus the reciprocal table and the four
  `[ecx*4+imm]` sites pointed at it.
- 155610's `idiv` (155697) gets the divide handler if functions.tsv lacks
  it.
- Each case fills the surface page, screen area, top 128 KB, texture,
  shade, fog/blend table and lights from its seed. It then plants the
  surface fields, lights, count, limit and fog globals.
- Ops: `setup`, `draw` (a given drawer on one span), and `flat` (setup,
  then the picked drawer).
- Block 0 (1500 cases): 1401 ok, 41 faults (texture, tables or
  destination near the top of memory), 58 hangs (kind-8 lights of
  strength 0, negative light counts). Hang lines are compared on the
  result only.
- Block 1 (own stream, seed x 1000 + 1, 150 cases) aims at 155610's
  edges:
  - 32 or more lights with no kind 8 (the 32 cap);
  - kind-8 steps that wrap past 2^24 or go negative;
  - d2 = reach, or one off;
  - the limit at the exact shade the lights reach (a first run finds it);
  - the fog start at z (the z = 0 edge).
- The test compares 1567 lines (56 faults), with picks unlit 233, shaded
  388, fogged 45, blend 228.
- Each line carries digests of the screen area, top 128 KB, XnGine code
  147000..158100, the surface page and the lights.

## Mutants

60 mutants over src/flatdraw.rs (tools/mutate.py, test `flatdraw`), all caught
or equivalent:
- Sweep 1 caught 37 of 51 (one more needed `@@`). Block 1 then caught the
  32 cap, the kind-8 `<< 8`, `d2 < reach` against `<=`, and the
  limit-after-a-light `>=` against `>`.
- Equivalent (8):
  - `sqrt(0)`: the divide by d2 = 0 gives 0.
  - The prologue's three `sar` against `shr`: the bits that differ are
    the ones `mov bx/cx, ax` drops.
  - `off <= 8 x stride`: gives 8 either way.
  - `ecx > 1Fh`: a cap of 20h on 20h changes nothing.
  - A halved kind-8 step: the walk never advances, and an unlit pick
    stores no shade.
- Unobservable: the re-reads of the patched run and pixel steps, unless
  a span draws over the drawer's own code.
- 157B20's carried ECX low byte was dead and has been dropped.

## What's left of the sky

- **The sky pass 13E600 itself** is not ported.
- **154E20 / 158360**, the flats queue's path into 155200, belongs to the
  renderer part-4 round (poly/objpass). Once it is wired, 15527B's call
  goes to `flatdraw::span`.
