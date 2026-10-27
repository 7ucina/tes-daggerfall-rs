# Status (2026-10-26, master 9e64f77)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-2.md (this audit),
audit-coverage.md and reach.md (the earlier ones).

## Done

- **Routines.** Of the game's 3056 routines (673 KB, the libraries
  included), 2022 are ported; 1978 of them (532 KB, **79.0%**) sit under a
  differential test (70.7% at the reach audit). XnGine (the engine, 358
  routines, 81 KB): 280 ported, 273 under a test (54.9% of bytes; most of
  its remaining "hooked" bytes are three unrolled runs ported inline).
  `tools/coverage.py --classes` reproduces this.
- **Reachability.** 117 game routines (22 KB) are dead (profile.c,
  kludge.c's debug character, note.c's notebook, small clusters). Traced
  under tools/trace_reach.py, the original's play (12 turn blocks, whole
  character creations, init, new game, frames) ran 1189 routines, all but
  one 2-byte stub inside the static reach set; only 49 game routines (7.6
  KB), 60 library routines (5.6 KB) and 42 small XnGine helpers (4 KB) of
  them are unported.
- **Tests.** 231 generators, 231 vector files, 240 test files, 95K lines
  of Rust in 188 modules. Every merge runs tools/gate.sh (cached regen,
  all tests, LEAKCHECK on touched tests, faultcheck on changed vectors,
  clippy for the crate and the viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the 320x200 screen and DGROUP
  every turn: **583 turns in 12 blocks** all match (Privateer's Hold,
  outdoors, a town, rain, snow, the compass view, resting, passing out,
  a fight, a fall to the death through the death ending, a second fight
  with doors, a door in town).
- **Character creation** end to end: 24 whole creations (menu, province,
  sex, questionnaire or class list, background, name/face/attributes/
  skills) match the original's character block, DGROUP and screen.
- **3D view.** Dungeons, outdoors, towns, Daggerfall city, five climates,
  flooded dungeons: 101 view cases pixel-exact with XnGine's state.
- **Screens.** Character sheet, spellbook, pick lists, logbook, bank,
  book reader, travel map (fast travel end to end), message boxes,
  options and its sub-screens, item maker (an item enchanted end to end),
  potion maker, click screens, conversation, magic items, rumours, the
  panel, dungeon automap and town map, the intro and FLC/VID movies.
- **Audio.** HMI SOS's sequencer and the OPL3 driver (all 24 songs match
  the original's OPL writes), sound set-up with HMISET.CFG and the 140 Hz
  slot; dagger-view plays music and effects (feature `audio`).
- **Engine stand-ins.** 36 addresses answered by default in the Engine's
  tests; 30 are hardware, by design, feed-only boxes, creation's
  front-end steps or the automap's (audit-2.md); 6 are unowned.

## Remaining work, as rounds

Reachable but unported game code (hooked + unported, libraries and XnGine
excluded): **339 routines, 46.8 KB** (103 KB at the reach audit). Sizes
are bytes of the original. Running now: custom classes (custom.c 52DC3/
53494/537B6, 4.3 KB), quests and start-up, building/save-load turn blocks.

1. **The six unowned Engine stand-ins:** 4B796 (room notice's callee),
   60430 (guild stock's), 82487, A0024 (a library call from the inventory
   free), A2504 (SOS start sample, from the VID player), 97101
   (enchanting's).
2. **Spellmaker lists and spell screens** (spells.c 3946E, 3978C, 39C09,
   39635, 395AA: 1.8 KB, they ran in traced play), sheet.c 3C0D3/3C8B2
   (2.2 KB), logbook.c 6AED1/6B130 (1.1 KB).
3. **Guilds and services:** guilds.c 6FAD4/7110F/6F7B5 (2.3 KB), the
   bank's 3D view 6C29B (704), trade.c 68845 (472), tavern 1FBF5, inven.c
   (405).
4. **Start-up and saves:** init.c 4F5F3 (1989), main.c 10010 (587, ran),
   loadsave.c 7B75C/7B222 (1.3 KB), jmem.c (1.0 KB), args.c.
5. **Quests and text remainder** (after the running round): parse.c
   (1.1 KB), qinit.c 33EE7 (1.1 KB), maplogic.c 880F8 (703), quests.c
   4BCFA (ran), talk.c (810), text.c 3F181 (ran).
6. **World leftovers:** monster.c 6243B/622EB (1.1 KB), damage.c
   3009A/30275 (1.1 KB), people.c 41455 (541), camera.c 13AB6 (516),
   sky.c (490), object.c (650), disease.c (346), mplace.c 2631D (ran).
7. **UI leftovers:** intrface.c (1.3 KB), career.c 255B7 (925), support.c,
   click.c, icons.c, inpstr.c 8C2D7 (395); automap.c's 7 hooked helpers
   (1.5 KB: 290DD, 297BA, 28ED1 ...).
8. **The libraries** (C runtime and SOS): 62 hooked, 295 reachable
   unported (29.5 KB, an upper bound); 60 of them (5.6 KB) ran in traced
   play: port those first.
9. **XnGine's small helpers that ran:** 13ED23..13EF27, 158978..158A90,
   CD53C (1598, the hurt sieve's caller) and others (4 KB).
10. **Probably dead, to confirm:** note.c's 20 table-reached routines
    (2.3 KB: the notebook has no entry point), kludge.c's 10 (debug
    character), xxdef.c (library).

## Known debts (from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices); the OPL2 driver and 85CFC aren't ported; song paths no
  vector reaches (controllers 6Ah-6Ch/77h, sysex, end of track, channel
  stealing, the fade); hmiset/soundinit survivors (defaults-3.md).
- **Coverage gaps in tests:** view.rs survivors needing models 262h/20h
  or flats in flight; no interior view case; a building's automap;
  weather windows of zero width/height (the ICEBP divide resume); the
  Intro adapter's second-pass write-backs (chargen-4.md).
- **Harness:** ICEBP step-over after the game's #DE handler; unicorn write
  hooks miss writes by arena-generated drawer code; harness/dos.py looks
  file handles up in all of EBX where DOS uses BX (gen_vid masks it).
- **Turn blocks not yet written:** entering a building, save then load
  (running).
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.

## Checks at this audit (audit-2.md)

- **Full LEAKCHECK suite:** 241 binaries, 0 failed (1585 s).
- **faultcheck on all vectors:** 141 files with fault lines; 139 fail
  when their fault-line state is perturbed, 0 pass. sosdigi has no state
  to compare (its routines fault on their first read); xninit's values
  are short addresses, checked by hand. typing and xninit now compare
  state on their fault lines (they didn't before).
- **Engine inventory run:** turns.rs + 25 engine_* binaries all pass; 36
  addresses logged.
