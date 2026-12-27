# Working on the port

Each ported routine is compared with the original, running under an
emulator, on thousands of generated cases (harness/gen_*.py ->
tests/vectors -> tests/*.rs). The port keeps the original's behaviour
exactly, bugs included; where the original faults, the port returns `None`.
docs/HARNESS.md is the method in full.

## Your own game files

None of the game's files are in this repository: no program, art, sound,
music or saved games; the README's screenshot is the one picture of its
art. A few of the program's short messages and small tables are quoted in
the source where a routine is about them. The crate reads your own
FALL.EXE at run time (`DAGGER_EXE`, or `../ESdagger/DAGGER/FALL.EXE`).
`re/` (flat image, Ghidra project, decompiled C) is git-ignored. Vectors
hold only numbers and digests; case memory is rebuilt from seeds
(harness/fill.py = tests/common::fill).

## Layout of FALL.EXE

Watcom C/C++32, LE, three objects at their preferred bases:

- 10000h  game code, compiled C (84 source files, see tools/modules.py)
- C0000h  XnGine, Bethesda's engine: assembly code and data interleaved
- 170000h DGROUP: strings and initialised data

Calls use Watcom's register convention (EAX, EDX, EBX, ECX, then stack).

## Working

    python3 -m venv .venv && .venv/bin/pip install unicorn capstone
    .venv/bin/python -I harness/le.py re/game/FALL.EXE re/FALL.flat
    # Ghidra headless (tools/ghidra/*.java) -> re/decomp/fall.c, functions.tsv
    .venv/bin/python -I harness/gen_monhit.py re/game/FALL.EXE > tests/vectors/monhit.txt
    cargo test --release

The tests' data (tests/vectors, 640 MB) is not in the published repository:
docs/TESTDATA.md says how to make it from your own game. Building and
playing need none of it.
