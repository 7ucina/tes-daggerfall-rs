"""The object pass 140284 (gen_poly.py's PART 'obj', printed to
tests/vectors/objpass.txt): gen_poly's session and line format, its own
stream (seed * 1000 + 7)."""
import os
import runpy
import sys

if False:
    import gen_poly  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_poly.py'), init_globals={'PART': 'obj'}, run_name='__main__')
