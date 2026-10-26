# Defaults part 2: small routines the Engine reached by address, pending's popup

Goal (from wholeframe-5's inventory and routing-5): port or route the
"screens" and no-trace routines the Engine still answered by default
(2F3FA, 40AFD, 3EC2A, 7E31C, CDB7A's missing test, ...), and close
frame.rs's and `pending`'s surviving mutants.

## Ported (new, bit-exact)

| routine | where | generator / test | cases | mutants |
|---|---|---|---|---|
| 7E31C an object shown (+13h the clock / 32, +17h 0) | objwalk::show | gen_objwalk / objwalk | 1500 (with the two below) | all caught but 1 equivalent |
| 96ECC one item repaired by [195B84] | objwalk::repair_one | gen_objwalk | | 1 equivalent (`>` vs `>=` at the maximum) |
| 8E3F7 a routine on every object of a tree | objwalk::walk | gen_objwalk | | 1 equivalent (next re-read after the routine: neither routine changes +37h) |
| CD53C XnGine's hurt sieve (F6h on alternate pixels) | damage::hurt_overlay | gen_overlay / overlay | 400 (141 faults) | 9 of 9 |
| 8523E a model by its parts (the id for 85163) | objwalk::model_id | gen_banktarget / banktarget | 1200 (with 6B7EE) | |
| 6B7EE the bank's offers listed (8E3F7's bank routine) | objwalk::bank_target | gen_banktarget | | 24, 1 equivalent (a tie of sizes) |

objwalk's 24: the shown time's `>> 5` signed or not (the low word is the
same) and the two above are the equivalents; the gaps the first sweep
found (+17h never preset, the group word's high byte, the cheat's high
word) are aimed at now. 8E3F7 and 6B7EE's walks bound a cycle
(WALK_DEPTH / WALK_STEPS, a bound stop, as faction.rs); the vectors have
no cycles, so that bound is untested.

## Routed in the Engine (Defaults::answer)

7E31C, 96ECC, 8E3F7 (its routine by address: 96ECC and 6B7EE run their
ports), 40AFD (damage::guards_near), 2F3FA (damage::hurt_flash through
ByCall, CD53C under it), CD53C, 8523E (through 85163, model::lookup),
6B7EE. tests/engine_routes.rs `defaults2_routines_run` checks each runs
and its effect (CDB7A on a real casting CIF, FIRE00C6.CIF, too); 9 route
mutants, all caught.

- The hurt flash's shake draws rand() (as the original): engine_move's
  touch-spell outcomes under the stream flipped (laid at once it takes,
  a turn later it saves); the test's expectations follow.

## pending (8B080): its own stream in gen_framemisc

240 cases after framemisc's 720 (unchanged): step 1 (the Recall anchor
taken, missing, returned to) and a routine's address run on a pick
popup's answer (the popup laid out on real names by 7D24F first).
**Port bug found:** with no anchor the original passes EDX = 1 to 3F09F;
the port passed nothing (fixed). Of routing-5's missed `pending`
mutants, caught now: the popup path (bit test, `> -1`, the argument, the
step cleared), the region read as a word, the building's word read as a
dword, the anchored dword read as a word, 3F09F's flag. Left: the
`guard` around the body (equivalent under the tests' own guard) and
dropping its `[12B508] = 92h` (the frame wrote it already: equivalent in
frame cases; framemisc catches the duplicated statement as not applied).

## Not done

- **frame.rs's spellmaker / court / quest-start survivors** (the three
  guards; EC2A, 7D24F, 39C09, 12B49E, 7D62B): the modes block's
  spellmaker cases end in the frame's earlier stages - faults at 67C62,
  2FA1D, 2D7ED (the time and damage stages on the pool's random state)
  and fatal boxes (50069) - before 37014's clicks; the ok frames reach
  37014 (its pictures drawn) but no click. `FRAME_MODES_ONLY=1` (new)
  runs gen_frame's modes block alone (its lines identical to a full
  run's) and FRAME_DEBUG now prints each frame's kind and outcome, for
  the round that gives those cases a surviving frame state.
- **3EC2A from the Engine**: without a front end's feed the box stays
  text-only on purpose (routing-2); routed with a feed.
- **7CA1F** (screen::text_in exists): its Engine callers pass three or
  four of its five arguments (the colours are the caller's stale
  registers/stack), so it isn't routed.
- 4BC43 needs 2B26B (895 bytes); 4F3F6, 95D2C, 5A91A, 6ABA8, 3A3CE not
  started.

## Inventory (ENGINE_DEFAULTS over turns.rs and every engine_* test)

After: **74** addresses. Gone from wholeframe-5's list: 2F3FA, 40AFD,
7E31C, 8E3F7 (and 6B7EE / 8523E that 8E3F7's port reaches). New in the
list, reached by code that used to stop at a default or by master's
newer tests: CD53C (ported here, so gone again), CE6D4 / CE70D (the
loosed arrow's XnGine calls), 2C406 (building::person_body), 68F5E
(ambient::frame, the audio round's).
