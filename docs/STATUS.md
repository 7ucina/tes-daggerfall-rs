# Status (2026-10-27, master f6a83a6)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-4.md (this audit), audit-3.md,
audit-2.md, audit-coverage.md and reach.md.

## Done

- **Routines.** Game code (libraries apart, 2298 routines, 574 KB):
  **93.9% tested** (91.6% at audit-3), 4.5% confirmed dead, 0.5%
  modelled/stubbed with evidence, 0.1% run under a test but not cited,
  **0.9% (57 routines, 5.4 KB) left**. With the libraries: 2291 of 3056
  routines, 85.0% of bytes. XnGine (358 routines, 81 KB): 57.0% tested,
  40.3% run under tests (29.8 KB of it the three unrolled runs ported
  inline), 1.9% left. `tools/coverage.py --classes --traces DIR`
  reproduces this (DIR from tools/trace_reach.py per generator).
- **Reachability.** 139 game routines (26 KB) confirmed dead from raw
  references. All 248 generators traced to completion: 2674 routines run
  under some differential test, none of them dead.
- **Tests.** 248 generators and vector files, 257 test files, 101K lines
  of Rust in 207 modules. Every merge runs tools/gate.sh (cached regen,
  all tests, LEAKCHECK on touched tests, faultcheck on changed vectors,
  clippy for the crate and the viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the full 320x200 screen (the
  3D view's middle rows included since sceneband) and DGROUP every turn:
  **910 turns in 17 blocks** all match - Privateer's Hold, outdoors, a
  town, rain, snow, the compass, resting, passing out, two fights, a fall
  to the death through the death ending, a door in town, a house entered
  and left, save then load, a store entered and left, a quest-giver
  clicked, and buying a book with a haggle in Daggerfall city.
- **Character creation** end to end, custom classes included: 36 whole
  creations match the original's character block, DGROUP and screen.
- **3D view, screens, services, audio, movies:** as audit-3 listed, plus
  the bank's 3D view, the spell shop pixel-exact, the potion maker in the
  frame, the book's pages, the questionnaire's film, the town map, the
  conversation's buttons, logbook copy, the heap walk, the shut-down.

## What "done" means for the whole port

1. **Every reachable routine is accounted for**: tested (ported and run
   under a differential test, cited), or `modelled`/`stubbed` in
   tools/coverage_notes.tsv with evidence, or `dead` from raw references.
   coverage.py's `ported`, `exercised`, `hooked` and every `none-*` class
   empty for game code and XnGine; for the libraries, every routine a
   game path reaches is tested and the rest are noted unreachable.
2. **Zero unowned Engine defaults**: the ENGINE_DEFAULTS inventory over
   turns.rs and every engine_* test lists only addresses noted `stubbed`
   (hardware/extender, by design on both sides) or shown only when a
   front end feeds input.
3. **The playable path is on ports**: dagger-view's intro, character
   creation, a new game, walking, fighting, talking, trading, travel,
   resting and save/load run without a by-address stand-in other than
   the stubbed hardware; tests/turns.rs covers each with whole-turn parity.
4. **Clean checks**: the full LEAKCHECK suite passes, faultcheck finds no
   uncompared fault line, clippy is clean, every round's mutation
   survivors are equivalent or documented unreachable.

## Remaining work, as final rounds

Sizes are bytes of the original. Lists are exact (audit-4.md).

1. **Citations** (no new ports; ~1.4 KB game, 33 KB XnGine): cite the 7
   exercised game routines (76A15, 2FE02, talk.c 15CF9/15E88/15EE8/16192/
   161FA) and the 45 exercised XnGine ones (incl. the unrolled runs
   12F9E0/14501C/140A28, 14B1E0); name tests for the 7 ported-untested
   game routines (984E0, 7A23E, 62CB6, 2C4FA, 2C9C2, 2CAB0, 7CD64) and 7
   XnGine ones (13EC22, 14BD94, 14CAEA, 1553D8, C02E9, C0307, C2088); cite
   the hooked-but-ported talk.c 15BCA/15E1E/15E58/15EB8/161C1/16228,
   guilds.c 6FD5B/6FD7A/6FD9C, init.c 4FF11 (each then run unstubbed
   under its generator).
2. **Last game ports** (~1.7 KB): custom.c 53F1D/53F61/53FE9/54371/54393/
   543B5, talk.c 164CD, loadsave.c+ 7CAEB, potions.c+ 90572, runspell.c
   5B6AE, support.c 7D62B, archive.c+ 13438, click.c+ 769C6 (the menu's
   Talk button), spells.c 390AD.
3. **Automap helpers** (1.3 KB, the helpers round in flight): automap.c+
   290DD/292C5/295BE/29670/297BA, and the Engine's 12B2D3/12B2EB/26904.
4. **Engine routes, unowned defaults** (all ported already): 3F181 from
   generate::frame, 4A748 from rumour::quest_rumour, 4BDB7 from
   building::talk_body, 75A75/8DA1C from clickscreen::menu_action's route,
   78566 from qinit::init_, A0ED9 from turnmisc::heap_check; port and
   route XnGine CD308/CD31A.
5. **XnGine leftovers** (~0.9 KB): hooked 12B2D3, 12B2EB, 12B49E, 12D887,
   14395C, C9F08, CD367, CE8D5, CE918, CE92C; none-reached 12B196,
   15FC93, C0520, C32E6, CE758, CDCB8, CE790 - port, or note stubbed/dead.
6. **Extender and abort paths, decided** (~0.9 KB): int.c 99490/9960A,
   jmem.c 6A606, qcom.c+ 2BBBC, sound.c+ 69E3C, the shut-down's remaining
   calls (12A230, 142764, 143700, 149EF8, 152BA8, C0580): note each
   `stubbed` with evidence or port; profile.c 12640/12768: confirm dead.
7. **Libraries** (98.5 KB, 53.5% not yet accounted): cite the 27 ported
   (4.8 KB, printf/archive helpers) and 65 exercised; decide the 11
   hooked (2.5 KB) and 158 reachable-but-never-run (16.3 KB): port what a
   game path reaches, note the rest; mark the 214 never-reached (23 KB)
   and 44 table-only with rawrefs evidence.
8. **Playable-path blocks still missing** in tests/turns.rs: an
   interior/dungeon automap, a building's automap, the death screen's
   restart through 3A3CE, a whole-session block from dagger-view's intro
   through creation into the first turns.

## Known debts (still open, from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices; A2504 stays a stand-in); the OPL2 driver and 85CFC aren't
  ported; song paths no vector reaches (controllers 6Ah-6Ch/77h, sysex,
  end of track, channel stealing, the fade); hmiset/soundinit survivors.
- **Coverage gaps in tests:** view.rs survivors needing models 262h/20h
  or flats in flight; no interior view case; a building's automap; the
  automap's town cases still stub 27A10; weather windows of zero size
  (the ICEBP divide resume); the Intro adapter's second-pass write-backs;
  the custom-class adapter's drawing hooks (checked only via
  tests/customclass); pflc's >100h-frame trim; heap growth through DOS
  for never-booted images is a stop, not modelled (quests-5).
- **Harness:** ICEBP step-over after the game's #DE handler; unicorn
  write hooks miss writes by arena-generated drawer code.
- **Tools:** trace_reach.py can't see a routine a stub sometimes lets run
  (an undercount); a full trace takes ~3 h at 5 jobs.
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.

## Checks at this audit (audit-4.md)

- **LEAKCHECK=1 tools/test_all.sh:** 258 binaries, 0 failed (1124 s)
  (audit-3: 251, 1230 s).
- **faultcheck on all vectors:** 154 files with fault lines; 152 fail
  when a digest is perturbed (compared); sosdigi and xninit carry no
  digests, as at audit-3 (148/146).
- **Engine defaults run:** turns + 24 engine_* tests, 25 binaries pass.
