# Renderer round 5: the flat drawer 154E20, the frame hang bounded

## Ported

- **154E20**, the flat drawer (src/flatpoly.rs), with what it calls: the
  corners by kind (153C00: 154EDC facing, 154FD8 upright, the `ret`
  kinds kept; the table ends at kind 16 - kinds 17-31 read the flats
  queue's own dwords from 153C44 as their routine, so the port stops at
  the call (bound) when the dword is none of the five routines), the rotation
  1553D8, the outcodes 15830C, the clipper/projection 158360 (poly.rs's
  158678 for the clip, now `clip_ebp` too: EBP as the clipper leaves it,
  which a ring with no row under 7FFFh walks from), the edge walk 1552A0
  with its gradients 1550E0, and the row merge 155200 / 15526C. All the
  per-flat values live in patched immediates (15526F, 155275, 1552E0,
  15539D, 155353.., 1583AF.., 1550ED..), read and written as memory.
- **Wired**: render.rs's flats adapter runs `flatpoly::flat` for each
  entry of 12A814's walk (the 135D00 lookup through
  `RenderHooks::picture`, which now takes the frame: FFFFFFFFh for
  polygons, +4Ch for flats), and 15527B's `call [esi+3Ch]` goes to
  flatdraw.rs's `span` (155610, then the four drawers); any other drawer
  goes to `RenderHooks::call`.
- **flatdraw.rs fixes** found by running the drawers after XnGine's
  init: 155610's shade base is the immediate 12A4F0 patches into 155636
  (not 186A0h), and each drawer's first `sub ebx, imm` is the view width
  - 1 the init patches into 157622/157802/157B22/157E22 (not 2710h).
  gen_flatdraw's boot session never patched either, so its vectors hold.

## The hang line

objpass.txt's one `hang` (block 4, line 832) was not the span loop going
round: a row past the reset heads has a garbage head, whose span has
surface 0, so the drawer is [3Ch] = 0. The original calls address 0 and
never returns (zeros through low memory into the code object's `int3;
jmp` at 10000h); the port called the hook and then went round span 0
(its next is 0) for ever. Now render.rs's `span` stops at a drawer of 0
(`Machine::bound_stop`) and gen_poly's frames stop the original on
arriving at address 0 (`bound.count(e, 0, 0)`); the line is a compared
`bound` line (state and calls), and the objpass test no longer skips
hang lines (a `hang` is a failure; `bound` lines compare like faults).

## Cases

Generated plainly (the SMC audit, docs/rounds/smc.md, removed
harness/smc.py; flatpoly.txt and objpass.txt regenerate byte-identical
without it).

- **flatpoly.txt** (harness/gen_flatpoly.py, boot session plus the
  walker's and drawers' reciprocal tables; 1500 random + 375 aimed on
  its own stream): 154E20 on one flat with the real span reset, planted
  row spans and the real drawers. Random: 1244 ok:0, 87 ok:1 (picture
  carry), 82 faults, 87 bounds. Aims: stale rings (`ret` kinds), kinds
  past the table (25 bounds), spans at the flat's own depth, rows tiled
  with 1-3 pixel spans ('dense'), narrow views (155200 going round the
  sentinel: ROW_LIMIT bounds), flipped flats, tiny depths (the division's
  overflow), flats across the planes, rows past 7FFFh (EBP left by the
  corners/clipper).
- **objpass.txt** (gen_poly PART 'obj'): the first 701 lines unchanged.
  Block 4 (200 frames, master's drawer table) now runs 154E20 for real
  on its random flat pointers (mostly faults after the span loop; the
  frame up to there is compared): 68 ok 0, 6 ok 1, 125 faults, 1 bound
  (the drawer-0 frame). **Block 5** (new, 120 frames, own stream seed x
  1000 + 11): one to four real flats in view (records, frame headers,
  sane view scales, the init's immediates written in the line, the
  drawers' reciprocal table at 1C00000h): 75 ok 0, 21 ok 1, 11 faults,
  13 bounds.
- Bounds shared by both generators (gen_flatpoly.bounds): the kind call
  at 154E81, 155200's visits per call (ROW_LIMIT 10000h, reset at
  155342), 155610's kind-8 light repeats (flatdraw.rs REPEATS, at the
  next visit of 1556DB: the loop writes nothing).

## Mutation checks

- flatpoly.rs: 74 mutants (two sweeps, the second after the kinds fix
  and the dense aim): 61 caught, 11 missed, 2 malformed (BUILD; both
  tie-only flips of 155200's depth compares). Missed:
  - equivalent: [154C4C]'s `+1` vs `=1` (12A4F0 resets it; not digested
    in frames); the AND/OR word's FFh vs 7Fh (outcodes are 6 bits); the
    depth `+1` to the drawer (it only uses depth >> 13; `^ 2000h` is
    caught); EBP's and EBX's high halves in 155200 (always 0: x >> 21);
    155200's three equal-x cases (end == start x, end x == span start,
    end x == span end), each of which takes the other branch to the same
    draw or the same next span (traced by hand).
  - **not covered**: the depth compares' ties (span depth == the flat's
    depth at that x, three `<` vs `<=` flips). The flat's depth per row
    is interpolated; planting a span at exactly it needs a dry run to
    read ECX at 155200. Left open.
- render.rs wiring: 5 mutants, 4 caught; `unwrap_or(true)` vs `false` is
  equivalent (None only after a fault or bound, which the walk sees).
- flatdraw.rs fixes: 2 mutants (155636, the drawer's `sub ebx`), both
  caught (by objpass block 5: the boot session leaves 2710h there).

## Also fixed on the way

- tests/rendertex.rs's `NoHooks` and tests/render.rs follow the
  `RenderHooks::picture` frame argument.

(fin-G, docs/rounds/fin-g.md: the survivors left open here are now caught.)
