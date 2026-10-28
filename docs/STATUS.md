# Status (2026-10-28, master 77b5624 + audit-7's fixes)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-7.md (this audit), audit-6.md, audit-5.md,
audit-4.md, audit-3.md, audit-2.md, audit-coverage.md and reach.md.

**Verdict at audit-7: not done** - the short list under "Remaining work" below.

## Done

- **Routines.** Nothing is left in coverage.py's open classes
  (`ported`, `exercised`, `hooked`, `none-*`) for game code, the
  libraries or XnGine. Game code (2298 routines, 574 KB): **94.6%
  tested**, 4.6% dead, 0.7% modelled/stubbed, 0.1% unreachable.
  Libraries (758, 98.5 KB): 39.0% tested, 32.4% unreachable behind named
  guards, 18.8% modelled/stubbed, 9.8% dead. XnGine (358, 81 KB): **97.5%
  tested**, 2.4% stubbed, 0.1% dead. `tools/coverage.py --classes
  --traces DIR` reproduces this (DIR from tools/trace_reach.py per
  generator). A dead/stubbed/modelled/unreachable note now decides a
  routine's class before the static rule (fin-H).
- **Reachability.** All 255 generators traced at full case count:
  2792 routines run under some differential test (audit-7); every
  routine counted tested is among them, no dead or unreachable one is;
  every inline note's routine runs in its own test's trace. Every dead note re-checked with rawrefs/fixrefs,
  every library unreachable note with libguards.
- **Tests.** 255 generators and vector files, 267 test binaries. Every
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
- **Engine defaults.** 44 addresses over turns and every engine_* test:
  37 answered by default (hardware/extender, the shut-down, the fatal
  box, input-fed screens, the four-argument form) and 7 only marked
  `noop` - CE8A0 (int 33h's sensitivities read) still to own
  (Remaining 1). `tools/silent_hooks.py`: 0 silent; `--stores`: two
  model stand-ins (FrameHooks::stale, FlcHooks::dac_read).
- **Fed input.** Every Engine input loop on dagger-view's paths presents
  a frame or lets its key go through the feed (audit-7's sweep; the
  intro's and questionnaire's input, the sheet's and logbook's Escape
  and the note editor fixed by fin-I and audit-7).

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

## Remaining work (audit-7.md)

audit-6's six items are closed (fin-A..fin-I, and audit-7's fixes:
the intro's and questionnaire's fed input, the sheet's and logbook's
Escape, the note box's clear, the automap's slice edge, fin-D's dead
arms removed). Left:

1. **CE8A0** (int 33h's sensitivities read) answered by default in the
   Engine (`ControlsHooks::mouse_get`): own it as the hardware read it
   is, or run `xninit::mouse_get` with an answer that keeps the bytes.
2. **About 21 old survivors last-4's sweep didn't list** (it took only
   those written as "not reached by the data"): a building's automap
   (~6, turns block 18 reaches them), sosez's rewind / lock list (~6,
   audio-5), Custom's drawing hooks and name limit (3), enginecast's
   paper_doll, 68B1B's route with sound on, apply_input's C8h loop,
   screen.rs's height-0 glyph (2), two unapplied mutants.
3. **Three weak equivalence arguments** (true of the test, not shown for
   the game): screens-9's 3EEE0 memset, routing-2's 6B376 `while` under
   a fed mouse, damage-terrain's 8000h move.

audit-7.md splits these into four parallel rounds.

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

## Checks at this audit (audit-7.md)

- **LEAKCHECK=1 tools/test_all.sh:** 267 binaries, 0 failed (1496 s).
- **faultcheck on all vectors:** 156 files with fault lines; 154
  compared, 0 uncompared; sosdigi and xninit carry no digests, as before.
- **cargo clippy --release --all-targets:** exit 0, no warnings (crate
  and view/), before and after audit-7's fixes.
- **Full trace:** 255 generators at full case count; 2792 routines run;
  every tested routine runs in some trace; no dead or unreachable one
  does; every inline note runs in its test's trace.
- **Engine defaults run:** turns + every engine_* test pass.
