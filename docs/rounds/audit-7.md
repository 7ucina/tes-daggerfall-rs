# Audit 7: master after audit-6's rounds, against the definition of done

Master at 77b5624 (audit-6's rounds fin-A..fin-H and fin-I merged).
Every number below was measured again on this tree. Unlike audit-6, this
round also fixed the small items it found (commit 612506d; below,
"Fixed here").

**Verdict: not done.** Coverage, the notes, the checks and the turn
blocks hold, and audit-6's six items are closed. What remains is the
short list at the end: one Engine default to own (CE8A0), the old
survivors outside last-4's sweep (about 21), and three weak arguments
to firm up.

## Audit-6's six items

| # | Item | Closed by | Evidence |
|---|---|---|---|
| 1 | 7D068, 8CA9A, 8CCC8 answered by default | fin-A | none of them in this inventory (below); `fina_talk_key_edge_runs`, `fina_spell_list_runs` |
| 2 | Gen / Custom write the name whole | fin-B | `Gen`/`Custom` run textfield.rs 8C566/8C5C9 under a feed; `fed_screens_type_the_name_and_draw_the_pointer`, `fed_custom_class_types_the_name_and_draws_the_pointer` |
| 3 | Gen / Custom pointer forwards untested | fin-B | 5 of 6 caught, 1 equivalent (Gen's show_mouse: checked here, below) |
| 4 | 65 engine.rs + 2 frame.rs route arms | fin-C, fin-D | C: 38 of 40 caught, 2 equivalent; D: 25 of 34 caught, 5 equivalent, 4 unreachable (removed here), frame.rs 2 of 2 |
| 5 | about 68 old survivors (last-4's list) | fin-E, -F, -G, -H, and here | E 69/77 + 8 equivalent; F 38/44, rest argued; G 13/13; H 13 caught, 7 equivalent, 2 unreachable, 1 open: **caught here** (below) |
| 6 | coverage.py's static rule over a note | fin-H | a dead/stubbed/modelled/unreachable note decides first; 10 routines moved |

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes` (exit 0), the
library row split off by module (`lib`):

| | routines | KB | tested | modelled | stubbed | dead | unreachable | left |
|---|---|---|---|---|---|---|---|---|
| game code | 2298 | 574.5 | **94.6%** (2142) | 0.1% | 0.6% | 4.6% (142) | 0.1% (2) | **0** |
| libraries | 758 | 98.5 | 39.0% (254) | 3.3% | 15.5% | 9.8% (73) | 32.4% (311) | **0** |
| XnGine | 358 | 81.1 | **97.5%** (325) | - | 2.4% (31) | 0.1% (2) | - | **0** |

`ported`, `exercised`, `hooked` and every `none-*` class are empty. The
drop from audit-6's 94.7% / 98.2% is fin-H's fix only: the ten routines
whose notes say dead or stubbed no longer count as tested.

## Every generator traced, at full case count

`target/audit7/trace_all.sh` (not committed) runs regen_check's 255
generators through `tools/trace_reach.py` at full case count, 5 at a
time, 2400 s each (`turns` and `spellshop` uncapped: 4659 s / 1353
routines, 4810 s / 111). 254 finished under the cap; `vid` hit it and was
traced again without it (80 routines either way). The union: **2792
routines run** under some differential test (2789 at audit-6).

**Every routine counted tested runs in some trace** (2721 of 2721; at
audit-6, 8 ran in none - fin-H's fix).

## The notes, checked

All of them against the fresh traces (`target/audit7/notecheck.py`):

- **Dead (217) and unreachable (313): none runs in any trace.** (The
  image and the notes are as audit-6 checked them with rawrefs, fixrefs
  and libguards; nothing new to re-scan.)
- **Inline (248): every one runs in its own TEST's generator's trace.**
- **Stubbed (136) and modelled (27):** the 27 modelled (the C start-up
  and its kind) all run as set-up; of the stubbed, 92 run in no trace
  (stubbed on both sides) and 44 run where some generator doesn't stub
  them - the sound drivers' set-up the harness lets run (soundinit,
  audiodrv, audioseq, sosez), int 33h's CE88D / CE8B2 / 152C40 in the
  scene generators, CE8C4 in turns, the heap's non-DOS/4G arms in
  `text` - each as its note says.

## Engine defaults

`tools/defaults_inventory.sh` over tests/turns.rs and every engine_*
test (all pass). On 77b5624: **45 addresses, 38 by default and 7 `noop`**.
Against audit-6: 7D068, 8CA9A, 8CCC8 gone (fin-A); three new, from the
tests fin-C and fin-I added:

- **144D00** (the fill, screen.rs): the note editor's box clear, answered
  by default through fin-I's `Editing` adapter - a ported routine.
  **Fixed here**: `Editing` runs `screen::fill`; engine_noteedit checks
  the box cleared on the editor's first frame. After: **44 addresses**.
- **7B222** (the save screen) from `fin_c_routes_run` with no feed: the
  route runs it only under a feed (engine.rs `0x7_B222 if
  self.feed.is_some()`); the shown-only-when-fed class.
- **CE8A0** (int 33h 1Bh, the mouse's sensitivities read) from
  `fin_c_option_screens_run_under_a_feed`: `ControlsHooks::mouse_get`
  for `Defaults` answers it by address, leaving the two bytes as they
  are. A hardware read, like CE88D, but unlike CE88D it has no note:
  it's ported (xninit::mouse_get) and tested (gameinit, optscreens run
  it against the original through dos.py's int 33h). **Remaining 1.**

`tools/silent_hooks.py`: 0 silent. `--stores`: four, as fin-B listed;
two (`SheetOpenHooks` / `LogOpenHooks` `release_key`) were real (below,
fixed); `FrameHooks::stale` and `FlcHooks::dac_read` are model stand-ins
(the stale pick word, the DAC's read-back).

## The known items

- **The automap's slice up at exactly -C00h (fin-H's open survivor).**
  gen_automap's slice-edge block ran in the town start's scene, where
  26904 opens the town map 27A10 (no slice buttons); fin-H looked for
  the sound by address (69938) but the log tags it `snd`. **Fixed here**:
  the block runs in the dungeon's scene (tests/automap.rs resets the
  start at an `aimed` line); all 8 cases press the slice buttons (`snd
  cb` twice each), 6 at exactly -C00h. Both edge mutants caught. The
  file's first 71 lines are unchanged; gen_automap is byte-identical
  under LEAKCHECK=1 FULL=1.
- **`Quiz` / `Intro` fed through the local `apply`.** Worse than keys
  not typed: `apply` wrote 0C8h bytes from the scan table [142308], so it
  zeroed the shift bits [142388] and **XnGine's key tables' pointer
  [142393]**, and never noted the last key [142307]. Under a feed
  intro.c's menu keys (1427A8) read 0, and after the intro's or the
  questionnaire's first fed frame generate.c's name entry (fin-B's)
  read its characters through a table at 0 - dagger-view `--create`'s
  path. **Fixed here**: both present the input as a turn's
  (`Defaults::present`); `engine_intro::fed_menus_read_the_keys_typed`.
  Mutants: the present dropped, and the old clobber put back - caught.
- **`SheetOpenHooks` / `LogOpenHooks` `release_key`.** **Fixed here**:
  `let_go(m, 1)`, as the shelf's and the spellmaker's waits;
  `engine_screens::a_held_escape_is_let_go_under_a_feed` (Escape held
  two fed frames: three asked). Both mutants caught. No feed: unchanged.
- **fin-D's dead arms.** Checked: enginedraw's `answer` gives 7CBA1 and
  engineui's `route` 7CB4F before `Defaults`' generic arms; view.rs's
  `route` (the first in `answer`) gives C2D81 as `xnworld::cell`; no
  MakerHooks caller passes 392AD. **Removed here** (with engine.rs's
  `location_at`, which only the C2D81 arm used): an arm no call reaches
  reads as a route that runs.

## Fed-input sweep

`target/audit7/inputhooks.py` lists every Engine-side input hook (mouse,
key, pressed, release, poll, wait...) whose body doesn't present a
frame, read the mouse through the feed, or let a key go. 30, read one by
one: the frame.rs `ByCall` ones go to `Defaults::answer`, and none of
their addresses is in the inventory (37740 lets go; 41D27 isn't reached
in the Engine, its `Screens` twin lets go); the pick lists (7D53F, 7D5D9) are one poll a
frame, not loops; `Quiz::keys` is the quit 4FF57; the rest are the four
items above. With fin-I's editor, no fed path on dagger-view's front end
(creation, the menus, the maps, talk, travel, the shops) loops without
a frame or drops its input now.

## Mutation state

**last-4's list is closed** (fin-E..H, and the slice edge here). A wider
sweep (`target/audit7/survivors.py`: every round doc's survivor line not
marked equivalent or unreachable, read with its context) finds **about
21 open survivors last-4 didn't list** (it collected only those
documented as "not reached by the data"):

| Doc | Survivors | What they need |
|---|---|---|
| automap.md / automap-2.md | ~6: a building's automap (area 2): 83EDF's kinds 2Bh/38h, `slice_models` and its 42h step, 2Bh's fall-through, the camera's parent's children, the grid skipped | turns block 18 (the automap in a house) reaches them: rerun those automap.rs mutants against `turns` |
| audio-5.md | ~6: the rewind after a stop, the stop's flag clear, AC0ED's lock list (a channel stolen), the rewind's clears and note-list fill, A2941's "not playing" - "unreachable by the game's songs *in these runs*" | synthetic songs (gen_songjump's way) or a proof over MIDI.BSA |
| chargen-5.md | 3: `Custom`'s drawing hooks' shadow colour and keyed blit (checked only via customclass, not the Engine), the name's 0Eh limit | an Engine test comparing the custom-class screen; a fed name past 0Eh (fin-B's typing makes it reachable) |
| casting.md | 1: enginecast.rs's `paper_doll` dropped (a change of shape, effect 5Ch) | a cast of a shape change |
| hwlibs.md | 1: 68B1B's route emptied - only argued with sound off | a route test with sound on |
| wholeframe-13.md | 1: `apply_input`'s key-change loop widened to C8h | a turn with no key after one held (the loop would note a code past 7Fh) |
| screens-9.md | 2: screen.rs's per-call row count (a glyph of height 0) | a check of the shipped fonts (unreachable?) or a case |
| startup.md, casting.md | 2 not applied (9DAEE's build number; 7CBA1's repeated line) | unique context |

**Spot check of fin-B..H's arguments** (one or more each): fin-B's Gen
show_mouse holds, more strongly than stated (8C5C9 itself shows the
mouse on enter, textfield.rs:136/140); fin-C's 6CB53/A0024 fall-throughs
and fin-D's equivalents hold (the same port, the same arguments); fin-F's
9E1A1 flag holds (fall.c: the one call `FUN_0009e1a1(0xff00,0)`); fin-E's
flicker bounds hold for the game, not only the scene (C5200, xninit.rs
`noise`, fills C4100 with `rng() & 0xFF` once at start);
fin-H's frame guards are equivalent against the original only, and the
doc says so. **Weak, from older rounds** (each argued only for the test's
conditions): screens-9's 3EEE0 memset ("the stack's record is all zero
at each case's start"), routing-2's `while` -> `if` in 6B376 (true of the
test's 12B136, not of the Engine's fed one), damage-terrain's 8000h move
("inside the same climate run"). Remaining 3.

## Checks

On 77b5624 (`target/audit7/checks.sh`, one after another):

- **`cargo clippy --release --all-targets`:** crate exit 0, 0 warnings;
  view/ exit 0, 0 warnings.
- **`LEAKCHECK=1 JOBS=3 tools/test_all.sh`:** exit 0, **267 binaries, 0
  failed** (1496 s).
- **`tools/faultcheck.py`:** exit 0; 156 files with fault lines, **154
  compared, 0 uncompared**; sosdigi and xninit carry no digests, as
  before.
- **Defaults inventory:** every turns / engine_* binary passes.

After this round's fixes (612506d): the touched tests (automap,
engine_intro, engine_screens, engine_noteedit, engine_routes,
engine_routes2, engine_generate, engine_create, engine_quiz, engine_automap,
townmap) pass; `LEAKCHECK=1 FULL=1 tools/quick.sh automap ...` exit 0
(gen_automap byte-identical); `LEAKCHECK=1 test_all.sh` on 9 of them: 0
failed; clippy exit 0, 0 warnings; the inventory 44 addresses.

## Whole turns

tests/turns.rs: **1177 turns in 23 blocks**, all matching (MATCHING
unchanged: `[64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56,
83, 116, 16, 17, 60, 50, 84, 40]`), in the leak suite and the inventory's
run.

## Stand-ins that remain

| Stand-in | Allowed? |
|---|---|
| A2504 (HMIDRV.386's start: the digital driver isn't emulated) | Yes: hardware, noted stubbed |
| 12B136 (int 33h's mouse read) | Yes: hardware, noted stubbed |
| scanf's float conversions | Yes: noted unreachable (no format the game passes) |
| documented equivalent mutants | Yes, each argued (three weak ones above to firm up) |
| CE8A0 by default in the Engine | Not yet: a hardware read, but unnoted (Remaining 1) |

## Remaining

1. **CE8A0 in the Engine.** `ControlsHooks::mouse_get` for `Defaults`
   (engine.rs) answers it by address. Either note it as the hardware read
   it is in the Engine (as CE88D; coverage_notes.tsv's kinds have none
   for "tested against the original, stubbed only in the Engine": add
   one, or keep it in the inventory's hardware list by name), or run
   `xninit::mouse_get` with an int 33h answer that keeps the bytes.
   Files: src/engine.rs, tools/coverage_notes.tsv or
   tools/defaults_inventory.sh, tests/engine_routes.rs.
2. **The old survivors outside last-4's list (about 21)**, by the table
   under "Mutation state". Rounds, disjoint:
   - **R-a: the building's automap** - rerun automap.rs's area-2 mutants
     against `turns` (block 18) and `automap`; aim a case if turns misses
     any. Files: src/automap.rs (mutants only), harness/gen_automap.py,
     tests/automap.rs, docs/rounds/automap-2.md.
   - **R-b: sosez's paths** (audio-5: the rewind after a stop, the lock
     list, A2941) - synthetic songs as gen_songjump, or a proof over
     MIDI.BSA. Files: harness/gen_sosez.py, tests/sosez.rs, src/sos.rs
     (mutants only), docs/rounds/audio-5.md.
   - **R-c: the Engine adapters' leftovers** - Custom's drawing hooks and
     the name's 0Eh, enginecast's paper_doll, 68B1B's route with sound
     on, apply_input's C8h loop, the two unapplied mutants. Files:
     tests/engine_create.rs, tests/engine_routes.rs, tests/turns.rs (no
     change to MATCHING), src/enginequiz.rs / enginecast.rs /
     enginestart.rs / engine.rs (mutants only), docs/rounds/chargen-5.md,
     casting.md, hwlibs.md, wholeframe-13.md, startup.md.
   - **R-d: screen.rs's glyph of height 0** - check the shipped fonts
     (unreachable?) or aim a case. Files: harness/gen_glyphs.py,
     tests/glyphs.rs, docs/rounds/screens-9.md.
3. **Three weak equivalence arguments** to make hold for the game, not
   the test (or to catch): screens-9's 3EEE0 memset, routing-2's 6B376
   `while` under a fed 12B136, damage-terrain's 8000h move. Fits R-c
   (6B376) and R-d (3EEE0, 8000h: harness/gen_boxopen.py,
   gen_burial.py).
