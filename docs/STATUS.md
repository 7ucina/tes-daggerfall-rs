# Status (2026-10-27, master e15699b)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-3.md (this audit), audit-2.md,
audit-coverage.md and reach.md (the earlier ones).

## Done

- **Routines.** Of the game's 3056 routines (673 KB, the libraries
  included), 2116 (557 KB, **82.8%**) sit under a differential test
  (79.0% at audit-2): ported and reached from a generator, or ported
  inline in such a port with the trace to show it (tools/coverage_notes.tsv).
  Without the libraries: 2298 routines, 574 KB, **91.6% tested**, 4.5%
  confirmed dead, 1.1% run under a test but not yet cited, 2.5% (14.4 KB)
  left. XnGine (the engine, 358 routines, 81 KB): 275 tested (56.9%) and
  52 more run under tests (40.9%; nearly all of it the three unrolled runs
  12F9E0/14501C/140A28 ported inline). `tools/coverage.py --classes
  --traces DIR` reproduces this (DIR from tools/trace_reach.py per
  generator, audit-3.md).
- **Reachability.** 139 game routines (26 KB) are confirmed dead from raw
  references and marked so (profile.c, all of note.c, kludge.c's debug
  code, small clusters; audit-3.md). Every one of the 241 generators was
  traced: 2573 routines (650 KB) run under some differential test, none of
  them dead.
- **Tests.** 241 generators, 241 vector files, 250 test files, 99K lines
  of Rust in 201 modules. Every merge runs tools/gate.sh (cached regen,
  all tests, LEAKCHECK on touched tests, faultcheck on changed vectors,
  clippy for the crate and the viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the 320x200 screen and DGROUP
  every turn: **655 turns in 14 blocks** all match (Privateer's Hold,
  outdoors, a town, rain, snow, the compass view, resting, passing out,
  a fight, a fall to the death through the death ending, a second fight
  with doors, a door in town, entering and leaving a house, save then
  load).
- **Character creation** end to end: 36 whole creations (menu, province,
  sex, questionnaire, class list or custom class, background, name/face/
  attributes/skills) match the original's character block, DGROUP and
  screen.
- **3D view.** Dungeons, outdoors, towns, Daggerfall city, five climates,
  flooded dungeons: 101 view cases pixel-exact with XnGine's state.
- **Screens.** Character sheet, spellbook, pick lists, logbook, bank (and
  its 3D view), book reader, travel map (fast travel end to end), message
  boxes, options and its sub-screens, the save screen, item maker (an item
  enchanted end to end), potion maker, the spell shop, click screens,
  conversation, magic items, rumours, the panel, dungeon automap and town
  map, the intro and FLC/VID movies.
- **Services and shut-down.** Tavern, haggling, the bank's prompts, the
  guild hall; the game's shut-down and clean exit (the Engine quits for
  real); jmem's memory check.
- **Audio.** HMI SOS's sequencer and the OPL3 driver (all 24 songs match
  the original's OPL writes), sound set-up with HMISET.CFG and the 140 Hz
  slot; dagger-view plays music and effects (feature `audio`).
- **Engine stand-ins.** 46 addresses answered by default in the Engine's
  tests (the Engine now quits, which reaches 11 more by-address calls of
  the shut-down): 12 hardware, 11 the shut-down's, 5 feed-only boxes, 8
  creation's front-end steps, 3 automap, 2 jmem's check (audit-3.md); 5
  are ported but not routed on the path that reaches them.

## Remaining work, as rounds

Game code (libraries apart) neither ported nor run under any test:
**122 routines, 14.4 KB** (46.8 KB at audit-2, 103 KB at the reach
audit). Another 93 routines (6.4 KB) run under a passing test but aren't
cited as ports yet. Sizes are bytes of the original.

