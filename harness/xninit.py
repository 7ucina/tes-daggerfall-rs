"""XnGine's init (4FDB8, a step of main's boot that dos.boot stops short
of) run for real on a booted session, for generators that need the 3D
renderer's tables: the reciprocals 147980/148980, the colour dwords
149980, the per-row table around 1218C0, the row offsets 142950, the
view's size and screen.

It sets the video mode (int 10h), the mouse (int 33h), DPMI memory and
the DOS calls dos.py models. One thing the harness can't give it is
time: CE918 waits EAX ticks of the BIOS clock [46C], which only a timer
interrupt moves. `init` stubs CE918 to move [46C] on by EAX and returns
the waits it was asked for.

    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    waits = xninit.init(e)        # then dos.Snapshot(e, d)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402


def init(e, budget=300_000_000):
    """Run 4FDB8; the tick counts CE918 was asked to wait. Raises what
    emu.call raises if the init doesn't return."""
    waits = []

    def wait(m):
        waits.append(m.reg('eax'))
        e.w32(0x46c, (e.u32(0x46c) + m.reg('eax')) & 0xffffffff)

    e.stub(0xce918, wait)
    e.call(0x4fdb8, budget=budget)
    return waits


if __name__ == '__main__':
    import dos
    from fill import fnv

    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    try:
        print('waits', init(e))
    except (emu.Fault, emu.Hang, emu.GameExit) as x:
        print('stopped: %s %s' % (type(x).__name__, x))
    for a, n in [(0x147980, 0x400), (0x148980, 0x400), (0x149980, 0x400), (0x1218C0 - 0x400, 0x800),
                 (0x142950, 0x320), (0x142930, 0x20), (0x143550, 4)]:
        b = e.read(a, n)
        print('%X+%X: %d nonzero, fnv %08x' % (a, n, sum(1 for x in b if x), fnv(b)))
