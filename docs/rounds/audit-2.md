# Audit 2: coverage, the Engine's stand-ins, the full checks

Measured on master 9e64f77 (items part 2 merged). No porting; the one code
change makes typing and xninit compare state on their fault lines.

## Coverage (`tools/coverage.py --classes`)

| | reach audit (reach.md) | now |
|---|---|---|
| game (below C0000h, libraries included), tested | 1773 routines, 70.7% of bytes | **1978, 79.0%** (532 KB of 673 KB) |
| game, ported without a test | 45 | 44 (7.7 KB) |
| game, hooked (reached by address) | 249 | 204 (33.8 KB) |
| XnGine, tested | 250, 50.7% | **273, 54.9%** |
| XnGine, hooked | 54 | 55 (34.6 KB, of which ~30 KB the three unrolled runs 12F9E0/14501C/140A28 ported inline) |

**Reachable but unported game code** (excluding lib and XnGine; hooked +
reached + table + linked): **339 routines, 46.8 KB** (142 hooked, 197
unported), down from 542 routines / 103 KB. The libraries are unchanged
(62 hooked, 295 reachable unported, 29.5 KB upper bound).

## The original's play, traced (`tools/trace_reach.py`)

Sessions: turns (all 12 blocks), creation (whole character creations),
gameinit, newgame (300), frame (300), frame2 (300), mainloop (300). The
original ran **1189 routines** (1049 at the reach audit, which had no
creation session). Of them 1035 are ported (1013 tested); **154 are not**,
47 KB, of which 30 KB are XnGine's three inline-ported unrolled runs.
Without those: **game 49 routines / 7.6 KB, libraries 60 / 5.6 KB, XnGine
42 / 4.0 KB.** (Reach audit: game 71 / 18 KB.) Every routine the original
ran is inside the static reach set except the 2-byte SOS stub 9DEB4 found
last time.

The largest unported routines that ran: qcom.c's debug window 2B5EF
(1480, stubbed on both sides by design), main.c 10010 (587, start-up),
jmem.c 6A319 (562, the profiling marker), question.c 51B3E (the pflc film
player's caller, 443), spells.c 3946E/3978C/39C09/39635/395AA (the
spellmaker's lists, 1.1 KB together), sky.c 34F3F (254), text.c 3F181
(221), quests.c 4BCFA (189), mplace.c 2631D (179), automap.c 28ED1, and
XnGine CD53C (1598: the hurt sieve's caller), 152B00/152C40 (sound,
hardware), 13ED23..13EF27 and 158978..158A90 (small span/terrain
helpers).

## Engine defaults inventory

`ENGINE_DEFAULTS` over turns.rs and every engine_* test (26 binaries,
`--no-fail-fast`, all pass): **36 addresses** (32 at defaults-8; the
newer rounds' code reaches a few more). Classified:

| Class | Addresses |
|---|---|
| hardware, stubbed on both sides (11) | 12B47E, 13A52, 152B00, 152C40, 2B5EF, 6A319, C7F00, CDD81, CE88D, CE8B2, CE8C4 |
| VGA page clear over game code (1) | A0040 |
| boxes and players shown only under a feed (5) | 3EC2A, 3F09F, 3EDF4, 7CA1F, 51DCF |
| left by design (3) | 4F3F6 (scene info screen), 7EC8F (hot boxes without texts), 922F6 (an open container's window) |
| creation's front-end steps the Engine leaves to its own set-up (7) | 3AF3F (the new game's movies, from intro::new_game), 3B1D6, 3F181, 3F358, 425F2, 51B3E, 3A3CE (the restart after a death, from mainloop::restart) |
| automap (3) | 12B2D3, 12B2EB, 26904 (the Engine's key route) |
| **unowned (6)** | 4B796 (ongoing::room_notice's callee), 60430 (equipmisc::guild_stock's), 82487 (engineequip route), A0024 (equipmisc::free_inventory's, a library call), A2504 (vid::start_sample's, SOS start sample), 97101 (enchanting::run's) |

## Full checks

- **LEAKCHECK suite** (`LEAKCHECK=1 tools/test_all.sh`): **241 binaries,
  0 failed** (1585 s).
- **faultcheck, all vectors:** 141 files with fault lines; **139 fail when
  their fault lines' state is perturbed** (state compared), **0 pass**. Two
  are reported `no-digests`:
  - **sosdigi** (190 lines): correct as is. A2460/A2687 fault on their
    first access, the sample's flag byte past the top of memory, before
    any write, so there is no state to compare beyond the outcome.
  - **xninit** (13 drawers lines): its values are 5-6-digit addresses,
    which faultcheck doesn't perturb. Checked by hand: changing one fault
    line's drawer value now fails the test (see below).

### The six files the last audit couldn't verify

- **fog, weapon, ambient:** their fault lines do compare state, as runs of
  raw bytes printed as hex; faultcheck only changed 8-digit tokens.
  `tools/faultcheck.py` now changes the last digit of any run of 8+ hex
  digits; all three fail when perturbed.
- **typing: a real gap, fixed.** Its fault lines carried only the
  emulator's message and the test mapped every fault and hang to the word
  "fault", so nothing after a fault was compared. gen_typing now prints a
  fault's answers so far, mouse count and the four state digests (memory
  as the fault left it); the test computes the same from the port's
  rolled-back state (`m.faulted() || m.latched()`). 17 fault lines
  regenerated with state, the other 383 byte-identical; all 400 match.
- **xninit: a real gap, fixed.** The drawers test returned before
  comparing on fault lines, though the generator wrote the values; it now
  compares them (all 13 match).
- **sosdigi:** nothing to compare (above).

## Commit

a54f04c: tests/typing.rs, harness/gen_typing.py, tests/vectors/typing.txt,
tests/xninit.rs, tools/faultcheck.py.