1. **Annotate what already runs under tests.** The 93 exercised game
   routines (intrface.c 9, main.c 3, support.c 7, options.c 8, generate.c
   7, custom.c 9, spells.c 2, loadsave.c 3, parse.c 4, ...) and the 52
   XnGine ones: read the port, then cite them (a doc comment) or add an
   `inline` note with the trace's generator, or port the ones the test
   doesn't really check. `coverage.py --classes -v --why --traces DIR`
   lists them with the generator. Includes the three unrolled runs
   12F9E0/14501C/140A28 and 14B1E0.
2. **Engine routes for ported code:** 6BA50 and 7DDC9 from
   services::yes_no, 922F6 from uisupport::open_container, 7EC8F's
   four-argument calls, 4FF11's wrapper; then the 8 ported-but-untested
   game routines (1.3 KB) under a test.
3. **kludge.c's live leftovers** (1.3 KB): 4579D/45FFB/45EB1 (from the
   new game's 3B1D6) and the key handlers 44EFD/44F5C/45B41/45B60/45B7F/
   45C6B (table CB00C, through CAE1C from the ported 44E89).
4. **Screens' leftovers:** sheet.c (13 table-reached, 1.2 KB), career.c
   255B7.. (905), logbook.c 6B130/6B24F/6B072 (557), automap.c 290DD/
   297BA/29670/295BE/292C5 (1.3 KB), icons.c (9, 350), click.c (9, 402),
   book.c 5A3BC/5A1C8 (238), question.c 51B3E (the film, 443).
5. **Text and quests:** parse.c's 16 table handlers (773), talk.c (13,
   697), inpstr.c 8C2D7 (395), quests.c 4BCFA/4CB5D (372), maplogic.c
   880F8 (283), text.c 3F181 (221), custom.c 5559C and the small handlers
   (277).
6. **Small leftovers:** potions.c 90572, runspell.c 5B6AE, int.c 99490/
   9960A, sound.c 69E3C, jmem.c 6A606, loadsave.c 7CAEB, guilds.c
   6FD5B/6FD7A/6FD9C, archive.c 13438, spells.c 390AD.
7. **Hardware, decided:** qcom.c 2B5EF (the debug window, 1480), camera.c
   13AB6/13A52 (screenshot), support.c 7EF86 (DPMI): confirm each stubbed
   on both sides and note it as `stubbed`.
8. **The libraries** (C runtime and SOS): 182 tested, 77 exercised, 26
   modelled; of the rest, 159 reachable directly and 214 never reached.
   Port what a game path reaches; mark the unreached.

## Known debts (from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices); the OPL2 driver and 85CFC aren't ported; song paths no
  vector reaches (controllers 6Ah-6Ch/77h, sysex, end of track, channel
  stealing, the fade); hmiset/soundinit survivors (defaults-3.md).
- **Coverage gaps in tests:** view.rs survivors needing models 262h/20h
  or flats in flight; no interior view case; a building's automap;
  weather windows of zero width/height (the ICEBP divide resume); the
  Intro adapter's second-pass write-backs (chargen-4.md); the shop turn
  block not written.
- **Harness:** ICEBP step-over after the game's #DE handler; unicorn write
  hooks miss writes by arena-generated drawer code; gen_xnpick,
  gen_equipmisc and gen_viewparts still write the scan table 200 bytes
  wide (wholeframe-13.md).
- **Tools:** tools/trace_reach.py can't see a routine a stub sometimes
  lets run (an undercount); the trace of every generator takes ~2 h at
  6 jobs (automap, gameinit, turns, view and xnworld need longer than
  900 s).
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.

## Checks at this audit (audit-3.md)

- **Full LEAKCHECK suite:** 251 binaries, 0 failed (1230 s).
- **faultcheck on all vectors:** 148 files with fault lines; 146 fail
  when their fault-line state is perturbed, 0 pass. sosdigi has no state
  to compare (its routines fault on their first read); xninit's values
  are checked by hand.
- **Engine inventory run:** turns.rs + 25 engine_* binaries all pass; 46
  addresses logged.
