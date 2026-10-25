"""The custom-class screens' menus with their per-frame input 425F2 run
for real (src/custom.rs, tests/custom.rs's input test): gen_custom.py run
with PART = 'input', printed to tests/vectors/custominput.txt."""
import os
import runpy
import sys

if False:
    import gen_custom  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_custom.py'), init_globals={'PART': 'input'}, run_name='__main__')
