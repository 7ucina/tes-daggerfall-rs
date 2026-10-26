"""Whole-frame vectors of a real scene (harness/scene.py: main's own
set-up, Privateer's Hold): the state the loaders left, then N frames of
main's loop body 1025B run back to back, each with the 320x200 screen's
digest and the game's data. The renderer rounds match these; nothing in
the port builds this session yet (XnGine's init 4FDB8 and the game's
init 4ED36 aren't ported), so no test replays it yet.

    gen_scene.py FALL.EXE GAME_DIR [seed [frames]]

Lines:
  scene | tex <132F6C..1343F0 digest> heap <XnGine texture heap digest>
        | dgroup <170000..1B6000> arena <1000000..arena top> top <hex>
  frame N | screen <digest> | dgroup <digest> arena <digest>
(a fault or game exit ends the file with `frame N | fault ...`/`exit ...`.)"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

TEX = (0x132F6C, 0x1343F0 - 0x132F6C)   # 135D00's record table, use counts, globals
BUDGET = 60_000_000


def digests(s):
    e = s.e
    top = s.d.arena
    return 'dgroup %08x arena %08x' % (fnv(e.read(0x170000, 0x1B6000 - 0x170000)),
                                       fnv(e.read(0x1000000, top - 0x1000000)))


def main():
    exe, game = sys.argv[1], sys.argv[2]
    frames = int(sys.argv[4]) if len(sys.argv) > 4 else 4
    s = Scene(exe, game)
    e = s.e
    heap, size = e.u32(0x1343DC), e.u32(0x1343C4)
    print('scene | tex %08x heap %08x | %s top %x | %s' % (
        fnv(e.read(*TEX)), fnv(e.read(heap, size)) if heap else 0, digests(s),
        s.d.arena, ' '.join(s.log)))
    for n in range(frames):
        try:
            e.call(0x1025b, budget=BUDGET)
        except emu.GameExit:
            print('frame %d | exit %s' % (n, ' '.join(s.log)))
            return
        except (emu.Fault, emu.Hang) as x:
            print('frame %d | %s %s' % (n, 'fault' if isinstance(x, emu.Fault) else 'hang', x))
            return
        print('frame %d | screen %08x | %s' % (n, fnv(s.screen()), digests(s)), flush=True)


if __name__ == '__main__':
    main()
