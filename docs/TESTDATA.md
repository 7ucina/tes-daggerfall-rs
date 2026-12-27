# The test data

`tests/vectors/*.txt` holds what the original program did in each generated
case: numbers, addresses, digests and the case's own seeds and writes. The
tests replay the cases in the port and compare. It is 640 MB, so the
published repository leaves it out; a test that finds none stops with "no
test data" and this file's name. Building and playing need none of it.

Make it from your own copy of the game (docs/DEVELOPING.md, "Working", for the setup;
1.07.213's FALL.EXE and ARENA2 in `re/game`). One file:

    .venv/bin/python -I harness/gen_monhit.py re/game/FALL.EXE > tests/vectors/monhit.txt

`tools/regen_check.sh DIR` makes every file into DIR/regen.*, with each
one's arguments (its GENS list), and compares them with those here.

The tests need the game itself too (`DAGGER_EXE`); `DAGGER_SKIP=1` skips
what asks for it.

`tools/slim.py DEST` makes the published copy from the full repository. Commit
ids named in the notes under docs/ are the full repository's.
