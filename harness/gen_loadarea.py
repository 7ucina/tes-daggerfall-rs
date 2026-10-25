"""Vectors for the save loader's area load (save.rs's load_header: 7A983's
tree section header 7AB25..7AC54, 876AD for real on real regions):
gen_burial.py run with PART = 'load', printed to tests/vectors/loadarea.txt.

    gen_loadarea.py FALL.EXE GAME_DIR [SEED [COUNT]]"""
import os
import runpy
import sys
if False:
    import gen_burial  # noqa: F401 - for tools/regen_key.py's dependency scan
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_burial.py'), init_globals={'PART': 'load'}, run_name='__main__')
