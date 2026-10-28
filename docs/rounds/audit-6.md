# Audit 6: master after the last rounds, against the definition of done

Master at b2450d5 (last rounds 1 to 6 merged, last-4 included).
Measurement only: no port code changed. Everything below was measured
again on this tree; nothing is carried over from an earlier audit.

**Verdict: not done.** Coverage, the notes, the checks and the turn
blocks all hold. What remains is listed under "Remaining" at the end:
three unowned Engine defaults, two silent stand-ins on the creation
screens, the Engine routes no test catches, and the older survivors.

## Every generator traced, at full case count

`target/audit6/trace_all.sh` (not committed) runs regen_check's list
through `tools/trace_reach.py` at each generator's full case count, 4 at
a time, 2400 s each. **255 generators**: 253 finished; `turns` (23
blocks now) and `spellshop` hit the 2400 s cap and were traced again
without it (turns: 1353 routines; spellshop: 111, in 2576 s; neither adds a routine to the union). The union: **2789 routines run**
under some differential test (2773 at audit-5).

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes -v --why --traces DIR`,
split by `target/audit6/split.py` (by bytes):

| | routines | KB | tested | modelled | stubbed | dead | unreachable | left |
|---|---|---|---|---|---|---|---|---|
| game code | 2298 | 574.5 | **94.7%** (2144) | 0.1% | 0.5% | 4.6% (141) | 0.1% (A2B64, A2D9E) | **0** |
| libraries | 758 | 98.5 | 39.7% (256) | 3.0% | 15.1% | 9.8% (73) | 32.4% (311) | **0** |
| XnGine | 358 | 81.1 | **98.2%** (331) | - | 1.7% | 0.1% (2) | - | **0** |

coverage.py's `ported`, `exercised`, `hooked` and every `none-*` class
are empty for game code, the libraries and XnGine, with and without the
traces. The same as audit-5 but one library routine: A6CB3, the sysex
arm, ported inline by last-3 (unreachable before).

**Counted tested, run in no trace: 8 routines, 1.4 KB.** coverage.py
lets its static rule (ported, reached through ported calls) win over a
note, so these count as tested while their notes say otherwise and no
generator runs the original there: 48D21 (noted dead, %prg's shadowed
handler), 50069 (stubbed: the fatal box), A2504 (stubbed: the HMIDRV
start), CDD81 (stubbed: the frame shown), 12B136 (stubbed: the mouse
read), 15FCA7 / 15FDAA / 15FE6F (stubbed: VESA). Each note holds; only
the class is wrong (0.2% of the game's bytes). audit-5's other 9
statically-tested routines now run in some trace.

## The notes, checked

All of them, not a sample, except where said:

- **Dead (217 notes: 141 game, 73 library, 2 XnGine, and 48D21):**
  `tools/rawrefs.py` over a listing with every dead note made
  `none-unreached`: the 73 library ones dead to a fixpoint (`--lib`, 0
  live); of the 141 game ones, 84 have no reference, 41 only from other
  dead routines, and 16 others: profile.c 12640 / 12768 (raw hits inside
  instructions of 65C38 / 6D491; `tools/fixrefs.py`: no fixup targets
  either) and note.c's 14 handlers in the table 185148..1851EC, whose
  only references (`target/audit6/tablerefs.py`: 4D88C, 4D8A3, 4D8BC,
  4D8D5, 4D8E6) lie inside the dead 4D402 (4D402..4D914). **No dead
  routine runs in any trace.**
- **Unreachable (313):** `tools/libguards.py` over the fresh traces finds
  all 311 library notes unreachable; A2B64 / A2D9E run in no trace.
  **No unreachable routine runs in any trace.**
- **Inline (248): every one runs in its own TEST's trace**
  (`target/audit6/notecheck.py`).
- **Stubbed and modelled (163):** `target/audit6/stubcheck.py` checks
  that the TEST's generator names the routine or an address its evidence
  cites. 126 do. The 37 that don't: the 26 modelled C start-up and
  memory-checker routines (`boot`: run by dos.boot, DGROUP compared, in
  191-214 traces as set-up); main's extender prefix C0520, 99490,
  9960A, 69E3C, 6A606 and CE758 (scene.py starts after the prefix, as
  the notes say; run in no trace); the heap's non-DOS/4G arms B3355 and
  B836B (run in `text`'s trace only, the unbooted image, as noted); and
  the VESA routines 15FE6F / 15FDAA (run in no trace). All consistent
  with their notes.
- **Random sample of 30 of the 163** (`target/audit6/sample30.txt`):
  each note's PORT `fn` exists (coverage.py checks it) and its evidence
  reads true in the code and its generator.

## Engine defaults

`tools/defaults_inventory.sh` (tests/turns.rs and all 24 engine_*
tests: every binary passes): **45 addresses, 38 answered by default and
7 only marked `noop`** (last-6: 34 + 7). The new defaulted addresses
since audit-5 come from the tests last-1..6 added (they reach more):

| Kind | Addresses |
|---|---|
| hardware / extender, noted stubbed | 12B47E, 12B49E, 13A52, 152B00, 152C40, 2B5EF, 7EF20, C7F00, CE8B2, CE8C4, CDD81, CE88D, A2504 |
| the shut-down's by-address calls, noted stubbed | 12A230, 142764, 143700, 149EF8, 152BA8, C0580, 9DB11 |
| the fatal box, noted stubbed | 50069 (in engine_movie it is reached from %dae with no daedra set, [19671C] = 0: the original's fatal box too; the test plays AZURA.FLC outside its quest) |
| shown only when input is fed | 24AB1, 26904, 3A3CE, 3AF3F, 3EC2A, 3EDF4, 3F09F, 3F358, 425F2, 51B3E, 51DCF, 7CA1F, A0040 |
| by design: the four-argument form | 7EC8F |
| **ported, answered by default (unowned)** | **7D068** (input::key_pressed): the talk screen's `TalkScreenHooks::pressed` for `Screens` (engine.rs:2683) answers it by address; reached in turns block 21 (converse::click_list). **8CA9A, 8CCC8** (picklist::setup / add): guildsvc::spells_offered calls them through engineservices' hooks, which don't route them (engineui.rs routes them only with 22 / 3 arguments, and 6FDBE's port passes 8CA9A one) |
| noop only | 3B0B4, 69B0E, 69B53, 994F0, 9957D, A1023, A277F |

`tools/silent_hooks.py`: **0 silent**. It sees only empty or constant
bodies, so `target/audit6/quiet_hooks.py` also lists hook bodies that
call nothing at all (an argument handed back, a field read or set).
Six; four are harmless (`PickHooks::blit` calls a closure the regex
missed; `AutomapHooks::view` is an accessor; `EquipHooks::fake_object` /
`move_buffer` give the stand-in stack frames' addresses). Two are real:

- **`field_open` / `field_frame` for `Gen` and `Custom`**
  (enginequiz.rs:239, :353): generate.c's name entry (53A89) and
  custom.c's class name don't run the text field 8C566 / 8C5C9 (ported:
  textfield.rs, and `RestartGen` routes them). The name is written whole
  from `Intro`'s `name` at the first frame, even under a feed, so a
  player in dagger-view can't type the character's or the class's name.
  Neither appears in the inventory.

## Mutation state

- **last-4's routing** (docs/rounds/last-4-routes.txt): 65 engine.rs
  arms open, 7 equivalent, and frame.rs's 2 (40C87, 2F490) open, as it
  says.
- **last-4's old survivors**, counted from the cited docs: about 68
  survivors (some lines name a class of mutants) across 14 docs:
  audio-4 6, defaults-3:127 5, defaults-7 2, engine3d-2 10, engine3d-3
  10, scenes / engine3d-4 1 more, automap-2 3, collision-2 3, movement 9,
  screens-2 5, routing-5 8, wholeframe-12 1, pictures 4, renderer-5 1.
  last-4 said "about 50"; the rest are the view.rs lists counted item by
  item.
- **sos.rs's unapplied mutant** (sample_done's `_ => 0xA` as `0xB`):
  applied here (the line is unique as `_ => 0xA,`): **caught** by
  sosdigi. Closed.
- **Gen's and Custom's pointer forwards** (enginequiz.rs cursor /
  hide_mouse / show_mouse, `self.h.pointer(...)` dropped), against
  engine_generate, engine_intro, engine_create, engine_quiz,
  engine_routes, creation, custom and turns: **5 of 6 missed**, 1 not
  applied (its context wasn't unique). A real gap: no test runs the
  generate.c or custom.c screens through the Engine with the pointer
  unstubbed. Gen's `field_open` (the stand-in above) mutated: caught.

## Whole turns

tests/turns.rs: **1177 turns in 23 blocks**, all matching (MATCHING
`[64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56, 83, 116,
16, 17, 60, 50, 84, 40]`). Every part of the playable path has a block:
walking (0-5, 11, 12, 14), fighting (8, 10, the fall 9), trading (16),
resting (6), save/load (13, 19), the intro, creation and a new game
(19, 20), the conversation (21) and a journey on the travel map (22).

The playable path is not yet free of stand-ins: the creation screens'
text field (above) and the talk screen's key edge (7D068).

## Stand-ins that remain, and whether they're allowed

| Stand-in | Allowed by the definition? |
|---|---|
| A2504 (sosDIGIStartSample; HMIDRV.386 isn't emulated) | Yes: hardware, noted stubbed on both sides; the front end mixes the voices |
| 12B136 (int 33h mouse read) | Yes: hardware; the Engine reads the front end's mouse |
| scanf's float conversions (B8849-BAA60, guard at AA47E) | Yes: noted unreachable, no format the game passes holds %e/%f/%g |
| documented equivalent mutants (every round) | Yes, each with its argument (item 4: equivalent or unreachable) |
| CDD81, 15FCA7 / 15FDAA / 15FE6F, 50069 | Yes: noted stubbed, by design |
| `Gen` / `Custom` text field | **No**: a ported routine stood in for silently on the playable path |
| 7D068, 8CA9A, 8CCC8 by default | **No**: ported routines answered by address |

## Checks

- **`LEAKCHECK=1 JOBS=3 tools/test_all.sh`:** 265 binaries, 0 failed
  (1376 s).
- **`tools/faultcheck.py` (all vectors):** 156 files with fault lines;
  154 compared, 0 uncompared; sosdigi and xninit carry no digests.
- **`cargo clippy --release --all-targets`:** crate exit 0, no warnings;
  view/ exit 0, no warnings.

## Remaining

1. **Three unowned Engine defaults.** 7D068: route
   `TalkScreenHooks::pressed` for `Screens` (engine.rs:2683) to
   `input::key_pressed`. 8CA9A / 8CCC8: route them in engineservices'
   `ServiceHooks` to picklist.rs, with 6FDBE's port passing 8CA9A the
   arguments the original does (gen_guildsvc's line shows them). A turn
   or route test for each.
2. **The creation screens' text field.** `Gen` and `Custom`'s
   `field_open` / `field_frame` run textfield.rs's `open` / `frame`
   (8C566 / 8C5C9) under a feed, as `RestartGen` does; keep the scripted
   name only without one. A route test that types a name.
3. **Gen's and Custom's pointer forwards.** A route test that runs the
   generate.c and custom.c screens with the pointer unstubbed (the 5
   missed mutants above).
4. **The 65 engine.rs and 2 frame.rs route arms** in
   docs/rounds/last-4-routes.txt: a route test per group (the screens'
   close paths, the click screens, the item maker, the town map,
   disk.c's loader in the nested hooks, the clib wrappers).
5. **About 68 older survivors** (last-4.md "Still open"): aimed cases
   or proofs, by doc.
6. **Small:** coverage.py's class lets the static rule override a note
   (8 routines counted tested; their notes say dead or stubbed). Let the
   note win, or drop the citation that makes them tested.

### As rounds (parallel, disjoint files)

| Round | Items | Files |
|---|---|---|
| A: defaults | 1 | engine.rs (the one hook), engineservices.rs, guildsvc.rs, tests/engine_routes.rs |
| B: creation input | 2, 3 | enginequiz.rs, tests/engine_generate.rs, tests/engine_create.rs |
| C: engine.rs routes, first half | 4: the routes file's open arms from 12B2D3 through 3A325 / 3AF3F (32: disk/clib, the shut-down's 142790, 69DAA, 73EDB, 72916, 28940, the 417C8/4330A/437xx screens, the click screens, 15F4E/17348/1625D, the item maker, 5D97C, 5A1C8, 5A3BC) | tests/engine_routes.rs (new test fns only) |
| D: engine.rs routes, second half and frame.rs | 4: from 880F8 to 7DDC9 (33: 3EEE0, 9D8BD, 50069, the 7CBA1 group, C2D81, the nested hooks' 12FCE / 6CB53 / 9DC59 / A00CB / 9DEA7, 8F31F, 9AC43, the 994F0 group, the town map 27A10 / 2814E / 28547, 6B987, 392AD, 7F2A8, 7F1E3, 1DD39 / 1DF08 / 1DFA2, 7DDC9), frame.rs's 40C87 / 2F490 | a new tests/ file (engine_routes2.rs) to stay off C's |
| E: view.rs survivors | 5: engine3d-2/-3/-4, scenes (about 21): an 830C7 generator over synthetic objects | harness/gen_viewobj.py or a new gen, src/view.rs |
| F: sound | 5: audio-4 (6, synthetic songs as gen_songjump), defaults-3:127 (5, soundinit's failing driver) | harness/gen_songjump.py, gen_soundinit.py, src/sos.rs, src/soundinit.rs |
| G: movement and collision | 5: movement (9, RNG aimed), collision-2 (3), renderer-5 (1) | gen_walk.py, gen_collide.py, gen_flatdraw.py |
| H: screens and pictures | 5: screens-2 (5), pictures (4), wholeframe-12 (1), defaults-7 (2), automap-2 (3), routing-5 (8); item 6 | gen_screen/invwin/picture/gather/automap/frame, tools/coverage.py |
