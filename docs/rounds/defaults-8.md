# Defaults part 8: the last of the Engine's stand-ins

The Engine's defaults inventory (`ENGINE_DEFAULTS`, over turns.rs and every
engine_* test, `--no-fail-fast`, all binaries passing) went from **36
addresses to 26** on this round's base (master with defaults-6 merged):
the ten gone are 25BDD, 29958, 3C4DE, 42F0F, 687C5, 8DA91, 9046D, 93A6A,
93DCB and CDC99 (8C4E4, newly reached through 687C5's port, is ported
too). On the tree with the newer master merged (23 binaries) the count is
32: the same 26 plus six that the newer rounds' own code reaches -
12B2D3/12B2EB (automap::screen), 922F6 and 7EC8F (uisupport-2: an open
container's window, the hot boxes without their texts, left by design),
97101 (enchanting::run) and 26904. Of what's left, none is a routine this
round could port without taking another round's scope; each is classified
below.

## Ported (src/smallbits.rs, tests/smallbits.rs, gen_smallbits.py)

| Routine | What |
|---|---|
| 3C4DE | the left-behind notice: 3C6F1's text in the box (3EC2A(t, 1)), or TEXT.RSC 12h (3F09F(12h, 1)) when nothing is left |
| 42F0F | an action's binding held: a key's state below 200, the joystick's buttons 200/201, the mouse's 202/203/212, the axes 204..207 (each after 42E8C); 208..211 and past 212 none |
| 42E8C | the joystick axis split: v·100h/1000h (truncated) into [1A5B24]/[1A5B26], its negation into [1A5B2C]/[1A5B2E] |
| 687C5 | haggling's counter offer: trade.c's sprintf of "Enter counter offer :" into [195C44]+D6D8h, a 0 past its end, the box (3EC2A(t, 2)), the amount field at the price chopped |
| 8C4E4 | the number field: keys flushed, the number written (A0DD9), copied before the edit (A0AD9 into 190B44), length, room 8, cursor colour |
| 9046D | a recipe's ingredients all chosen (potions.c): the chosen table cleared, [1AA3E8] the recipe's name, then each (group, kind) of the row to its FEh end among the [1AA3E4] chosen items |
| CDC99 | XnGine's table marks: every 14h-byte entry of [132F6C+4n] gets +0Ah = 1; a count of 0 runs the `loop` 2^32 times (to the first faulting write); returns the EAX left |

gen_smallbits: **1500 cases, all exact** (seven ops, roughly 200 each;
recipe cases plant rows with bytes past 7Fh and dirty the whole chosen
table before its clear; results, calls, DGROUP,
the item/table/top areas, 12B500.. and the key table digested; faults
included: pointers at the top, the marks walk off the top). Byte-identical
under LEAKCHECK=1. One harness note: a CDC99 table below the stack (3F0000)
with a huge count walks over the stack while the routine runs; the
generator keeps counts 0/8000h/FFFFh to tables near the top.

## Routed (src/enginelast.rs, one hook line in Defaults::answer)

- 29958, the quest interpreter on a guild hall's block (4BAE2's walk):
  `qcom::run` with `Defaults` as its QcomHooks.
- 8DA91, an object's tree deleted: `object::delete_tree`.
- 93A6A / 93DCB, the inventory window's item pictures and marks:
  `invwin::item_picture` / `invwin::mark`.
- 25BDD, the encounter pick: `encounter::creature`, now before the count
  (it was answered for real but after `note_default`, so it was listed).
- smallbits.rs's seven above.
- 3EDF4 / 3EEE0 (a quest's message box, by file name): shown for real
  under a feed (`msgbox::open_quest` / `open_named`), as 3F09F and 3EC2A
  already were; without a feed they stay text-only by design.

`engine_routes::defaults8_routines_run` checks each route (no default
answer, and an effect: the tree gone and its sibling returned, the axis
words, a binding held/not, a table marked, a recipe not ready, the offer's
text in the messages).

## What's left (27), by owner

- **Hardware/driver stubs, stubbed on both sides** (defaults-3's audit):
  12B47E, 13A52 (screenshot), 152B00, 152C40, 2B5EF (debug window), 6A319
  (profiling mark), C7F00, CDD81 (front end's page flip), CE88D, CE8B2,
  CE8C4.
- **The VGA page clear A0040 from travelbuttons** (A0000h is game code in
  the flat layout): a call on both sides, as damage.rs/crime.rs do.
- **Front end's modal boxes, real under a feed, text-only without**: 3EC2A,
  3F09F, 3EDF4, 7CA1F (three-argument callers), 51DCF (FLC movie).
- **wholeframe-10** (death/building/save): 2FA97, 50E3F.
- **chargen-3**: 3A3CE (new game), and what generate.rs/question.rs reach
  by address - the non-modal text box 3F181/3F358, the per-frame input
  425F2, question.c's film loop 51B3E.
- **automap round**: 28940 (automap files).
- **defaults-4's deliberate one**: 4F3F6 from newgame::finish_character
  (the scene set-up's skip_info).
- **Newer rounds' new reach** (on the merged tree only): 12B2D3/12B2EB
  (automap), 922F6 / 7EC8F (uisupport-2), 97101 (item maker's
  enchanting), 26904 - for those rounds or a later defaults pass.

travel.c's 9C27F: already routed (travelbuttons' cancel); never answered by
default in the inventory.

## Mutants

| Code | Mutants | Caught | Notes |
|---|---|---|---|
| smallbits.rs | 52 | 52 | the first pass missed 3 (the clear's last byte, the two sign-extensions): gaps in the cases, closed by the aimed recipe cases; 9 match-arm mutants first written with `=>` re-run as `@@` |
| enginelast.rs routes | 13 | 13 | the first pass missed 93A6A's route: the route test now draws an item picture |

## Checks

- quick.sh (merged tree): smallbits regenerates byte-identical; smallbits,
  turns and all 22 engine_* tests pass.
- gen_smallbits byte-identical under LEAKCHECK=1; `TESTS="smallbits
  engine_routes turns" LEAKCHECK=1 tools/test_all.sh`: 0 failed.
- cargo clippy --release --all-targets: clean.
