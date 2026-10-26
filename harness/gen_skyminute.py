"""sky.c's minute of the sky 34F3F (time passing calls it each minute) with
its orbit 351B6 (src/sky.rs `minute`, tests/skyminute.rs) on the scene
session (harness/scene.py, outdoors at (17, 179)).

Each case restores the session and sets, the same way on both sides: the
minutes [195BF4] (random, near the orbits' turns 9C4h and DACh and the
day's 5A0h often), the view's turns [1959B8]/[1959BC] and the vehicle's
headings (+1, +3 words of [195A98]); then runs 34F3F.

    gen_skyminute.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  case N | MIN YAWTURN PITCHTURN H1 H3 | ok | st <digest>
(`| fault ...` where the original stops). st: XnGine's view headings
(C23B8, 12 bytes), its matrices (136E00, 48h bytes) and the sun's and
moon's (198580..1985C0)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 2_000_000
STATE = [(0xC23B8, 12), (0x136E00, 0x48), (0x198580, 0x40)]


def case(rng):
    k = rng.randrange(6)
    if k == 0:
        t = rng.randrange(1 << 32)
    elif k == 1:   # near a turn of the sun's orbit, the moon's, or a day
        p = rng.choice((0x9C4, 0xDAC, 0x5A0))
        t = (rng.randrange(1, 4000) * p + rng.randrange(-3, 4)) & 0xFFFFFFFF
    elif k == 2:   # the moon's phase from 1680h minutes on, past the top
        t = (0x1_0000_0000 - 0x1680 + rng.randrange(-8, 8)) & 0xFFFFFFFF
    else:
        t = rng.randrange(0x7EC2A, 0x7EC2A + 0x200000)
    turns = [rng.choice((0, rng.randrange(1 << 32), rng.randrange(-0x900, 0x900) & 0xFFFFFFFF)) for _ in range(2)]
    heads = [rng.choice((0, rng.randrange(0x10000), rng.randrange(0x7F0, 0x810))) for _ in range(2)]
    return [t] + turns + heads


def setup(e, c):
    e.w32(0x195BF4, c[0])
    e.w32(0x1959B8, c[1])
    e.w32(0x1959BC, c[2])
    v = e.u32(0x195A98)
    e.w16(v + 1, c[3])
    e.w16(v + 3, c[4])


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1200
    s = Scene(exe, game, start=(17, 179, 't'))
    e = s.e
    rng = random.Random(seed)
    print('start 17 179 t', flush=True)
    for n in range(count):
        s.restore()
        c = case(rng)
        setup(e, c)
        head = 'case %d | %s' % (n, ' '.join('%x' % v for v in c))
        try:
            e.call(0x34F3F, budget=BUDGET)
        except (emu.Fault, emu.Hang) as x:
            print('%s | fault %s' % (head, x), flush=True)
            continue
        st = b''.join(e.read(a, n_) for a, n_ in STATE)
        print('%s | ok | st %08x' % (head, fnv(st)), flush=True)


if __name__ == '__main__':
    main()
