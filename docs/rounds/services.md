# Round: services (STATUS.md round 3)

Guilds, the bank, trade, the tavern and inven.c's leftovers that the
Engine still reached by address.

## Ported, bit-exact

`src/services.rs` (`harness/gen_services.py`, `tests/services.rs`: 1500
cases + 200 aimed at the top of memory, all 1700 matching; result, calls
by address, DGROUP, the arena, the screen copy, the work area, the keys
142300.. compared):

- tavern.c: 1FBF5 (a rented room's key due), 1F6E2 (its stash in the
  container [1959A8]), 1F4E6 (nothing).
- trade.c: 68731 (the offer taken back: box kind 5), 68845 (the next
  offer weighed; the x87 compares followed through SAHF, NaN included),
  6899B (the step between offers). 53-bit precision, so f64 steps.
- bank.c: 6C9E2 (yes/no loop), 6CA5C (amount loop, atoi).
- guilds.c: 7110F (the hall's menu: escape spin at 71203, the mouse let
  go after), 705D9 / 705FD (joins via 70624).
- inven.c: 96959 (cell byte), 932C9 (rectangle onto the screen), 98BE8
  (the reflexes' seven numbers).

`src/spellshop.rs` (`harness/gen_spellshop.py`, `tests/spellshop.rs`:
900 cases + 150 aimed, all 1050 matching): the Mages Guild's spell shop,
guilds.c 6F59F (run), 6F73A (open: the random's next value kept, the seed
set from the word above), 6F7B5 (frame), 6F92F (close), 6FAD4 (the
browsed spell's page) and 6FD03 / 6FD5B / 6FD7A / 6FD9C (effect help).
The drawing primitives (144F68, 7CA1F, 7CA85, CD20E, CE31C) stay calls
by address in the tests and are compared with their arguments and text;
each is pixel-exact in its own round, and the Engine runs them for real.

## Routed in the Engine

`src/engineservices.rs` (one hook line in `Defaults::answer`): all of the
above; the loops 6C9E2, 6CA5C, 7110F and 6F59F only with a feed. Also
6FDBE (spells for sale, guildsvc.rs) and 6F9EF (the purchase, trade.rs),
which were stand-ins. `tests/engine_routes.rs`: `services_routines_run`,
`spell_shop_routines_run`.

## Mutation check

| File | Mutants | Caught | Missed |
|---|---|---|---|
| services.rs | 61 (+2 rewritten with @@) | 62 | 1 equivalent |
| spellshop.rs | 46 | 43 | 3 (2 equivalent, 1 unreachable) |
| engineservices.rs | 13 | 12 | 1 (not reached by the route test) |

First sweeps found real gaps, all closed in the generators: offers at
the exact ties of the haggle's compares (whole-number prices), the key
table never digested (142790's flush), the button state written by the
mouse stub masking 6C9E2's held copy, 12B508 not digested, the price
holiday never today, slot -1's type byte.

Survivors:
- services.rs `alloc(.., 0x62D)` line: equivalent (the checker's site
  record is overwritten by the copy's at once).
- spellshop.rs `alloc(.., 0x367)` line: equivalent, as above.
- spellshop.rs the per-frame copy back 0xFA00 vs 0xF9FF: equivalent in
  the tests (the drawing is stubbed, so the screen's last byte never
  differs from the copy's).
- spellshop.rs the help id's sign extension: unreachable on the game's
  data (17A8E5's words are at most 505h; + 4B0h + a sub-type stays below
  8000h).
- engineservices.rs 6FDBE's route answered 0: the new game has no
  spellbook, so the route test can't tell; 6FDBE itself is covered by
  tests/guildsvc.rs.

## Checks

quick.sh passes on services, spellshop, turns, guildsvc, trade, bank,
tavern and the Engine tests (engine, engine_routes, engine_modal,
engine_move, engine_travel, engine_talk) on the tree with master merged.
LEAKCHECK first caught a between-case leak: the screen copy (3C0000),
the work area (3A0000) and the shop's pictures (3B0000) lie outside what
the pool world's snapshot restores; both sides now clear them per case.
Both generators are then byte-identical with LEAKCHECK=1, and the
leak-checked run of services, spellshop and engine_routes has 0
failures. Clippy is clean.

## Not done

- The bank's 3D view of houses and ships 6C29B (704 bytes, XnGine view
  set-up and the object pass): still by address.
- Tavern.c's six table-reached routines 1F7B3..1FB3F: unreached in the
  static audit (no caller found); not ported.
- inven.c 95EDB / 98573 (unreached), 98BE8's callers, 93ECD.
