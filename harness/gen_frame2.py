"""The second half of gen_frame.py's cases (printed to
tests/vectors/frame2.txt): the same script run with PART = 2, its cases
drawn from their own stream (seed * 1000 + 7), so regen_check can run the
two halves in parallel."""
import os
import runpy
import sys

if False:
    import gen_frame  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_frame.py'), init_globals={'PART': 2}, run_name='__main__')
