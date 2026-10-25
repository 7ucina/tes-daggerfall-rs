"""The save loader's whole tree section (7AB25..7ACC1) with the area entry
876AD for real, on a world saved first by the tree saver (7A71E..7A87B):
gen_burial.py run with PART = 'tree' (tests/vectors/loadtreearea.txt,
tests/burial.rs)."""
import os
import runpy
import sys

if False:
    import gen_burial  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_burial.py'), init_globals={'PART': 'tree'}, run_name='__main__')
