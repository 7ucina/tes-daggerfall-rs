# Status (2026-10-26, master aa3f716)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-coverage.md.

## Done

- **Routines.** Of the game's 3056 routines (673 KB, the libraries
  included), 1817 are ported (483 KB, 72%); 1772 of them (476 KB, 70.7%)
  sit under a differential test. XnGine (the engine, 358 routines, 81 KB):
  253 ported, 246 under a test; most of its "hooked" bytes are unrolled
  runs ported inline. `tools/coverage.py --classes` reproduces this; it
  follows data pointer tables and XnGine's calls since the reach round
  (docs/rounds/reach.md), which raised the tested counts.
- **Reachability.** 117 game routines (22 KB) are dead: no reached code
  refers to them (profile.c's profiler, kludge.c's debug character,
  note.c's notebook, small clusters). Run under tools/trace_reach.py, the
  original's play (turns, init, new game, frames) ran 1049 routines, all
  but one 2-byte stub inside the static reach set.
- **Tests.** 203 generators, 203 vector files, 204 test binaries, 84K
  lines of Rust in 163 modules. Every merge runs tools/gate.sh (cached
  regen, all tests, LEAKCHECK on touched tests, faultcheck on changed
  vectors, clippy for the crate and the viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the 320x200 screen and DGROUP
  every turn: 384 turns in 8 blocks (Privateer's Hold, outdoors, a town,
  rain, snow, the compass view, resting, passing out) all match.
- **3D view.** Dungeons, outdoors, towns, Daggerfall city, five climates
  and flooded dungeons (water drawn): 89 view cases pixel-exact with
  XnGine's whole state compared.
- **Screens.** Character sheet, spellbook, pick lists, logbook, bank,
  book reader, travel map (with fast travel end to end), message boxes,
  options, item maker, click screens, conversation, magic items,
  rumours, the panel: pixel-exact and run by the Engine.
- **Audio.** HMI SOS's sequencer and the OPL3 driver: all 24 songs match
  the original's OPL writes; sound set-up, HMISET.CFG, the 140 Hz slot;
  dagger-view plays music and effects (feature `audio`).
- **Engine stand-ins.** 54 addresses are still answered by default in the
  Engine's tests (76 at wholeframe-5); about 11 of them are hardware and
  correctly stubbed on both sides, 5 are answered by ports after the
  inventory's log line (audit-coverage.md).

## Remaining work, as rounds

Sizes are bytes of the original. defaults-4 and wholeframe-8 are running.

1. **Per-turn stand-ins** (every Engine turn reaches them; defaults-4
   covers some): 26476, 3FC4B, 3FCBD, 4259C, 44E89, 4BAE2, 5DA1D, 6A54B,
   7EED8, 8F31F (potions.c, 1403), 92903, 6A319 (a profiling marker) and
   trade 685EC (its body runs only in mode 0Dh). Port or route each; the
   turns blocks show any change.
2. **Rare stand-ins:** 4D195, 614FB (treasure), 82609, 99922 (doors
   closing), CE6D4/CE70D (arrows), 2C406/31843 (a person's body),
   68F5E, 40C87, 96F95 (wear), A0040 (stays stubbed: VGA clear over game
   code).
3. **Automap** (automap.c, ~9K unported: 26904, 27A10, 27E4F, 27035,
   28A6E, 290DD, 297BA, 28940): the automap screen and its files.
4. **Video and intro** (pflc.c 4.3K FLC player 51DCF/5247B/5209D/52B50,
   intro.c 3A3CE 2929 + 3AF3F): cutscenes and the intro.
5. **Character creation's questionnaire** (question.c 51026/51490/
   51B3E/5183B, 3.3K, all unported) and generate.c's rest (9063D 1533,
   90C3A, 90FA1, 91247, 914C8; 4.4K).
6. **Travel's remainder** is only 9D986 ("Days left", 150 bytes): the
   other routines listed here before (9F4DE, 9E9C2, 9DF2C, 9F9A7, 9E4AF,
   9F253) are HMI SOS, not travel.c (reach.md).
7. **Inventory / equipment / loadsave remainders**: 98651, 92476, 5F1BD,
   7B222 (909), 7B75C, 4F5F3 (init.c 1989), 52DC3 (custom.c 1745),
   6243B/622EB (monster.c), 6C29B (the bank's 3D view, 704), 7110F, 41455.
8. **The C runtime and SOS library** (758 routines, 98.5 KB): 179
   ported, 297 reachable but unported (29.5 KB, an upper bound), 222
   unreferenced. In traced play the original ran 155 library routines, 60
   of them unported (5.6 KB): port those first (reach.md).
9. **frame.rs's spellmaker/court/quest-start mutants** (defaults-2,
   routing-5): needs a frame session with a real spellbook and library.
10. **Dead-code check: done** (reach.md). Of the audit's 625, 274
    (30 KB) are reached through data tables, 11 from ported or named
    routines, 5 (lib) only pointed at; 117 game routines are dead and 217
    library routines unreferenced. The reachable-but-unported game code
    (542 routines, 103 KB including hooked) is grouped in reach.md:
    automap 8.9 KB, item maker and options 11.9 KB, character creation
    13.7 KB, video and intro 8.1 KB, UI support 11.5 KB, items and character
    screens ~18 KB, quests/text/talk ~12 KB, start-up and the rest ~12 KB.

## Known debts (from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices); the OPL2 driver and 85CFC aren't ported; song paths no
  vector reaches (controllers 6Ah-6Ch/77h, sysex, end of track, channel
  stealing, the fade); the low-note item (gen_audiodrv keeps notes
  >= 12); hmiset/soundinit survivors (6 real gaps, defaults-3.md).
- **Coverage gaps in tests:** view.rs survivors needing models 262h/20h
  or flats in flight; no gen_view case for an interior; weather windows
  of zero width/height (the ICEBP divide resume); sky ties; textfield
  aimed cases (sky-2.md); 21B04's missile entry loops (collision-2.md);
  spawn.rs's 78566 for kinds 2Bh..7Fh.
- **Harness assumptions:** ICEBP step-over after the game's #DE handler
  (star field, weather); unicorn write hooks miss writes made by
  arena-generated drawer code (routing.md); gen_gameinit ~190 s.
- **Turn blocks not yet written:** entering a building, a fight to the
  death, save then load (wholeframe-8 running).
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play (no
  ALSA headers here); `Options::sound` off by default.

## Checks at this audit

- **Full LEAKCHECK suite** (`LEAKCHECK=1 tools/test_all.sh`): 205
  binaries, 0 failed (1116 s).
- **faultcheck on all vectors:** 120 files with fault lines; 114 fail
  when their fault-line digests are perturbed (state compared), 0 still
  pass. 6 carry no digest tokens on their fault lines, so the check can't
  tell - ambient, fog, sosdigi, typing, weapon, xninit: look at those
  tests (a debt: give their fault lines digests or confirm they compare
  state another way).
- **Engine inventory run:** turns.rs + 18 engine_* binaries all pass;
  54 addresses logged.
