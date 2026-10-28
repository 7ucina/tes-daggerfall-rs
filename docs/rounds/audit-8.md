# Audit 8: master after audit-7's rounds, against the definition of done

Master at d410413 (audit-7 and its rounds fin2-a..fin2-f merged). Every
number below was measured again on this tree; the small items found
were fixed here (commit 4a92dac, "Fixed here").

**Verdict: DONE** (with this round's fixes merged). Coverage, the
traces, every note, the defaults inventory, the checks and the turn
blocks hold; audit-7's list is closed; the fresh survivor sweep found
three old survivors no audit had listed, and this round caught two and
argued the third equivalent. Nothing is left open.

## Audit-7's remaining list

| # | Item | Closed by | Evidence |
|---|---|---|---|
| 1 | CE8A0 answered by default in the Engine | fin2-e | CE8A0 runs `xninit::mouse_get` (it was a real bug: the details screen divided the file's sensitivities by 6 again on every visit); not in this inventory (below); `engine_mouse`'s two tests, 9 of 9 mutants caught |
| 2, R-a | a building's automap (~6) | fin2-a | automap-2.md: 18 of 18 area-2 mutants caught (gen_automap's `building` block, 16 cases) |
| 2, R-b | sosez's stop, lock list, A2941 (~6) | fin2-b, fin2-f | audio-5.md: the eight caught by gen_sosez's aimed run; lock()'s steal branch (found by fin2-b) reached by two more runs, 25 of 28 caught, 3 equivalent |
| 2, R-c | the Engine adapters' leftovers | fin2-c | fin2-c.md: 12 of 13 caught, enginecast's `paper_doll` unreachable (checked here, below) |
| 2, R-d | screen.rs's glyph of height 0 | fin2-d | screens-9.md: unreachable - the font height's one writer (checked here, below) |
| 3 | three weak equivalence arguments | fin2-c (6B376), fin2-d (3EEE0, 8000h) | all three now caught by aimed cases rather than argued |

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes` (exit 0), the
library row split off by module (`lib`):

| | routines | KB | tested | modelled | stubbed | dead | unreachable | left |
|---|---|---|---|---|---|---|---|---|
| game code | 2298 | 574.5 | **94.6%** (2142) | 0.1% (1) | 0.6% (11) | 4.6% (142) | 0.1% (2) | **0** |
| libraries | 758 | 98.5 | 39.0% (254) | 3.3% (26) | 15.5% (94) | 9.8% (73) | 32.4% (311) | **0** |
| XnGine | 358 | 81.1 | **97.5%** (325) | - | 2.4% (31) | 0.1% (2) | - | **0** |

`ported`, `exercised`, `hooked` and every `none-*` class are empty -
unchanged from audit-7 (no round since ported or noted a routine).

## Every generator traced, at full case count

`target/audit8/trace_all.sh` (not committed) runs regen_check's 255
generators through `tools/trace_reach.py` at full case count, 5 at a
time, 2400 s each and 9000 s for `turns`, `spellshop` and `vid`. **All
255 finished, exit 0**; the long ones: turns 2959 s (1353 routines),
spellshop 2548 s (111), vid 2391 s (80, under the cap this time). The
union: **2792 routines run** under some differential test (as at
audit-7: the rounds since added cases, not routines).

**Every routine counted tested runs in some trace** (2721 of 2721).

## The notes, checked

All of them against the fresh traces (`target/audit8/notecheck.py`):

- **Dead (217) and unreachable (313): none runs in any trace.**
- **Inline (248): every one runs in its own TEST's generator's trace.**
- **Stubbed (136) and modelled (27):** 71 run in some trace (the 27
  modelled start-up routines and the 44 stubbed ones some generator lets
  run - the sound drivers' set-up, int 33h's, the heap's non-DOS/4G
  arms - as audit-7 read them); the rest run in none.

## Engine defaults

`tools/defaults_inventory.sh` over tests/turns.rs and every engine_*
test (all pass, exit 0): **43 addresses, 36 by default and 7 `noop`**
(audit-7: 44, after its fixes). CE8A0 is gone (fin2-e) and nothing is
new: the 43 are audit-7's 44 less CE8A0 (12A230 12B47E 12B49E 13A52
142764 143700 149EF8 152B00 152BA8 152C40 24AB1 26904 2B5EF 3A3CE 3AF3F
3EC2A 3EDF4 3F09F 3F358 425F2 50069 51B3E 51DCF 7B222 7CA1F 7EC8F 7EF20
9DB11 A0040 A2504 C0580 C7F00 CDD81 CE88D CE8B2 CE8C4 by default; 3B0B4
69B0E 69B53 994F0 9957D A1023 A277F `noop`; A0040 both), each as audit-7
classed it: hardware/extender noted `stubbed`, the shut-down and fatal
box, or a screen shown only when a front end feeds input. `tools/silent_hooks.py`: 0 silent; `--stores`: the same
two model stand-ins (`FrameHooks::stale`, `FlcHooks::dac_read`).

## Checks

On d410413 (`target/audit8/checks.sh`, one after another, alongside the
trace):

- **`cargo clippy --release --all-targets`:** crate exit 0, 0 warnings;
  view/ exit 0, 0 warnings.
- **`LEAKCHECK=1 JOBS=2 tools/test_all.sh`:** exit 0, **268 binaries, 0
  failed** (1870 s; engine_mouse is the new one).
- **`tools/faultcheck.py`:** exit 0; 157 files with fault lines, **155
  compared, 0 uncompared**; sosdigi and xninit carry no digests, as
  before.
- **Defaults inventory:** every turns / engine_* binary passes.

After this round's fixes (4a92dac, `target/audit8/fixchecks.sh`):
`tools/quick.sh viewobj engine_routes` exit 0 (gen_viewobj regenerated
the same); `LEAKCHECK=1 FULL=1 tools/quick.sh viewobj` exit 0
(byte-identical under the leak check); `TESTS="viewobj engine_routes"
LEAKCHECK=1 tools/test_all.sh` exit 0, 2 binaries, 0 failed; clippy exit
0, no warnings.

## Whole turns

tests/turns.rs: **1177 turns in 23 blocks**, all matching (MATCHING
unchanged: `[64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56,
83, 116, 16, 17, 60, 50, 84, 40]`), in the leak suite and the
inventory's run. (automap-2.md's note that block 9 fails at turn 38 is
stale: block 9's ratchet is 39 and the suite passes.)

## Mutation state

A fresh sweep of every round doc (`target/audit8/survivors.py`: each
paragraph that leaves a mutant alive with no word settling it, then
every "not reached" / "N missed" line read in context) finds audit-7's
list closed and three survivors no audit had listed:

- **engine3d-3's xnanim op 9 clear** (+10h bit 15 with b+1 0): "not
  reached". **Fixed here**: gen_viewobj's last 8 aimed cases run a
  creature whose script is `9 b; 3 f 1; 4 10h` with the flag set (b+1 0
  four times, then 1, 80h, FFh); the original clears the bit; 5 mutants
  of op 9 caught by viewobj. The first 904 lines are unchanged.
- **wholeframe-11's 3FDD2 distance pinned at 400h** (the Engine's route
  to guards::wander): "no person in the turn blocks meets the
  stand-still terms". **Fixed here**:
  `engine_routes::audit8_a_near_person_stands_still` (distance BFh under
  the stand-still terms: the person stands, one more standing, its
  look's low bits 5); pinned at 400h or C0h, caught.
- **wholeframe-9's 234EB answer on a fault** (`unwrap_or(0)` -> 10h):
  "no case faults inside 234EB". **Equivalent**: walk_move gives None
  only at a latched fault or a bound stop, after which the run is
  stopped as at a fault (the guard gives None, later writes undone), so
  the turn ends with the fault's state whatever the answer.

Everything else in the docs is caught, argued equivalent, or shown
unreachable on the game's data (the ones audit-7's table and last-4
collected, and the older "not reached" lines - 78566's stale word, the
sscanf far step, the FLC trims, the dead fault-only guards - each with
its argument where it is). **Open survivors: 0.**

**Spot check of fin2-a..f's arguments** (each read against the code or
the image):
- fin2-c's `Casting::paper_doll` unreachable: holds. `Casting` is built
  only in enginecast (cast, tick) and enginetime's 65C38; effect::cast_
  never calls start; start_ runs from strike_cast_ (only through
  damage.rs's `Eff`) and start_held (only inside `RealInv`).
- fin2-d's height-0 glyph: holds. Every occurrence of 0012DA44h in the
  image decoded (`target/audit8/font_h.py`): 54 reads and one write,
  `mov [12DA44], eax` at 12DB79 (screens-9.md says 12DB7A, the
  operand's byte - same instruction).
- fin2-e's DX: holds (`dis.py CE8A0 CE8B2`: `push edx; int 33h; pop edx;
  mov [edx], cl; pop edx; mov [edx], bl`).
- fin2-f's three equivalents: hold. lock() returns before the steal
  unless t is muted (+20h bit 10h) and nothing in the robbed loop
  unmutes t, so the 6Ch to t is a no-op; t is in its own group, so the
  group loop rewrites t+7Bh with the same record's channel.
- fin2-a (no arguments: 18 of 18 caught) and fin2-b (all caught but the
  steal branch, then fin2-f's).

## A building's kind 2Bh with its own model (fin2-a's question)

fin2-a found that a kind-2Bh object with its own model (+1Dh) makes the
original's automap fall through into kind 6's code, overwrite the list's
count and pointer, and fault on the next frame (the port matches).
**No shipped building can do it, whatever its data:**

- 84A7C is the only code that makes a kind 2Bh (`target/audit8/kind2b.py`:
  every routine's `mov byte [reg], 2Bh`; the other three, 4A231 and the
  library's B84B0/B8625, write a '+' character). It builds over a fresh
  object 8DB21 zeroes and sets +3, +7, +0Bh, +0Fh, +13h, +1Fh and the
  section from +47h - never +1Dh.
- The one +1Dh store on a 2Bh is 84F8F's on a building's outside (+1Dh
  = the section index: nonzero from a block's second building on).
- In a building, the camera's parent is that outside (871FA moves the
  player into the object with the record's id), and 27035 walks only
  the parent's descendants: the inside (84A7C on the outside, +1Dh 0),
  the people, doors, markers and lights. 83EDF's kind-6 code returns at
  `+1Dh == 0`.
- In the original, turns block 18 (a house's automap) gives 83EDF
  exactly that on all 13 frames: area 2, the camera's parent kind 2Bh,
  one kind-2Bh child with +1Dh 0 (`target/audit8/probe_2b.py`, a hook at
  83EDF on gen_turns).

Noted in automap-2.md.

## Fed-input sweep

`target/audit8/inputhooks.py` lists every Engine-side input hook (mouse,
key, press, release, poll, wait, button, cursor...) whose body doesn't
present a frame, read the mouse through the feed, or let a key go: 33,
the same as audit-7's 30 under a wider name match (the extra three are
`Quiz`/`Intro`/`Custom` `cursor`/`show_mouse` forwards that only draw the
pointer). None is a loop: the key/pressed hooks read the scan table
(`input::down`, `key_pressed`, `textfield::last_key`), the pointer
hooks draw, the pick lists poll once a frame, frame.rs's `ByCall` hooks
go to `Defaults::answer` (none of their addresses in the inventory but
41D27, which the Engine doesn't reach - its `Screens` twin lets go). The
only Engine change since audit-7's sweep, fin2-e's int 33h 1Ah/1Bh
answers, is no input loop. Nothing found.

## Stand-ins that remain

| Stand-in | Allowed? |
|---|---|
| A2504 (HMIDRV.386's start: the digital driver isn't emulated) | Yes: hardware, noted stubbed |
| 12B136 (int 33h's mouse read) | Yes: hardware, noted stubbed |
| CE88D (int 33h 1Ah, the speeds set) | Yes: hardware, noted stubbed; the Engine keeps the speeds for CE8A0 |
| scanf's float conversions | Yes: noted unreachable (no format the game passes) |
| documented equivalent mutants | Yes, each argued |

## Remaining

None against the definition of done. STATUS.md's "Known debts" (the
digital driver not emulated, dagger-view's conveniences, the harness's
limits) stay as the record of where the port is a stand-in by design or
the tools have limits; each stand-in is noted and allowed above.
