"""Main's loop 10010 (tests/frame.rs's mainloop, src/mainloop.rs): gen_frame.py
run with PART = 'main', each frame one turn of the loop (101BE back to
101BE) - the frame 1025B, then the frame counter CE7BB and the input
425F2, or 50E3F and the restart when [195D7C] < 0 - its cases from their
own stream (seed * 1000 + 9), printed to tests/vectors/mainloop.txt."""
import os
import runpy
import sys

if False:
    import gen_frame  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_frame.py'), init_globals={'PART': 'main'}, run_name='__main__')
