# Final round 4: the Engine's unowned defaults

Audit-4's inventory (`ENGINE_DEFAULTS=FILE` over tests/turns.rs and every
engine_* test) found 45 addresses the Engine answered by default; nine
of them no round owned. This round routes all nine.

## Routed (already ported)

| Address | Port | Reached from | Route |
|---|---|---|---|
| 3F181 | msgbox::put_up_record | generate::frame's notice (the intro) | engine.rs: no longer only under a feed (the box is only put up, no input taken) |
| 4A748 | text::quest_message | rumour::quest_rumour via qinit::load | enginelast.rs |
| 4BDB7 | qinit::load | building::first_quest (talk_body) | enginelast.rs, through qcom::load (the loader's callees as load_starts') |
| 75A75 / 75CFF / 76952 | clickscreen::close | screenbits.rs's buttons (75B3F etc.) | engine.rs, beside the screens' frames |
| 8DA1C | object::delete_children | screenbits::click_75b3f | enginelast.rs |
| 78566 | creature::create | qcom's Loader asks the stack word with no arguments | enginelast.rs: no arguments, FrameHooks::stale (as the frame's own creatures); (obj, kind), creature::create |
| A0ED9 | heap::site_call (new: A0ED9 in full) | turnmisc::heap_check | enginelast.rs; heap_check now passes the pushed line 15Dh and jmem.c's name 175AD4 |

## Ported and routed

- **CD308 / CD31A** (src/xnvga.rs `wait_retrace` / `wait_display`):
  XnGine's spins on IN 3DAh until the retrace bit 3 sets / clears, AX
  and DX pushed and popped. harness/gen_vgawait.py feeds each wait's
  reads from a list of status bytes; tests/vgawait.rs (600 cases) checks
  the read count and the registers. The Engine's status port answers the
  wanted bit at once.
- **A0ED9 in full** (src/heap.rs `site_call`): besides the site
  (`mc_site`), the checker's hook A8DB9(0) when [18D754] is set and
  [18D758] clear, and with the checker on and not nested the site kept at
  [188AA4]/[188AA8] and the depth [188AAD] up one.
  harness/gen_mcsite.py / tests/mcsite.rs (1500 cases).

## Engine defaults inventory

`ENGINE_DEFAULTS=FILE cargo test --release --no-fail-fast --test turns`
plus every engine_* test (25 binaries, all pass):

- **before: 45** addresses, 9 unowned (audit-4's count reproduced).
- **after: 36**, **0 unowned**: 3F181, 4A748, 4BDB7, 75A75, 78566,
  8DA1C, A0ED9, CD308 and CD31A are gone and none were added. Each of
  the 36 left is in one of audit-4's owned kinds (hardware/extender, the
  shut-down, input-fed boxes, creation's front end, sound off and the
  four-argument call, jmem's check, the automap helpers).

## Tests

- tests/engine_routes.rs `final4_routes_run`: each route by its effect
  (the notice's kind and mode, the screen down and its picture freed,
  the children gone, the quest noted, a quest file's block with its
  name, the stack word, the site, the waits), none defaulted.
- tests/turnmisc.rs checks A0ED9's line and file from 6A54B.

## Mutation checks

23 mutants, all caught: xnvga.rs 5 (vgawait), heap.rs `site_call` 8
(mcsite), enginelast.rs's routes 7 and engine.rs's 3 (engine_routes:
each route dropped or its arguments swapped).
