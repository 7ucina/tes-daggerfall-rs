"""The rest screen drawn for real (src/rest.rs with src/screen.rs,
tests/restloop.rs's screen test): gen_restloop.py run with PART =
'screen' - the clear, XnGine's copies and the hours' text unstubbed, the
screen's digest compared."""
import os
import runpy
import sys

if False:
    import gen_restloop  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_restloop.py'), init_globals={'PART': 'screen'}, run_name='__main__')
