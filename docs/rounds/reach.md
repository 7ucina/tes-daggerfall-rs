# Reachability (round "reach", 2026-10-26)

Goal: decide which of the audit's 625 "not reached by direct calls"
routines the game really reaches, check the libraries (SOS and the Watcom C
runtime) the same way, and turn what's reachable but unported into rounds.
Measurement only; no porting.

## What changed in tools/coverage.py

- **Function pointers in data.** The LE fixups show every 32-bit pointer
  in the image (le.LE applies them through `struct.pack_into`; coverage.py
  loads the image with a stand-in that notes each one). A pointer to a
  routine start at a place outside any routine's code is a handler table
  entry (menus' buttons, the text expander's %codes, driver entries...).
  Runs of them (gaps of at most 40h) form a table, and each table hangs off
  every routine that names an address in it or up to 100h before it.
- **XnGine is disassembled.** Only object 1 (the game) was before; XnGine
  lives in object 2, so none of its calls were followed.
- **Undecodable bytes are skipped** (capstone `skipdata`) instead of ending
  the routine's disassembly.
- **New classes** for unported routines:
  - `none-reached`: from main 10010 by direct calls or address immediates
    (as before);
  - `none-table`: only through a data table;
  - `none-linked`: from a routine the port ports or names (an answer arm,
    a hook, a stub); those were all found on the original's paths;
  - `none-pointed`: a data pointer targets it, but no reached code names
    its table;
  - `none-unreached`: none of the above.
- **`lib`**: everything past travel.c's last routine (9D986) below C0000h
  is the libraries, HMI SOS and the Watcom C runtime interleaved (xxdef.c
  and xerftrc.c are two string-citing sources inside them). The audit's
  "travel's remainder" (9F4DE, 9E9C2, 9DF2C, 9F9A7, 9E4AF, 9F253) is SOS,
  not travel: those routines call A3xxx..A6xxx SOS internals and none
  cites a travel string. Only 9D986 ("Days left") is travel.c.

## tools/trace_reach.py: what the original actually runs

`trace_reach.py OUT harness/gen_NAME.py ARGS...` runs a generator with a
block hook on every emulator it makes and appends each routine start
entered to OUT. Run over turns (all 8 blocks, 64 turns), gameinit, newgame,
frame, frame2 and mainloop (about 40 min in parallel), the original ran
1049 routines (300 KB):

| static class | ran | bytes |
|---|---|---|
| tested | 850 | 251889 |
| ported | 22 | 3109 |
| hooked | 117 | 38571 |
| none-reached | 41 | 3670 |
| none-table | 14 | 2228 |
| none-linked | 4 | 377 |
| none-unreached | 1 | 2 |

Only one routine the original ran was statically unreached: 9DEB4, a
2-byte SOS stub (a callback installed at run time). The static graph is a
sound superset of these sessions.

## The 625, decided

With the new edges, the game's (below C0000h, libraries included)
unreferenced routines fall from 625 (80 KB) to 335 (45 KB), and 5 more
(3.5 KB) are only pointed at from data no reached code names:

| | routines | bytes |
|---|---|---|
| through a data table (`none-table`) | 274 | 30410 |
| from a ported or named routine (`none-linked`) | 11 | 669 |
| pointed at, table unreferenced (`none-pointed`, all lib) | 5 | 3530 |
| still unreached, libraries | 217 | 23056 |
| still unreached, game code | 118 (117 dead) | 22153 |

**117 of the 118 unreached game routines are dead.** A raw scan of the
whole image (every 4-byte value, every E8/E9 rel32; tools/rawrefs.py on a `coverage.py --classes -v` listing)
finds 81 with no reference anywhere and 34 named only by other unreached
routines. Of the last 3, two raw hits (12640, 12768) are byte coincidences
inside other instructions of reached code; the third, 98A15, is called by
the last instruction of the hooked 98941, whose Ghidra size cuts that call
in half (so the disassembly misses it): 98A15 is reachable. They
form clusters the linker kept:

- **profile.c** (12 routines, 3.1 KB): a self-contained cluster with no
  strings and no callers, apparently a profiler;
- **kludge.c** 4504D and its helpers (8, 2.9 KB): builds a debug character
  "Deathstroke Bunwun" from class02.cfg, a developer shortcut;
- **note.c** (16, 4.5 KB): "Unable to create new notebook",
  notebook.tde, note.rci: a notebook feature with no entry point in the
  shipped game (logbook.c is the journal the game uses);
