"""XnGine's outdoor world maps (src/xnworld.rs, tests/xnworld.rs): the
camera set C2FF5 (the camera's quarter and the three beside it read from
WOODS.WLD, grown, tiled, C3EFE and C3FCB) and the per-frame scroll C2E05,
on the scene session started outdoors (harness/scene.py, outside
Privateer's Hold; Engine::scene_at on the port's side).

Each case restores the session, puts XnGine's camera ([C23C4], [C23CC])
at the case's world place, runs C2FF5, then (scroll cases) moves the
camera by the case's offsets and runs C2E05, then (a second place given)
C2FF5 again there, and last the quarter tiles C3A60 for quarter N & 3.
Compared: the four maps (heights [C28BC], tiles [C28C0], kinds [C28C4],
the fourth [C28C8]: 101h rows of 100h each - C3FCB reads the row past the
last), the scratch at [147954] (10100h) and XnGine's world variables
C2300..C2A00.

The places: random; at the world's edges, scrolled past a mark towards
them inside the edge cell (C2E05's edge refusals); in the highest-seeded
fractal cells of WOODS.WLD (the mountains: steep cells, the top height
band in C3A60); set mid-cell, then scrolled inside it to a corner past
both marks (two loads in one pass); scrolled to
exactly [C28AB] / [C28AF] into the cell (the near and far tests' ties);
and a second set at the cell just past the cell-table window C3301 read
(its refill test's tie).

    gen_xnworld.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  case N | x z dx dz x2 z2 | ok | maps <h> <t> <k> <f> scratch <s> vars <v>
dx = dz = 0 runs no scroll, x2 = z2 = 0 no second set. A fault:
`| fault ...`."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 200_000_000
CAM_X, CAM_Z = 0xC23C4, 0xC23CC
ORIGIN_Z, WIDTH, HEIGHT = 0xC23D4, 0xC27ED, 0xC27F1
NEAR, FAR = 0xC28AB, 0xC28AF
WINDOW_N, WINDOW_AT = 0xC234A, 0xC234E
MAPS = (0xC28BC, 0xC28C0, 0xC28C4, 0xC28C8)
SCRATCH = 0x147954
MAP_LEN = 0x10100


def digests(e):
    maps = ' '.join('%08x' % fnv(e.read(e.u32(p), MAP_LEN)) for p in MAPS)
    return 'maps %s scratch %08x vars %08x' % (
        maps, fnv(e.read(e.u32(SCRATCH), MAP_LEN)), fnv(e.read(0xC2300, 0x700)))


def high_cells(game, n):
    """The `n` fractal cells of WOODS.WLD with the highest seeds."""
    with open(os.path.join(game, 'ARENA2', 'WOODS.WLD'), 'rb') as f:
        d = f.read()
    width, height = struct.unpack_from('<II', d, 4)
    best = []
    for c in range(width * height):
        off = struct.unpack_from('<I', d, 0x90 + 4 * c)[0]
        if d[off + 9] & 0x1F == 0:
            best.append((max((b + 0x80) & 0xFF for b in d[off + 0x16:off + 0x2F]), c))
    best.sort(reverse=True)
    return [c for _, c in best[:n]]


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    rng = random.Random(seed)
    s = Scene(exe, game, start=(17, 179, 't'))
    e = s.e
    width, height, origin = e.u32(WIDTH), e.u32(HEIGHT), e.u32(ORIGIN_Z)
    near, far = e.u32(NEAR), e.u32(FAR)
    high = high_cells(game, 200)

    def place(col, row, fx=None, fz=None):
        fx = rng.randrange(0x8000) if fx is None else fx
        fz = rng.randrange(0x8000) if fz is None else fz
        return (col << 15) + fx, (origin - (row << 15) - fz) & 0xFFFFFFFF

    for n in range(count):
        s.restore()
        dx = dz = x2 = z2 = 0
        kind = n % 6 if n else -1
        if kind == -1:
            # where the session's camera is
            x, z = e.u32(CAM_X), e.u32(CAM_Z)
        elif kind == 0:
            x, z = place(rng.randrange(width), rng.randrange(height))
            if n % 4 == 1:
                dx, dz = rng.randint(-0x6000, 0x6000), rng.randint(-0x6000, 0x6000)
        elif kind == 1:
            # a world edge, scrolled towards it inside the edge cell: past
            # the near or far mark, so only the edge test refuses the load
            side = rng.randrange(4)
            col = (0, width - 1, rng.randrange(width), rng.randrange(width))[side]
            row = (rng.randrange(height), rng.randrange(height), 0, height - 1)[side]
            x, z = place(col, row, 0x4000, 0x4000)
            lo, hi = rng.randrange(0, (near << 8) + 1), rng.randrange(far << 8, 0x8000)
            # x grows to the east; z's in-cell place grows as z falls
            dx, dz = ((lo - 0x4000, 0), (hi - 0x4000, 0), (0, 0x4000 - lo), (0, 0x4000 - hi))[side]
        elif kind == 2:
            c = rng.choice(high)
            x, z = place(c % width, c // width)
            if rng.randrange(2):
                dx, dz = rng.randint(-0x6000, 0x6000), rng.randint(-0x6000, 0x6000)
        elif kind == 3:
            # set mid-cell, then scrolled inside the cell to a corner past
            # both marks: two quarters loaded in one pass
            x, z = place(rng.randrange(1, width - 1), rng.randrange(1, height - 1), 0x4100, 0x4100)
            fx = rng.choice((rng.randrange(0, (near << 8) + 1), rng.randrange(far << 8, 0x8000)))
            fz = rng.choice((rng.randrange(0, (near << 8) + 1), rng.randrange(far << 8, 0x8000)))
            dx, dz = fx - 0x4100, 0x4100 - fz
        elif kind == 4:
            # in the cell exactly at the near or far mark (x or z)
            col, row = rng.randrange(1, width - 1), rng.randrange(1, height - 1)
            x, z = place(col, row, 0x4000, 0x4000)
            mark = rng.choice((near, far))
            at = (mark << 8) + rng.randrange(0x100)
            if rng.randrange(2):
                dx = (col << 15) + at - x
            else:
                dz = (origin - (row << 15) - at - z) & 0xFFFFFFFF
                dz = dz - (1 << 32) if dz >= 1 << 31 else dz
            if dx == 0 and dz == 0:
                dx = 1
        else:
            # a set, then a set at the cell just past the table window
            col, row = rng.randrange(width), rng.randrange(height)
            x, z = place(col, row)
            x2 = z2 = -1
        head_xy = [x, z, dx, dz]
        e.w32(CAM_X, x)
        e.w32(CAM_Z, z)
        try:
            e.call(0xC2FF5, budget=BUDGET)
            if dx or dz:
                e.w32(CAM_X, (x + dx) & 0xFFFFFFFF)
                e.w32(CAM_Z, (z + dz) & 0xFFFFFFFF)
                e.call(0xC2E05, budget=BUDGET)
            if x2 == -1:
                c = e.u32(WINDOW_AT) + e.u32(WINDOW_N)
                c = min(c, width * height - 1)
                x2, z2 = place(c % width, c // width)
                e.w32(CAM_X, x2)
                e.w32(CAM_Z, z2)
                e.call(0xC2FF5, budget=BUDGET)
            e.call(0xC3A60, eax=n & 3, budget=BUDGET)
        except emu.GameExit:
            print('case %d | %d %d %d %d %d %d | exit %s' % (n, *head_xy, x2, z2, ' '.join(s.log)), flush=True)
            continue
        except (emu.Fault, emu.Hang) as x_:
            print('case %d | %d %d %d %d %d %d | %s %s' % (n, *head_xy, x2, z2, 'fault' if isinstance(x_, emu.Fault) else 'hang', x_), flush=True)
            continue
        print('case %d | %d %d %d %d %d %d | ok | %s' % (n, *head_xy, x2, z2, digests(e)), flush=True)


if __name__ == '__main__':
    main()
