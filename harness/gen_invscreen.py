"""The inventory window drawn for real (src/invwin.rs with src/screen.rs
and src/image.rs; tests/invwin.rs's screen test): gen_invwin.py run with
PART = 'screen' - 92ED8 only, XnGine's copies, the text, the doll's copy,
the item pictures and marks through the sprite C0700 unstubbed, the
window's pictures the game's own files, the screen's digest compared."""
import os
import runpy
import sys

if False:
    import gen_invwin  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_invwin.py'), init_globals={'PART': 'screen'}, run_name='__main__')
