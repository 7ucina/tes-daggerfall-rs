"""The view's pictures drawn into the screen for real (src/hud.rs with
src/screen.rs, tests/hud.rs's screen test): gen_hud.py run with PART =
'screen' - XnGine's 2D copies unstubbed, the frame's digest compared."""
import os
import runpy
import sys

if False:
    import gen_hud  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_hud.py'), init_globals={'PART': 'screen'}, run_name='__main__')
