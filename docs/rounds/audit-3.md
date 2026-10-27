# Audit 3: coverage with evidence, every generator traced

Master e15699b (services part 2 merged). Measurement and tool fixes only:
no port code changes; two doc comments fixed so coverage sees their
routines (sky.rs's misplaced `route` doc over 34F3F, damage.rs's CD53C).

## What changed in the tools

- **`tools/coverage_notes.tsv` (new).** The routines the doc convention
  (a doc comment opening with the routine's address) can't show, each with
  its evidence: ADDR, KIND, PORT (`module::fn`), TEST, WHY. `coverage.py`
  refuses to run if a TEST file, a `fn` it names, or a PORT `fn` doesn't
  exist. Kinds:
  - `inline` (counted tested): ported inside a tested caller's port. Each
    entry's TEST is a generator whose trace (below) shows the original
    running that routine for real: 39 entries (world-2's walk visitors,
    the library routines inside stdio/printf/cstring/clib/heap/random/
    xninit, pow and the FISTP chop).
  - `modelled` (26): the C runtime's start-up and the memory checker's,
    modelled as a whole by `boot::boot` and compared by `tests/boot.rs`
    (gen_boot traced running every one of them).
  - `stubbed` (1): exit 9DB11, the port's exit hook on both sides.
  - `dead` (139): see "Dead code" below.
- **Spans in doc comments.** A doc comment opening with `AAAAA..BBBBB:`
  cites every routine inside the span. spell.rs's `3937B..3988A` (the
  seven cost formulas through the jump table at CAF24) was the case:
  3946E, 3978C, 39635, 395AA and 396C0 now count (15 routines in all).
