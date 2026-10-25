"""Vectors for the court's way out of a building (crime.rs's to_court:
20D09..20D33 in 20C87, 876AD for real on real regions): gen_burial.py run
with PART = 'court', printed to tests/vectors/court.txt.

    gen_court.py FALL.EXE GAME_DIR [SEED [COUNT]]"""
import os
import runpy
import sys
if False:
    import gen_burial  # noqa: F401 - for tools/regen_key.py's dependency scan
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_burial.py'), init_globals={'PART': 'court'}, run_name='__main__')
