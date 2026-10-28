# Status (2026-10-28, master b2450d5)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-6.md (this audit), audit-5.md,
audit-4.md, audit-3.md, audit-2.md, audit-coverage.md and reach.md.

**Verdict at audit-6: not done** - the list under "Remaining work" below.

## Done

- **Routines.** Nothing is left in coverage.py's open classes
  (`ported`, `exercised`, `hooked`, `none-*`) for game code, the
  libraries or XnGine. Game code (2298 routines, 574 KB): **94.7%
  tested**, 4.6% dead, 0.6% modelled/stubbed, 0.1% unreachable.
  Libraries (758, 98.5 KB): 39.7% tested, 32.4% unreachable behind named
  guards, 18.1% modelled/stubbed, 9.8% dead. XnGine (358, 81 KB): **98.2%
  tested**, 1.7% stubbed, 0.1% dead. `tools/coverage.py --classes
  --traces DIR` reproduces this (DIR from tools/trace_reach.py per
  generator). 8 routines (1.4 KB) count as tested by the static rule
  though their notes say dead or stubbed and no trace runs them.
- **Reachability.** All 255 generators traced at full case count:
  2789 routines run under some differential test; no dead or
  unreachable routine among them; every inline note's routine runs in
  its own test's trace. Every dead note re-checked with rawrefs/fixrefs,
  every library unreachable note with libguards.
- **Tests.** 255 generators and vector files, 265 test binaries. Every
  merge runs tools/gate.sh (cached regen, all tests, LEAKCHECK on touched
  tests, faultcheck on changed vectors, clippy for the crate and the
  viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the full 320x200 screen and
  DGROUP every turn: **1177 turns in 23 blocks** all match - Privateer's
  Hold, outdoors, a town, rain, snow, the compass, resting, passing out,
  two fights, a fall to the death through the death ending, a door in
  town, a house entered and left, save then load, a store entered and
  left, a quest-giver clicked, buying a book with a haggle, the automap
  in a dungeon and in a house, the restart after a death into a loaded
  game, a whole new game from the main menu through creation into the
  tutorial, a conversation through the talk screen, and a journey on
  the travel map.
- **Engine defaults.** 45 addresses over turns and every engine_* test:
  38 answered by default (hardware/extender, the shut-down, the fatal
  box, input-fed screens, the four-argument form) and 7 only marked
  `noop` - except three ported routines (Remaining 1).
  `tools/silent_hooks.py`: 0 silent.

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

## Remaining work (audit-6.md)

1. **Three unowned Engine defaults:** 7D068 (input::key_pressed) from
   the talk screen's `pressed` hook for `Screens` (engine.rs:2683,
   reached in turns block 21); 8CA9A / 8CCC8 (picklist setup / add) from
   the spell shop (guildsvc::spells_offered through engineservices,
   which doesn't route them; 6FDBE's port passes 8CA9A one argument).
2. **The creation screens' text field:** `Gen` and `Custom`
   (enginequiz.rs) stand in for 8C566 / 8C5C9 by writing the name whole,
   even under a feed: dagger-view can't type a character's or a class's
   name. Route them to textfield.rs under a feed, as `RestartGen` does.
3. **Gen's and Custom's pointer forwards:** 5 mutants missed; no test
   runs generate.c's or custom.c's screens with the pointer unstubbed.
4. **65 engine.rs and 2 frame.rs route arms** no test catches
   (docs/rounds/last-4-routes.txt).
5. **About 68 older mutation survivors** across 14 round docs
   (docs/rounds/last-4.md "Still open").
6. Small: coverage.py lets the static rule override a dead/stubbed note
   (8 routines).

audit-6.md splits these into eight parallel rounds.

## Known debts (still open, from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices; A2504 stays a stand-in); the OPL2 driver and 85CFC aren't
  ported; song paths no vector reaches (controllers 6Ah-6Ch/77h (sysex: synthetic, last-3),
  end of track, channel stealing, the fade); soundinit survivors (hmiset caught: last-4).
- **Coverage gaps in tests:** view.rs survivors needing models 262h/20h
  or flats in flight; no interior view case; the
  automap's town cases still stub 27A10; weather windows of zero size
  (the ICEBP divide resume); the Intro adapter's second-pass write-backs;
  the custom-class adapter's drawing hooks (checked only via
  tests/customclass); pflc's >100h-frame trim (unreachable by the data); heap growth through DOS
  for never-booted images is a stop, not modelled (quests-5).
- **Harness:** ICEBP step-over after the game's #DE handler; unicorn
  write hooks miss writes by arena-generated drawer code.
- **Tools:** trace_reach.py can't see a routine a stub sometimes lets run
  (an undercount: conditional `record ... unless` stubs hide 6 tested routines); a full trace at full case counts takes ~4 h at 4 jobs, and turns and spellshop need more than 2400 s each.
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.

## Checks at this audit (audit-6.md)

- **LEAKCHECK=1 tools/test_all.sh:** 265 binaries, 0 failed (1376 s).
- **faultcheck on all vectors:** 156 files with fault lines; 154
  compared, 0 uncompared; sosdigi and xninit carry no digests, as before.
- **cargo clippy --release --all-targets:** exit 0, no warnings (crate
  and view/).
- **Engine defaults run:** turns + 24 engine_* tests, 25 binaries pass.