- **smaller dead clusters**: tavern.c (6, 1.1 KB), support.c (10, 1.1 KB),
  text.c (5, 1.2 KB), talk.c (6), intrface.c (7), equip.c (5), inven.c (3),
  custom.c 54B27, song.c 209F3, sosez.c 1167F, faction.c 1C7D6/1C8DE and
  single routines elsewhere.

XnGine: 1 routine (23 bytes, CE790) is unreached; CDCB8 (called from the
hooked 41455) is now linked.

## Libraries (SOS + Watcom C runtime): what the game reaches

758 routines, 98.5 KB. Statically: 179 ported (34 KB, 144 tested), 60
hooked (8.6 KB), 297 reachable but unported (29.5 KB: 232 direct, 55 by
table, 10 linked), 222 unreferenced (26.6 KB).

In the traced sessions the original ran 155 library routines; 60 of them
(5.6 KB) are unported (31 direct, 7 by table, 4 linked, 17 hooked, 1
unreached stub). So the libraries' real porting need is that ~60-routine
set plus whatever save/load, video and installer-free paths reach; the
static 29.5 KB is an upper bound, much of it runtime the port replaces
natively (clib.rs, dos.rs: file I/O, printf, memory) or SOS paths for
devices other than the OPL3/Sound Blaster set-up the port models.

## Reachable but unported, as rounds

Game modules (excluding lib and XnGine): 542 routines, 103 KB, counting
`hooked`, `none-reached`, `none-table` and `none-linked`. 71 of them
(18 KB) ran in the traced sessions. The full per-module listing, with the
largest routines and `*` on those the original ran, is reproduced by
`COVERAGE_LIST=1 tools/coverage.py --classes` plus the trace files
(target/reach/; regenerate with trace_reach.py). Grouped:

1. **Automap** (automap.c, 38 routines, 8.9 KB; 26904 ran).
2. **Item maker and options internals** (itemmakr.c 27/6.4 KB, options.c
   32/5.5 KB): mostly table-reached button handlers.
3. **Character creation** (generate.c 16/5.0 KB, question.c 9/3.3 KB,
   custom.c 31/4.4 KB, career.c 8/1.0 KB): nothing here ran in the traced
   sessions (they start from a made character).
4. **Video and intro** (pflc.c 11/4.3 KB, intro.c 5/3.8 KB; 3A3CE ran).
5. **UI support** (click.c 25/3.7 KB, support.c 25/3.3 KB, intrface.c
   14/1.5 KB, kludge.c 15/1.9 KB, icons.c 12/0.9 KB, pickbook.c 4).
6. **Items and character screens** (sheet.c 19/2.9 KB, potions.c 9/3.0 KB
   with 8F31F ran, inven.c 13/2.5 KB, equip.c 10/2.3 KB, spells.c 9/1.8 KB,
   guilds.c 12/2.3 KB, logbook.c 7/1.2 KB, bank.c 3/1.0 KB, trade.c 4,
   tavern.c 3).
7. **Quests, text and talk** (parse.c 21/1.2 KB, quests.c 9/1.3 KB, qcom.c
   3/1.9 KB with the 2B5EF debug window, qinit.c 5/1.1 KB, qmisc.c 5,
   text.c 6/1.9 KB, talk.c 16/0.8 KB, note.c's 20 table-reached routines
   2.3 KB, maplogic.c 4).
8. **Start-up and the rest** (init.c 7/2.5 KB with 4F5F3, loadsave.c
   9/2.4 KB, args.c 83EDF 1.3 KB the command line, jmem.c 6/1.2 KB,
   damage.c 8/1.6 KB, monster.c 3, moninit.c 2, int.c 4, camera.c,
   people.c 41455, disease.c 684E9/685EC, small others).
9. **Libraries**: the ~60 routines the traced play ran, then save/load's
   and video's library calls as those rounds need them.
10. **XnGine**: 104 routines, 39.7 KB, of which 12F9E0 (13.5 KB), 14501C
    (10.2 KB) and 140A28 (6.1 KB) are unrolled runs ported inline; the
    other ~10 KB (CD53C 1.6 KB ran, C18A3, 14B1E0...) are small.

## Limits

- Table attribution is a heuristic (a routine naming an address up to 100h
  before a table's first entry); a struct table referenced through a base
  further away would be missed, and a coincidental constant can attach a
  table to the wrong routine. The dynamic trace found no routine the static
  graph misses, but it covers play, not every screen.
- "Dead" means unreferenced in the shipped image; nothing computed jumps
  were followed beyond fixups and immediates.
