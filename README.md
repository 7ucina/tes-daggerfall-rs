# daggerfall-port

A routine-by-routine Rust port of The Elder Scrolls II: Daggerfall
(FALL.EXE 1.07.213), checked against the original running under an
emulator, in the manner of the Arena port next door.

Each ported routine is compared with the original on thousands of
generated cases (harness/gen_*.py -> tests/vectors -> tests/*.rs). The
port keeps the original's behaviour exactly, bugs included; where the
original faults, the port returns `None`.

This is an unofficial fan project, not affiliated with or endorsed by
Bethesda Softworks or ZeniMax Media. You need your own copy of the game.

## Your own game files

Nothing derived from the game is in this repository: no code, no data,
no text. The crate reads your own FALL.EXE at run time (`DAGGER_EXE`, or
`../ESdagger/DAGGER/FALL.EXE`). `re/` (flat image, Ghidra project,
decompiled C) is git-ignored. Vectors hold only numbers and digests;
case memory is rebuilt from seeds (harness/fill.py = tests/common::fill).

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
