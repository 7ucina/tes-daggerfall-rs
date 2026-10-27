# Round: helpers (STATUS.md rounds 7 and 9)

## Ported: qcom.c's five helpers past automap.c (`src/qhelp.rs`)

STATUS listed "automap.c's 7 hooked helpers" (290DD, 297BA, 28ED1 ...).
Five of them aren't automap code at all: they are the routines qcom.c's
interpreter (29958) hands action types to, and gen_qcom stubbed them.
Now bit-exact and run by `qcom::run` directly:

| Routine | Type | What |
|---|---|---|
| 290DD | 2Bh | is the action's object (slot 1's twin) in the player's building? slot 1's task set to the answer |
| 292C5 | 11h | the door of the object's building locked (7E3CD) to +2Bh for +3Ah minutes |
| 295BE | 9 | now and then (+2Bh apart, chance +38h in 100) +16h's count of creatures placed (33764), +49h times |
| 29670 | 57h | as 295BE, once a time, chance +3Ah; a kind-22h twin deleted first (8DA91, the sweep 7DC28 when [187CA8]) |
| 297BA | 46h | are slots 2-4's items carried by the player? slot 1's task set |

Their callees are all ported (304C8 `qcom::set_slot`, 7DF35, 7E3CD, 9DC25,
33764, 8DA91) except the sweep 7DC28, which stays by address (gen_qcom
stubs it, logged). Parent walks that go round stop after `CHAIN_STEPS`
links (a bound stop; the original's are hang lines).

gen_qcom: the five stubs dropped (their callees run or are logged); a
second aimed block (`aimed2`, its own stream, 300 cases) sets up each type:
twins inside buildings (kind 2Bh with +15h bit 0, 2Fh places, the world)
of ids like the player's, building records in the world block's +2Bh
list, the times and chances due or not, items under the carrier or not.
qcom.txt: 2100 lines (1500 + 300 + 300); 131 of the first 1800 changed
(the cases reaching these types, and the answer stream's draws).

## Inline ports cited (coverage)

Many "hooked" XnGine and game routines were already ported inside other
functions, but no doc comment opened with their address, so
tools/coverage.py counted them as stand-ins. Each was checked against its
disassembly before citing:

- 158864/1588F0/158978/158A04/158A90/158B1C (`poly::intersect`, the plane
  routines), 15830C (`poly::outcode`, the flat corners' outcode).
- 13ED23/13EE77/13EDCD/13EF27 (`terrain::polygon`: the two triangles,
  unclipped and clipped).
- 14D300 (a bare `ret`: the span loop's default after-span routine,
  `render::POST_NONE`, skipped).
- 153204 (`xnline::line`: 1531F0 without saving ESI/EDI/EBP).
- 1376C8 (`sky::project` with its two stores).
- 14B1E0 (`modeltest`: 14B1C7's body), 15D1B7 (15D170's inner loop).
- CD53C (`damage::hurt_overlay`: the doc opened "XnGine's CD53C").
- 80A22 (`walk::steer`, direction 8).
- 28DFD/28DDB (`automap::unmark_all`, split out of the screen's end),
  28ED1 (`keep::mark_seen`'s visit).
- 24BD9 (`character::random_answer`, split out of the questionnaire).
- 80637 (`walk::arrow_off`, split out of the Engine's route).

## The three unrolled runs

12F9E0 (water, 13.4 KB), 14501C (the transparent copy, 10.2 KB) and
140A28 (the polygons' flag clear, 6.1 KB) are ported inline and now cited
on their owners (`water::run`, `screen::transparent`, `poly::polygons`).
Evidence the whole run is covered, not just its start:

- 14501C: gen_screen aims rows 639..641 wide on a 640-wide clip rectangle
  (the run's 640 pixels and one past) and full-screen copies.
- 12F9E0: gen_water's counts reach the run's 641 entries, and an offset
  that isn't a pixel of the run is a compared bound line.
- 140A28: gen_poly aims vertex counts 3FFh, 400h, 401h, 555h and 0 (the
  patched `ret` inside the run, at its end, and past it).

## Hardware or dispatch, left by address

CD308/CD31A (VGA retrace waits), CE918 (a BIOS-tick wait), C9F08 (the
clock read), CD367/12D887 (the DAC written/read), CAE07/CAE0E/CAE1C (jump
tables), 14395C (the screen shown): stubbed on both sides by design.

## Left

- inpstr.c 8C2D7 (395 bytes): the town map note editor's modal loop, built
  from ported parts (textfield.rs 8C566/8C462/8C6E9, xnline, the present
  CDD81) - gen_townmap stubs it. Needs its own generator with fed keys.
- support.c 7F671 (the timer's start), 7F87E (does nothing), 7ED48 (its
  argument back), click.c 75B3F, intrface.c 80446: small; not done.
- XnGine: C010F, C2D81, C7F07, CD20E, 12B49E, 142764/143700/149EF8/
  152BA8/12A230 (the picture loader's helpers), CE3FD/CE4C4/CE4E0/CE77F/
  CDD49/C2068/C0100/C31AE (named inline in game ports; not checked here).

## Mutation check

`src/qhelp.rs` against tests/qcom.rs: 38 mutants, 35 caught after the
aimed cases. Of the first sweep's 5 misses, 2 are equivalent (292C5's
`t == 0` early return: 7DF35 of 0 is 0, so nothing is locked either way;
297BA's `p == FILL` before reading +33h: the fill reads as a non-zero twin
and is caught by the second check). 3 remain missed even with aimed2's
ties, fill-valued twins and missing carrier: 295BE's `roll >` vs `>=` (the
case's roll isn't the seed's first draw once the earlier actions draw),
297BA's twin-equals-fill test and its final carrier compare. The qcom.rs
route mutants (types 9/11h/57h dropped) didn't build as written (`?` on
`()`); 2Bh and 46h's route mutants were caught.
