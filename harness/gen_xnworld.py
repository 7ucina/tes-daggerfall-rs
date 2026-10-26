"""XnGine's outdoor world maps (src/xnworld.rs, tests/xnworld.rs): the
camera set C2FF5 (the camera's quarter and the three beside it read from
WOODS.WLD, grown, tiled, C3EFE and C3FCB) and the per-frame scroll C2E05,
on the scene session started outdoors (harness/scene.py, outside
Privateer's Hold; Engine::scene_at on the port's side).

Each case restores the session, puts XnGine's camera ([C23C4], [C23CC])
at the case's world place, runs C2FF5, then (scroll cases) moves the
camera by the case's offsets and runs C2E05. Compared: the four maps
(heights [C28BC], tiles [C28C0], kinds [C28C4], the fourth [C28C8]: 101h
rows of 100h each - C3FCB reads the row past the last), the scratch at
[147954] (10100h) and XnGine's world variables C2300..C2A00.

    gen_xnworld.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  case N | x z dx dz | ok | maps <h> <t> <k> <f> scratch <s> vars <v>
dx = dz = 0 runs no scroll. A fault: `| fault ...`."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 200_000_000
CAM_X, CAM_Z = 0xC23C4, 0xC23CC
ORIGIN_Z, WIDTH, HEIGHT = 0xC23D4, 0xC27ED, 0xC27F1
MAPS = (0xC28BC, 0xC28C0, 0xC28C4, 0xC28C8)
SCRATCH = 0x147954
MAP_LEN = 0x10100


def digests(e):
    maps = ' '.join('%08x' % fnv(e.read(e.u32(p), MAP_LEN)) for p in MAPS)
    return 'maps %s scratch %08x vars %08x' % (
        maps, fnv(e.read(e.u32(SCRATCH), MAP_LEN)), fnv(e.read(0xC2300, 0x700)))


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    rng = random.Random(seed)
    s = Scene(exe, game, start=(17, 179, 't'))
    e = s.e
    width, height, origin = e.u32(WIDTH), e.u32(HEIGHT), e.u32(ORIGIN_Z)
    for n in range(count):
        s.restore()
        if n == 0:
            # where the session's camera is
            x, z = e.u32(CAM_X), e.u32(CAM_Z)
        else:
            kind = rng.randrange(4)
            col = rng.randrange(width)
            row = rng.randrange(height)
            if kind == 0:       # the world's edges: the neighbours past them
                col = rng.choice((0, 1, width - 2, width - 1))
                row = rng.choice((0, 1, height - 2, height - 1, row))
            x = (col << 15) + rng.randrange(0x8000)
            z = (origin - (row << 15) - rng.randrange(0x8000)) & 0xFFFFFFFF
        if n % 2 == 0:
            dx = dz = 0
        else:
            # near a quarter's edge and over it
            dx, dz = rng.randint(-0x6000, 0x6000), rng.randint(-0x6000, 0x6000)
        head = 'case %d | %d %d %d %d' % (n, x, z, dx, dz)
        e.w32(CAM_X, x)
        e.w32(CAM_Z, z)
        try:
            e.call(0xC2FF5, budget=BUDGET)
            if dx or dz:
                e.w32(CAM_X, (x + dx) & 0xFFFFFFFF)
                e.w32(CAM_Z, (z + dz) & 0xFFFFFFFF)
                e.call(0xC2E05, budget=BUDGET)
        except emu.GameExit:
            print('%s | exit %s' % (head, ' '.join(s.log)), flush=True)
            continue
        except (emu.Fault, emu.Hang) as x_:
            print('%s | %s %s' % (head, 'fault' if isinstance(x_, emu.Fault) else 'hang', x_), flush=True)
            continue
        print('%s | ok | %s' % (head, digests(e)), flush=True)


if __name__ == '__main__':
    main()
