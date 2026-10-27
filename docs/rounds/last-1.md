# last-1: audit-5's items 1, 3 and 6

## 1. CE8D5 routed (the last unowned Engine default)

jmem.c's check 6A319 calls XnGine's vector check CE8D5 when [18DC24] is
set. It was ported in final 5 (`xninit::vectors_check`) but the Engine
still answered it by address. `JmemHooks` gains `xn_check(m, code)`: by
default it still calls by address (tests/jmem.rs and tests/checker.rs,
whose generators record CE8D5, are unchanged); the Engine's hooks
(enginestart.rs) run `vectors_check` and show its fatal box (CE8D5 calls
50069 itself, then returns: `pushal ... call 50069; popal; ret`, its
argument unused). A box that ends the game ends the check (None), as
the original never returns from it.

tests/engine_routes.rs `last1_routes_run`: with the checks on and
[18DC24] set, vectors 0, 1 and 8 differing pass; vector 21h changed is
found ([CDE2F] = 84h), the copy at CDE4F put back over all 256 and the
box ends the game (exit 10); CE8D5 is no longer answered by default.

## 3. The routines "tested" only by the static rule

`tools/trace_reach.py` now counts a routine the generator stubs only
sometimes (`record ... unless`): a block past the routine's first
executes only when the stub let it run. That puts the six
conditionally-stubbed routines in their traces, and 8C4E4 (gen_smallbits
calls it itself) and 5A337 / 5A375 (gen_bookread's Page Up / Page Down
run them) too.

| Routine | Now |
|---|---|
| 39C09, 411BF, 561D8, 567CA, 5A9F8, 8FC79 | traced (spellmaker, talk, itemmaker, death/effect, potionmaker) |
| 8C4E4 | traced (smallbits) |
| 5A337, 5A375 | traced (bookread) |
| 6B0ED | was only a hook answered by default (`LogOpenHooks::back`): ported as `logbook::back` (the copy page's low bit flipped, the first entry 0, 6ABA8 and sound EDh) and called by `logbook::key`; gen_screenopen no longer stubs it |
| 824C1 | gen_walk's new last block calls it itself (150 cases, op climbend; elsewhere still a stub): `walk::climb_end` |
| 15C260 | gen_picture's runs end with the heap released (1360CC, op Z) in 15% of cases: 15C260 frees the drawer pool's block for real |
| 4BA70 | gen_palstep's new block: 40 cases over planted words |
| A7416 | gen_songjump's new change `0:f`: every channel record taken at priority 0, so a track the jump puts back is queued |
| 50069, 12B136, A2504, 24AB1 | noted stubbed (the fatal box's key wait and exit, the mouse driver, the sample start, the question screen's click loop) |
| 15FE6F, 15FCA7, 15FDAA | noted stubbed: the VESA BIOS calls; 143600's one caller passes mode 13h, the harness's DPMI fails 0100h before 15FE6F, and the mode restore is in XnGine's stubbed shut-down 143700 (tools: a direct-call scan and fixrefs.py) |
| 48D21 | noted dead: %prg's second entry, shadowed by the first (48AE3) in the only list holding it |
| CDD81 | already noted stubbed (frame::show) |

## 6. soundinit's A277F chain

A3440, B7273 and AB753 now name `audiosfx` (A277F is stubbed in
gen_audiosfx and gen_crime); A3327, A2EAC, AC418 and AC450 cite DPMI's
lock 994F0 and unlock 9957D, which gen_soundinit's BYADDR list stubs.

## Checks

(filled in below)
