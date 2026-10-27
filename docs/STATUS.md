# Status (2026-10-27, master 4e59860)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-5.md (this audit), audit-4.md,
audit-3.md, audit-2.md, audit-coverage.md and reach.md.

## Done

- **Routines.** Nothing is left in coverage.py's open classes
  (`ported`, `exercised`, `hooked`, `none-*`) for game code, the
  libraries or XnGine. Game code (2298 routines, 574 KB): **94.7%
  tested**, 4.6% dead, 0.6% modelled/stubbed, 0.1% unreachable.
  Libraries (758, 98.5 KB): 39.7% tested, 32.4% unreachable behind named
  guards, 18.1% modelled/stubbed, 9.8% dead. XnGine (358, 81 KB): **98.2%
  tested**, 1.7% stubbed, 0.1% dead. `tools/coverage.py --classes
  --traces DIR` reproduces this (DIR from tools/trace_reach.py per
  generator).
- **Reachability.** All 254 generators traced at full case count: 2773
  routines run under some differential test; no dead or unreachable
  routine among them. Every dead note re-checked with rawrefs/fixrefs.
- **Tests.** 254 generators and vector files, 263 test binaries. Every
  merge runs tools/gate.sh (cached regen, all tests, LEAKCHECK on touched
  tests, faultcheck on changed vectors, clippy for the crate and the
  viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the full 320x200 screen and
  DGROUP every turn: **1053 turns in 21 blocks** all match - Privateer's
  Hold, outdoors, a town, rain, snow, the compass, resting, passing out,
  two fights, a fall to the death through the death ending, a door in
  town, a house entered and left, save then load, a store entered and
  left, a quest-giver clicked, buying a book with a haggle, the automap
  in a dungeon and in a house, the restart after a death into a loaded
  game, and a whole new game from the main menu through creation into
  the tutorial.
- **Engine defaults.** 31 addresses answered by default over turns and
  every engine_* test (45 at audit-4), all hardware/extender, the
  shut-down, input-fed boxes or creation's fed steps, except CE8D5.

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

## Remaining work (audit-5.md)

1. **Route CE8D5** (xninit::vectors_check, ported in final 5) from
   jmem::check: the last unowned Engine default.
2. **Two whole-turn blocks:** a conversation through the talk screen
   (talk.c's topics; block 15 only clicks the quest-giver), and a journey
   on the travel map. Both already run on ports in engine_talk/
   engine_travel.
3. **17 routines tested only by the static rule** - no generator runs
   the original there: 24AB1, 50069, 6B0ED, 824C1, 8C4E4, A2504, CDD81,
   12B136, 15C260 (stubbed in every generator naming them); 48D21, 4BA70,
   5A337, 5A375, A7416, 15FCA7, 15FDAA, 15FE6F (named by none). A case
   that runs the original there, or a stubbed note with evidence.
4. **A80F1's guard (sysex, A6CB3):** probe_sysex.py played only 24 of
   MIDI.BSA's ~60 FM songs (and none of the GM set): probe every song
   the game can pick, or port A6CB3.
5. **Older mutation survivors** documented as "not reached by the data"
   and files never swept (list in audit-5.md): re-sweep, aim cases, or
   prove each equivalent/unreachable.
6. Small: soundinit's six A277F-chain stubbed notes name the wrong test
   (gen_audiosfx/gen_crime stub their parent, not gen_soundinit).

## Known debts (still open, from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices; A2504 stays a stand-in); the OPL2 driver and 85CFC aren't
  ported; song paths no vector reaches (controllers 6Ah-6Ch/77h, sysex,
  end of track, channel stealing, the fade); hmiset/soundinit survivors.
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
  (an undercount: conditional `record ... unless` stubs hide 6 tested routines); a full trace at full case counts takes ~4 h at 5 jobs.
- **Engine conveniences:** dagger-view's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.

## Checks at this audit (audit-5.md)

- **LEAKCHECK=1 tools/test_all.sh:** 263 binaries, 0 failed (1579 s, on 06839e8); after final 9's merge, palstep, qcom, engine_routes and turns again: 0 failed. faultcheck on palstep (no fault lines) and qcom: compared.
- **faultcheck on all vectors:** 156 files with fault lines; 154
  compared; sosdigi and xninit carry no digests, as before.
- **cargo clippy --release --all-targets:** exit 0, no warnings (crate
  and view/).
- **Engine defaults run:** turns + 24 engine_* tests, 25 binaries pass.
