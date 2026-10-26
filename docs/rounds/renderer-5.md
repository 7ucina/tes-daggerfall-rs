# Renderer round 5: the flat drawer 154E20, the frame hang bounded

## Ported

- **154E20**, the flat drawer (src/flatpoly.rs), with what it calls: the
  corners by kind (153C00: 154EDC facing, 154FD8 upright, the `ret`
  kinds kept, kinds 17-31's call to address 0 a bound), the rotation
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

RESULTS

## Mutation checks

MUTANTS
