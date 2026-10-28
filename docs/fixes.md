# Optional fixes

The port is the original to the byte, bugs included: that is what lets
every routine be checked against FALL.EXE running under the emulator.
The fixes mode corrects the original's own bugs only when asked, so the
faithful game and the corrected one never mix by accident.

    dagger-view --fixes            every fix
    dagger-view --fix A,B          the fixes named
    dagger-view --list-fixes       what there is

In code: `Options::fixes` (a mask) into `Machine::fixes` at the new game;
a routine tests `m.fix(&fixes::NAME)`. Off - the default for the Engine,
every test, the harness and dagger-view - nothing changes.

## The contract

1. **Off is the original.** A fix's branch is the only change; with its
   bit clear the routine runs exactly as before, and every existing test
   and vector still passes untouched.
2. **The bug is shown in the original first.** A fix names a concrete case
   the original gets wrong when run under the harness (unicorn), with what
   it did and what it should have done (docs/fixes-catalogue.md).
3. **One test, both sides.** Each fix has a test (tests/fixes_*.rs) that
   runs the case with the fix off - the original's result, matched against
   the generator's vectors where the routine has them - and with it on -
   the corrected result.
4. **Smallest change.** A fix corrects the faulty logic where it is, at the
   routine the bug lives in; it doesn't redesign. A fix that would change
   the save files' format says so here.
5. **Listed.** A `Fix` in src/fixes.rs (`ALL`), with its bit (never
   reused), its name, a line of what it corrects and its cause (address,
   logic); and a line in the table below.

## Fixes

| Fix | Corrects | Cause | Test |
|---|---|---|---|
| (none yet) | | | |
