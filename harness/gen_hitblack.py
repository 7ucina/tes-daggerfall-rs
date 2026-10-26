"""A monster's hit 2F02C whose fatigue drain runs the black-out 2F369 for
real (two weeks of time passing, the screen, the clock waited on):
gen_crime.py run with PART = 'hitblack' (tests/vectors/hitblack.txt,
tests/crime.rs). Its block draws from its own stream (seed * 1000 + 2)."""
import os
import runpy
import sys

if False:
    import gen_crime  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_crime.py'), init_globals={'PART': 'hitblack'}, run_name='__main__')
