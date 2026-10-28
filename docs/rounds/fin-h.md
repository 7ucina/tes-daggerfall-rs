# fin-H: the screens' and pictures' old survivors; coverage.py's notes

Row H of audit-6's round table: the old mutation survivors of screens-2,
pictures, wholeframe-12, defaults-7, automap-2 and routing-5 (23 in all),
and item 6 (coverage.py let its static rule override a note).

## Item 6: a note wins over the static rule

`tools/coverage.py` classified a routine `tested` whenever it was ported
and reached from a generator's routine through ported calls, before
looking at its note. Now a `dead`, `stubbed`, `modelled` or `unreachable`
note decides first (an `inline` note still counts as tested). Ten
routines move, not audit-6's eight: its eight (48D21 dead; 50069, A2504,
CDD81, 12B136, 15FCA7, 15FDAA, 15FE6F stubbed) and two more that some
trace runs but whose notes say they are stand-ins - CE88D (int 33h's
sensitivity, stubbed) and B3525 (the near heap's DPMI blocks, modelled).

`coverage.py --classes` after (exit 0): no routine in `ported`,
`exercised`, `hooked` or any `none-*` class.

| | tested | modelled | stubbed | dead | unreachable |
|---|---|---|---|---|---|
| game, before | 2400 (86.6% of bytes) | 26 | 103 | 214 | 313 |
| game, after | 2396 (86.4%) | 27 | 105 | 215 | 313 |
| XnGine, before | 331 (98.2%) | 0 | 25 | 2 | 0 |
| XnGine, after | 325 (97.5%) | 0 | 31 | 2 | 0 |

## The survivors

23 survivors: 14 now caught, 6 equivalent, 2 unreachable on the game's
data, 1 open. Each "caught" was rerun here with `tools/mutate.py` (lists in the
commit messages' order: picture, savescreen, sprite, invwin, townmap,
automap, frame / framemisc).

| Doc | Survivor | Now |
|---|---|---|
| screens-2 | image.rs C0700's quotient at exactly 7FFFh | caught (sprite; aimed by e6a1652) |
| screens-2 | image.rs CDB7A's literal end `>` vs `>=` | caught (sprite; e6a1652) |
| screens-2 | image.rs CDB7A's counts' high half (a height-0 frame) | caught (sprite; e6a1652) |
| screens-2 | image.rs 7D19B's `sar` vs `shr` | equivalent: only bits 8..23 of the product are stored (e6a1652) |
| screens-2 | invwin.rs `sprite_of`'s garbage taken as drawn | unreachable on the game's data, below |
| pictures | 1362CF's atlas end `>=` vs `>` | caught (picture, aim block 9) |
| pictures | 135EAB's path copied with its NUL | caught (picture, aim block 10) |
| pictures | 135FCF's skip `& 0xFFFF` vs `& 0xFF` | unreachable on the game's data, below |
| pictures | `code != 0` vs `!= 1` before the drawer patch | equivalent, below |
| wholeframe-12 | 7B222's save picture freed when 0 | caught (savescreen, aim block 1) |
| defaults-7 | leftbehind.rs width 136h vs 135h | equivalent, below |
| defaults-7 | logbook.rs gather's width 0 vs 1 | equivalent, below |
| automap-2 | townmap.rs 2839E's word test as a byte | caught (townmap, aimed cases) |
| automap-2 | townmap.rs the stale mouse not cleared | caught (townmap, aimed cases) |
| automap-2 | automap.rs the slice up at exactly -C00h | **open**, below |
| routing-5 | frame.rs the spellmaker adapter's 3EC2A, 7D24F, 39C09, 12B49E, 7D62B | all 5 caught (frame; the vectors as they stand) |
| routing-5 | frame.rs the guards around 37014, 2118B, 4C242 | 3 equivalent, below |

**invwin.rs's garbage arm (unreachable).** C0700 runs into garbage on a
16-bit quotient past 7FFFh, a zero divisor, or a column whose code skip
passes 7Fh (a source pixel scaled to some 34 pixels or more). Its two
callers in the window draw a real texture record: 93DCB a mark at its
own size (a scale of exactly 1), 93A6A an item's picture through 7D19B,
which only shrinks (a scale of at most 1) unless a side is 0 or 8000h
and up. `tools/texture_facts.py` over every shipped TEXTURE file: no
picture has a width of 0 with a height, nor a side of 300h or more (the
four 3BFh-wide records of TEXTURE.436 have height 0: 7D19B gives a width
of 0 and C0700 stops before dividing). So the quotients stay at most
100h, every column is one pixel wide, and a step is never below 1. The
window's cells lie on the screen, so the clip's divisions divide 0. An
aimed case would need the original to run into its garbage, an outcome
the screen test has no comparison for.

**135FCF's skip (unreachable).** The skip is used only after a row is
scanned without finding a 0 before its last byte. `tools/texture_facts.py`:
all 7 records wider than 100h (TEXTURE.284 #20-22, animated, scanned on
their first frame as 13641D lays it out; TEXTURE.436 #0-3) have a 0
early in their first row, so the scan stops there. At width 100h or
less the two masks differ only for a width of 0, whose rows scan
nothing.

**The drawer patch's `code != 0` (equivalent).** Only 15C274's refusal
writes a code of 0 (a pool address is never 0 or 1), and the refusal
sets [132F58] - texture::FAILED, the same byte - which makes every later
135D00 return 0 at its start. Only 135E39 clears it, and it clears the
record table with it: the refused header is never reached again.

**The notices' widths (equivalent).** leftbehind.rs's notices (3D412
with flags 0, width 136h) and the logbook's gathered messages (4A748,
width 0, through 3E7D7 with flags 0) both pass flags 0: 3D9B1 then
returns the expanded text before the width is read (`text::format_record`,
`flags & 0xFFF7 == 0`).

**The slice up at -C00h (open).** gen_automap's 8 new cases (own stream,
the town start) put the slice exactly at -C00h or C00h and press one
slice button in turn; the down edge's mutant is caught, the up edge's
is not. None of the 8 cases logs the click sound 69938, so their presses
seem never to reach the button loop (26904 runs a handler only while
[12AC00] & 3 is set at the loop's test). Why the scripted mouse doesn't
land there was not found in this round; the up-edge case needs it.

**The frame's three guards (equivalent).** Each turns a fault inside
37014 / 2118B / 4C242 into the frame's end. Without one the frame runs
on past the fault - but the Machine has stopped: the outermost guard
puts back every write made after the stop (Machine::note_write's
journal) and gives None, the call logs drop every call after it
(`common::log`, the frame test's `Rec::log`), and the fatal box does
nothing once stopped. gen_frame already aims a fault inside each (the
spellmaker's record at the top of memory, the court's picture there, the
quests' list there); all pass either way. The one effect the stop does
not discard is a port that sets `exit_code` without checking it
(texture::fail, picture::shut_down, xninit's quits): none is reached from
the frame's later stages except through hooks, which the frame test
stubs. So against the original the mutants are equivalent. In the
Engine those hooks run ports, and a later stage that ends the game after
an unguarded fault could set an exit code the original never reached:
the guards are what keep that from happening, so they stay.

## New cases

- `gen_picture.py` aim block 9 (30 cases): one full band whose height
  puts the next band's base exactly at the frame atlas's end (C00h rows,
  or a row either side), one cache entry, then animated frames fetched;
  21 of them end in 1362CF's shut-down. Op `B i f o h` (tests/picture.rs).
- `gen_picture.py` aim block 10 (10 cases): a byte left in the path
  buffer just past where the path will end; the load opens
  `TEXTURE.nnnX` and fails (the fatal box). Op `S o v`.
- `gen_savescreen.py` aim block 1 (40 cases): 7B222 with LOAD00I0.IMG or
  SAVE00I0.IMG not found (6CB53 gives 0; `nofile:NAME` in the writes).
- `gen_townmap.py`: 16 aimed cases at the end (own stream): the first
  mouse read a left click on a pan with the last screen's mouse held, or
  a note whose word has a 0 low byte ahead of the note clicked first. The
  first read's mouse is the case's optional eighth field.
- `gen_automap.py`: 8 aimed cases at the end (own stream, the town
  start): the slice exactly at -C00h or C00h with one slice button held
  every frame.

Every earlier line of these five vector files is unchanged (each new
block is on its own stream after the old ones).

`tools/texture_facts.py` (new): the facts about the shipped TEXTURE files
the classifications below rest on.

