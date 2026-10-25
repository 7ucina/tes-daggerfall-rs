"""Per-frame input 425F2 (src/input.rs, tests/spellbook.rs's input test):
gen_spellbook.py run with PART = 'input', printed to
tests/vectors/input.txt - the book's world, so casting the last spell
again runs for real (see gen_spellbook.inputs)."""
import os
import runpy
import sys

if False:
    import gen_spellbook  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_spellbook.py'), init_globals={'PART': 'input'}, run_name='__main__')
