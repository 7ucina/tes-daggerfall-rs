"""The held spells' part of gen_diseaseday.py (its aimed block 3, printed
to tests/vectors/diseasespell.txt): the equipment taken off and put back
on (66B7A/66C5B/8AF3E) with items holding cast-when-held spells, started
for real (96CCF -> 5AFD5), on sessions stubbed as gen_effect.py stubs the
effect runtime. The same script run with PART = 'spell', so regen_check
runs the two in parallel; the block draws from its own stream (seed *
1000 + 3) and starts its own sessions."""
import os
import runpy
import sys

if False:
    import gen_diseaseday  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_diseaseday.py'), init_globals={'PART': 'spell'}, run_name='__main__')
