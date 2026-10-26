# Defaults part 5: the per-turn stand-ins (STATUS.md round 1)

The routines the frame (1025B) and the walk reach by address every turn,
which the Engine answered by default.

## Ported (src/turnmisc.rs), routed (src/engineturn.rs)

| Routine | What | Notes |
|---|---|---|
| 26476 | the night's events | outside a dungeon, once 1400..1700 minutes (7D6AE, for real) pass, 62 checks of the same slot (the block at [195A04] +47h, its +8 time) calling 26508 - the original never advances the slot |
| 3FCBD | the town's people kept about | C7FD9 (attack::across in the Engine), 8DA91 / 401F1, 3FDD2; the facing word's low 7 bits 5, 18Fh moved by 10 |
| 4259C | the sheet's key | forced by the argument's low word, or no screen up and 42F0F(23h) |
| 44E89 | a pick popup's answer | 392AD signed not negative: the wait and the screen ended, CAE1C |
| 4BAE2 | the guild halls | kind 0Eh among the area world's children, the next link read before 29958 |
| 5DA1D | a click at the bottom | row 9Ah or below (signed); 5D2DE(0/1) on a button's change; 1 where no arrow is up after 8059B |
| 6A54B | the heap check | only with the debug switch [187CAD]; the original spins on a heap walk answering 0 - the port stops at 1M answers (a bound) |
| 7EED8 | the mouse read | A0040 (support.c's checked memset of its own local) then 7EF86(5301h, 0) |
| 685EC | a haggling frame | only in mode 0Dh (set by the uncalled 684E9 alone); the price a chopped double (A167C, x87 FISTP: out of range 80000000h) |

Routed to existing ports: 3FC4B (arrive::people) and 92903 (invwin::frame,
through building::ByCall).

`harness/gen_turnmisc.py` / `tests/turnmisc.rs`: 1200 cases (900 random,
300 aimed at pointers at the top of memory), all exact: the calls with
their register arguments and queued answers, DGROUP, the object pool and
the heap.

`tests/engine_routes.rs::per_turn_routines_run` checks each route in the
Engine. `tests/engine_passing.rs::the_wrappers_pass_on` now expects 6A54B
to run its port (nothing by address with the heap check off).

The turns test (384 turns) still matches on screen and DGROUP with these
routines running for real in the Engine.

## Mutants

- `src/turnmisc.rs`: 63, all caught. The first sweep missed four, all
  real gaps, now aimed: [1996EC] never set, [12B508] outside the
  digests (12B500.. now compared), [1962A9] only 0/1, and 5DA1D's
  answer not compared (now the result field, `ok:answer`).
- `src/engineturn.rs` routes: 12, all caught (4259C's forcing argument
  needed an assertion in `per_turn_routines_run`). The 6A54B arm is
  covered by `engine_passing`; the 92903 arm was not mutated.

## Not done

- The defaults inventory was not re-run: by construction these eleven
  addresses (26476, 3FC4B, 3FCBD, 4259C, 44E89, 4BAE2, 5DA1D, 6A54B,
  7EED8, 685EC, 92903) no longer reach the default; callees they now
  reach (26508, 3FDD2, 401F1, 8DA91, 29958, 5D2DE, 7EF86, A0040, 42F0F,
  392AD, CAE1C) may appear in their place.

- 8F31F (potions.c, 1403 bytes): the potion maker's frame; still by address.
