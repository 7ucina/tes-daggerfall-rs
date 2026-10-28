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

Every routine above now appears in a fresh trace_reach run of its
generator (target-local traces: spellmaker, talk, itemmaker, death,
effect, potionmaker, smallbits, bookread, screenopen, walk, picture,
palstep, songjump).

## Mutation checks

| File | Mutants | Caught | Notes |
|---|---|---|---|
| src/jmem.rs (the route) | 4 | 3 | `return None` -> `return Some(())` survives: equivalent, the Engine's one caller (enginestart.rs 6A319) discards the result and only the Engine's `xn_check` can return true; dropping the return (falling through to the pool's check) is caught |
| src/enginestart.rs (`xn_check`) | 2 | 2 | |
| src/logbook.rs (`back`) | 6 | 5 | the copy page's flip as a dword (`w32(r32 ^ 1)`) survives: equivalent, xor 1 leaves the upper bytes as they were |
| src/walk.rs (`climb_end`) | 16 | 15 | the heading's sign extension dropped survives: equivalent, the sum is masked to 7FFh |
| src/picture.rs (`pool_free`) | 2 | 2 | |
| src/shutdown.rs (`main_tables`) | 2 | 2 | |
| src/sos.rs (`lock_push`) | 6 | 6 | three survived the first `0:f` cases (the list's empty head, the signed order, the link kept on insertion): the priorities (`pV`) and stale links (`qV`) the generator now plants catch them |

tests/engine_routes.rs `last1_routes_run` also checks that the box ends
the check: a broken pool block planted behind it is never looked at
(the checker's site stays at line 118h, one box).

## Engine defaults inventory

`ENGINE_DEFAULTS=FILE` over tests/turns.rs and the 24 engine_* tests
(25 binaries, all pass): **33 addresses, none unowned**. CE8D5 is gone.
Three appear that audit-5's table doesn't list, each with an owner:

- 50069, from `last1_routes_run` itself: the fatal box's text, which
  the Engine keeps (`errors`) - noted stubbed above;
- A2504, from engine_vid's three intro/movie tests (vid::start_sample):
  noted stubbed above;
- 3AF3F, the new game's intro film, from engine_intro's
  `the_intro_makes_the_character` without a feed: run for real under a
  feed (engine.rs), the same as creation's other front-end steps 3A3CE,
  3F358 and 425F2.

## Checks

- After merging master (last-3): `tools/quick.sh palstep screenopen
  picture walk songjump engine_routes jmem checker` - every generator
  regenerated the same, every test ok.
- The five changed generators give the same bytes with LEAKCHECK=1;
  `TESTS=... LEAKCHECK=1 tools/test_all.sh`: 8 binaries, 0 failed.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
- `tools/coverage.py --classes`: exit 0 (every note's test and port
  exist).