- **`--traces DIR` and a new class `exercised`.** DIR holds
  `tools/trace_reach.py` output per generator (`NAME.txt`). A routine that
  isn't cited as a port but that the original runs under generator NAME,
  whose `tests/NAME.rs` compares the port with that run, is `exercised`:
  the port reproduces whatever of its effects that test compares (inside
  a caller's port, usually uncited). `--why` adds a fifth column with the
  evidence (the note's test or the generator); without it the listing
  keeps the four columns `tools/rawrefs.py` reads.
- **`tools/trace_reach.py` fix: stubs aren't runs.** A generator's stub is
  a code hook at the routine's address, so the routine's first block
  starts before the stub takes over and the old tracer recorded it as
  run. It now skips addresses the emulator has a stub for (`Emu.hooks`):
  an undercount for a stub that sometimes lets the routine run, never a
  false "ran". (The first full trace of this audit had the bug: 6BA50,
  stubbed by gen_services, showed as run.)
- **sky.rs:** `route`'s doc comment sat above `minute`'s, so 34F3F's
  opening line wasn't an opening. Moved; 34F3F counts again.

## Every generator traced

`target/audit3/trace_all2.sh` (not committed; it is regen_check's list
through `tools/trace_reach.py`, cases capped at 100, 6 at a time, 900 s
each): 241 generators. 236 finished; automap, gameinit, turns, view and
xnworld hit the 900 s cap with partial traces (539, 270, 844, 545, 374
routines). Union: **2573 routines (650 KB) ran under some differential
test.** None of the 139 dead routines is among them.

Every inline/modelled note was checked against these traces: its named
test runs it (66 of 66; 9DB11 is stubbed by design). Seven notes first
named a test that doesn't run the routine and were moved to one that does
(A988B dungeonblock, A9878 audiodrv, B36E0 gameinit, A1416/A1439
disktables, 8ECEE/8EDB8 saveload); 2FE02 (30F39's visitor) runs under no
generator, so it isn't noted.

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes [-v --why] --traces DIR`

| | audit-2 | now (no traces) | now (with traces) |
|---|---|---|---|
| game: tested | 1978 / 79.0% of bytes | 2116 / 82.8% | 2116 / 82.8% |
| game: modelled + stubbed | - | 27 / 0.5% | 27 / 0.5% |
| game: exercised | - | - | 170 / 2.3% |
| game: dead (confirmed) | (117 in reach.md, not marked) | 139 / 3.9% | 139 / 3.9% |
| XnGine: tested | 273 / 54.9% | 275 / 56.9% | 275 / 56.9% |
| XnGine: exercised | - | - | 52 / 40.9% |

(The game's 3056 routines, 673 KB, include the libraries; percentages are
of bytes.) Of master's gain since audit-2, 3.2 points are the rounds
merged since (custom classes, quests, items, services, start-up, the
save/load and house blocks, defaults 4-9, UI support); 0.6 are this
audit's notes and spans.

Split by part (with traces):

| | routines | KB | tested | exercised | modelled/stubbed | dead | left |
|---|---|---|---|---|---|---|---|
| game code (no libraries) | 2298 | 574 | 91.6% | 1.1% | - | 4.5% | 2.5% (14.4 KB) |
| libraries (C runtime, SOS) | 758 | 99 | 31.5% | 8.9% | 3.3% | - | 50.9% (mostly never reached) |
| XnGine | 358 | 81 | 56.9% | 40.9% | - | - | 2.2% |

XnGine's exercised 40.9% is almost all the three unrolled runs 12F9E0
(13.5 KB, runs under gen_water), 14501C (10.2 KB, gen_bankscreen) and
140A28 (6.1 KB, gen_automap), ported inline; plus 14B1E0 (gen_modeltest).
CD53C (the hurt sieve, `damage::hurt_overlay`, tests/overlay.rs) was
uncited only because its doc comment opened "XnGine's CD53C:"; reworded,
it counts as tested.

**Game code left (unported, not run under any test): 122 routines, 14.4
KB**, largest first: qcom.c 2B5EF (1480, the debug window, hardware on
both sides) and 2BBBC; kludge.c's live leftovers 4579D/45FFB/45EB1 (from
the new game's 3B1D6) and its key table entries 44EFD/44F5C/45B41/45B60/
45B7F/45C6B (reached through CAE1C from 44E89); automap.c 290DD/297BA/
29670/295BE/292C5; sheet.c (13, 1.2 KB, table-reached); career.c 255B7..
(905); parse.c (16 small table handlers); talk.c (13); logbook.c 6B130/
6B24F/6B072; camera.c 13AB6/13A52 (screenshot, hardware); question.c
51B3E (the film); click.c, icons.c, custom.c leftovers; support.c 7EF86
(DPMI) and 7D62B; inpstr.c 8C2D7; quests.c 4BCFA/4CB5D; maplogic.c 880F8.
Full list: `coverage.py --classes -v --traces DIR`, classes hooked and
none-*.

**Exercised game code (93 routines, 6.4 KB)** is the next annotation
pass: intrface.c (9), main.c (3), support.c (7), spells.c (2), options.c
(8), generate.c (7), loadsave.c (3), custom.c (9), parse.c (4) ... Each
runs under a passing differential test; most are probably ported inline
and only need a citation (or a note) after a reading of the port.

## Dead code (139 routines, 26 KB)

`target/audit3/deadlist.py` is `tools/rawrefs.py`'s test printing the
verdicts: every 4-byte value and E8/E9 rel32 in the image (after the LE
fixups).

- **114** of the listing's unreached game routines: 80 with no reference
  anywhere, 34 referenced only from other unreached routines (profile.c
  10, support.c 10, kludge.c 8, tavern.c 6, text.c 5, note.c 15, and
  small clusters; reach.md had 117 with three since found live or ported).
- **note.c (all 36 of its routines are dead).** Its entry 4D402 has no
  reference anywhere; its handler table 185148..1851F0 is named only by
  4D402 (other code naming addresses just below it names strings, not the
  table); every call into the rest of note.c comes from note.c itself.
  The notebook has no way in from the shipped game.
- **kludge.c: debug code dead, the rest live.** Dead: 44E20, 44E52, 44F85
  (no reference), 4504D (the "Deathstroke Bunwun" debug character, called
  only from 44F85), 4596E and 45AED (only from 4504D), 45C9D, 45CF5 (no
  reference). Live: 4579D (from 3B1D6, which the new game 3A3CE calls)
  with 45FFB/45EB1 below it, and the table handlers 44EFD, 44F5C, 45B41,
  45B60, 45B7F, 45C6B (the table at CB00C, read by CAE1C, which the ported
  pick-popup answer 44E89 calls).
- **world-2's finds**, confirmed: 2F62C, 41455, 622EB, 684E9 (no
  reference), 6243B (only from 622EB). They were "hooked" because the
  port and generators name them.

## Engine defaults inventory

`ENGINE_DEFAULTS=FILE` over tests/turns.rs and all 25 engine_* tests
(`cargo test --release --no-fail-fast`): all 26 binaries pass; **46
addresses** answered by default (36 at audit-2). The rise is the Engine
now quitting for real (start-up round): the shut-down reaches 12 more.

| Kind | Addresses |
|---|---|
| hardware / extender, by design on both sides | 12B47E, 13A52 (screenshot), 152B00, 152C40, 2B5EF (debug window), C7F00, CDD81, CE88D, CE8B2, CE8C4, A0040 (VGA clear), 7EF20 (DPMI) |
| the shut-down's by-address calls (startup.md: XnGine's shut-downs, mouse, region, sound, console) | 12A230, 142764, 143700, 149EF8, 152BA8, 68B1B, 86314, C0580, 9DA1C, 9DAEE, 9DB11 |
| boxes and players shown only when input is fed | 3EC2A, 3F09F, 3EDF4, 7CA1F, 51DCF |
| creation's front-end steps | 3A3CE (restart), 3AF3F, 3B1D6, 3F181, 3F358, 425F2, 51B3E, 4F3F6 |
| automap | 12B2D3, 12B2EB, 26904 |
| jmem's check's by-address calls | A29BA (the video buffer's check), CE8D5 (XnGine's mark) |
| **ported but not routed on this path** | 6BA50 (the bank's frame, bankscreen.rs) and 7DDC9 (the yes/no box) from `services::yes_no`; 922F6 (the item window, invwin.rs) from `uisupport::open_container`; 7EC8F (four-argument calls); A2504 (VID's start sample with sound off) |

## Checks

- **Full LEAKCHECK suite:** 251 binaries, 0 failed (1230 s).
- **faultcheck on all vectors:** 148 files with fault lines; 146 fail when
  their fault-line state is perturbed, 0 pass. sosdigi and xninit carry
  no digest tokens (as at audit-2: sosdigi has nothing to compare,
  xninit's test compares values by hand).
- **Engine inventory run:** 26 binaries, all pass.
