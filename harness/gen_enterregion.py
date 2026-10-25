"""The region-backed half of gen_enter.py (its region block and aims 2-4,
printed to tests/vectors/enterregion.txt): the same script run with
PART = 'region', so regen_check can run the two halves in parallel.
Each block draws from its own stream (seed * 1000 + k) and starts its
own sessions, so its lines are the ones the single run printed."""
import os
import runpy
import sys

if False:
    import gen_enter  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_enter.py'), init_globals={'PART': 'region'}, run_name='__main__')
