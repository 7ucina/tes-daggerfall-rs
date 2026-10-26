# Renderer round: the textured span drawers (src/rendertex.rs)

Phase 2 of docs/rounds/renderer.md: the drawers the span loop 12A870
calls through a surface's +3Ch, verified by calling each directly as the
loop does (EAX surface, ESI span, EDI destination - 1, EBP count, EBX x -
[12A931]) on a booted session with what XnGine's init leaves for them
(harness/gen_rendertex.py, tests/rendertex.rs).

## How the drawers are chosen

The polygon pass (140284, 1404CE) gives a new surface the drawer from the
table at 12A009 indexed by the texture record's +10h (the texture loader
sets 0 or 4): 12A700 (untextured), 15BB8C (textured) or, at +10h, 12A740.
These are set-up drawers: on the surface's first span they work out its
lighting through 15BC42/15BC9C (the lights touching it, via 158C0C/158C00
per light, then 158C18's routine for the count: 15BCE8 a constant shade
table stored at +14h (returns 4), 15BCF6/15BD78/15BE4D a light routine
generated for 1..3 lights (returns 8), 0 when the base light is past the
cap), and switch +3Ch to the drawer for the rest:

| set-up | light 0 | 4 (constant) | 8 (generated) |
|---|---|---|---|
| 12A700 (untextured) | 155800 solid | 155820 solid through +14h | **155920** |
| 15BB8C (textured, depth slope >= 40000h) | **155D20** | **156460** | 156A80 |
| 15BB8C (slope < 40000h) | **155F60** | **1566B4** | 156A80 |
| 12A740 | 156E60 | 157240 | 157240 |

12A254 rewrites the table's first five entries (a detail-level switch).

## Ported (bold above)

- 155D20, 155F60 (+ its prologue to 155F70): perspective-textured, no
  light, 8/16-pixel runs, pixels in pairs; remainder tail 155C00 (11h
  bytes a pixel, offsets 156D20).
- 156460, 1566B4 (+ prologue to 1566C4): the same through the constant
  shade table +14h, byte stores; tail 156320 (13h a pixel, 157600).
- 155920: untextured, lit by the generated light routine every 16
  pixels, light stepped between (the run's shade-table page fixed from
  its starting light), pixel pairs; tail 155880 (9 a pixel), its step
  from 147980's 0FFFFh / n. Its three `div`s (4000h:0 / depth) overflow
  for depths <= 4000h: the game's divide-error handler gives 0. The
  harness's division sites (functions.tsv) miss them; gen_rendertex adds
  them (emu._SITES + per-site hooks).
- The light routines' makers 15BCF6/15BD78/15BE4D (`make_light`) and the
  routines themselves (`light`): the port reads the generated code's
  immediates, picking the template by where its `ret` is.
- `draw_span(m, drawer, ...)`: render.rs's span loop can call it before
  falling back to its hook (not wired: render.rs belongs to the
  polygon-pass round).

Self-modification is modelled by doing the original's writes into its
code (run steps, end addresses, the colour immediate, the tail's
`ret`/restore byte, the running sums in 155B00.., 156300..) and reading
the patched values back; init's patches (the reciprocal table's address
in 20 drawer instructions, the 16-pixel x step 51EBh, the templates'
falloff table and cap) are planted by both sides' setup.

## Cases

2000 random, an aim block (400, own stream seed x 1000 + 1: counts at
the run's edges, depths at the reciprocal table's ends and wrapping past
0, stores straddling the top of memory exactly - unicorn writes the low
byte of a straddling word store before faulting and the port matches -
texels and shade tables just past the top, extreme gradients, masks,
offsets, rows and x), and a lit block (400, own stream seed x 1000 + 2:
1..3 lights through the original's makers, depths around the divisions'
overflow). The prefix stays byte-identical as blocks are added.

## Mutations (tools/mutate.py)

- Perspective/shaded drawers: 45 of 48 caught. The 3 misses are
  equivalent: `sar` vs `shr` before taking the low 16 bits of du >> 3/4
  (only bits above 16 differ); `count as i32 >= run` vs unsigned (they
  differ only for a negative count, and a span from the S-buffer has
  end >= start); a mutant that adds run - 1 then 1.
- Lit drawer, light routines, makers: 60 written (1 not applied: its
  text occurs 3 times; 1 didn't build), 50 of the 58 caught. The miss
  that wasn't equivalent - the falloff test `h & FFFF8000h` loosened - is
  caught by block 3 (200 cases, own stream seed x 1000 + 3: depth <=
  4000h makes the reciprocal 0, so each light's sum is exactly its
  offsets' squares x 100h, and the falloff dword is the ceiling that puts
  the scaled sum on 7FFFh/8000h/8001h/FFFFh/10000h or inside
  8000h..FFFFh; the 64 KB after the falloff table is planted so an
  accepted out-of-range read shows), with two more aimed mutants
  (`FFFFC000h`, `h > 8000h`). The 8 misses are equivalent:
  - the clamp signed vs unsigned: the light is a shade table's address
    below the top of memory plus at most 3 x 2^20, the cap likewise;
  - the clamp `>=` vs `>` and "cap" vs "top" (two mutants): init patches
    the cap and the value it clamps to with the same address;
  - `d >= 4000h`: 4000h:0 / 4000h overflows to the handler's 0, and the
    mutant's truncated 1_0000_0000h is 0 too;
  - the light step `sar` vs `shr` (run and tail, two mutants): only bits
    8..15 of the stepped light are used, and an addend's high bits never
    reach lower ones;
  - the run's shade-table page from its end light instead of its start:
    the light stays between the base and the cap, inside one 64 KB page;
  - a mutant that adds 15 then 1.

## Harness finding

A host write (e.write) doesn't drop unicorn's translation of the code it
overwrites. The generator's trampoline is rewritten for each call; with
two calls in a case (maker, then drawer) the second ran the stale first
trampoline. `call` flushes the translation cache after writing it. (Any
generator that rewrites code between calls without a flush has the same
trap.)

## Not ported / next

- 156A80 (textured + generated light): besides the light routine at
  +14h it calls a per-texture pixel routine at +44h - the texture
  record's +0Ah, made when the texture is loaded (135FA5 -> 15C274, a
  compiler of per-texture code). That generator is the next piece.
- 156E60 / 157240 (12A740's surfaces: a different texture header,
  [+40h] = [[+40h]+0Ch] + its +0Eh).
- The set-up drawers 12A700/15BB8C/12A740 and 15BC42/15BC9C (the light
  gathering per surface) - they need the polygon pass's surfaces and the
  lights' records.
- The sky's 155610 family (157620/157800/157B20/157E20) from the second
  queue (154ED0).
