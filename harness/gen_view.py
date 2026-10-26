"""The game's 3D view 10B11 (frame.rs's `camera`) on the scene session
(harness/scene.py: main's own set-up, Privateer's Hold), as the Engine
draws it (src/view.rs, tests/view.rs): the camera, XnGine's view set-up
(135E90, 12A4F0, 136AB4, 137000, 137725), the world's objects into the
queues (82DF6, with the models through the cache 85163 and their
pictures 135D00 loaded for real), and the frame (12A870: the polygons,
the spans, the flats).

The test builds the same session (Engine::scene) and runs `camera`. Each
case restores the session, moves the camera (its object's x, z and the
heading's turns [1959B8]/[1959BC]) by the case's offsets, then runs 10B11.

    gen_view.py FALL.EXE GAME_DIR [seed [count]]

Odd cases show the markers ([1A5C25] = 1: file 0C7h's flats and kind
22h's objects drawn).

Lines:
  case N | dx dz yaw pitch markers | ok | screen <digest> xn <digest>
`xn`: XnGine's data and code C0000..160000 after the frame (the queues,
the lights, the surfaces, the patched immediates), the DOS model's last
read length [C0BA8] taken as 0 (the port's disk model keeps its own).
(a fault or game exit: `| fault ...` / `| exit ...`). Case 0 is the
session as it is (no offsets).

After the `count` cases at Z.CFG's start (Privateer's Hold, a dungeon),
blocks started elsewhere (scene.py's `start`, Engine::scene_at), each
opened by a line
  start REGION LOCATION d|t
and each with its own random stream and its own first case as set up:
outside Privateer's Hold, outside two other locations, and a town with
its buildings (region 23)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 60_000_000
CAMERA = 0x195AA4
TURN_YAW, TURN_PITCH = 0x1959B8, 0x1959BC
MARKERS = 0x1A5C25
XN, XN_END = 0xC0000, 0x160000


# (region, location, kind, cases) of the blocks after Z.CFG's start
STARTS = [(17, 179, 't', 8), (17, 0, 't', 6), (5, 3, 't', 6), (23, 0, 't', 10)]
# then the climates and places the first blocks lack (scenes.md): a
# desert (C2881 2), mountains (1), the other climate bytes E3h, E5h and
# E8h, Daggerfall itself, and two flooded dungeons (the camera moved into
# a block of theirs with water, the level that block's +19h)
MORE = [(0, 15, 't', 6), (1, 53, 't', 6), (22, 5, 't', 5), (20, 2, 't', 5),
        (32, 9, 't', 5), (17, 1231, 't', 6), (1, 279, 'w', 8), (16, 270, 'w', 6)]
WATER = 0x12DE00


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 8
    n = block(Scene(exe, game), random.Random(seed), count, 0)
    for i, (region, location, kind, cases) in enumerate(STARTS + MORE):
        s = Scene(exe, game, start=(region, location, 'd' if kind == 'w' else kind))
        if kind == 'w':
            x, z, level = flooded(s)
            print('start %d %d d water %d %d %d' % (region, location, x, z, level), flush=True)
        else:
            print('start %d %d %s' % (region, location, kind), flush=True)
        n = block(s, random.Random(seed * 1000 + i + 1), cases, n)


def flooded(s):
    """The dungeon's grid cell (32x32 of 400h: 9A915's, as 3478D asks)
    nearest the camera whose block has water: the camera put at its
    middle and the water's level [12DE00] set from the block's +19h
    (3478D's); the session's snapshot taken again so each case starts
    there."""
    e = s.e
    cam, world = e.u32(CAMERA), e.u32(0x195AC4)
    sx = (e.u32(cam + 7) - e.u32(world + 7) + e.u32(0x195CE0)) & 0xFFFFFFFF
    sz = (e.u32(cam + 0xF) - e.u32(world + 0xF) + e.u32(0x195CE4)) & 0xFFFFFFFF
    found = []
    for cz in range(32):
        for cx in range(32):
            x = (e.u32(world + 7) - e.u32(0x195CE0) + cx * 0x400 + 0x200) & 0xFFFFFFFF
            z = (e.u32(world + 0xF) - e.u32(0x195CE4) + cz * 0x400 + 0x200) & 0xFFFFFFFF
            b = e.call(0x9A915, eax=x, edx=z) & 0xFFFFFFFF
            if not b:
                continue
            level = e.u16(b + 0x19)
            level = level - 0x10000 if level & 0x8000 else level
            if level != 10000:
                d = abs(cx * 0x400 + 0x200 - s32(sx)) + abs(cz * 0x400 + 0x200 - s32(sz))
                found.append((d, x, z, level))
    if not found:
        raise SystemExit('no flooded block')
    _, x, z, level = min(found)
    e.w32(cam + 7, x)
    e.w32(cam + 0xF, z)
    e.w32(WATER, level & 0xFFFFFFFF)
    s.snap = dos.Snapshot(e, s.d)
    return s32(x), s32(z), level


def s32(v):
    return v - 2**32 if v & 0x80000000 else v


def block(s, rng, count, first):
    """`count` cases on the session `s`, numbered from `first`; the next
    case's number."""
    e = s.e
    for n in range(first, first + count):
        s.restore()
        if n == first:
            dx = dz = yaw = pitch = 0
        else:
            dx, dz = rng.randint(-160, 160), rng.randint(-160, 160)
            yaw, pitch = rng.randint(0, 0x7FF), rng.randint(-120, 120) & 0xFFFFFFFF
        cam = e.u32(CAMERA)
        e.w32(cam + 7, (e.u32(cam + 7) + dx) & 0xFFFFFFFF)
        e.w32(cam + 0xF, (e.u32(cam + 0xF) + dz) & 0xFFFFFFFF)
        e.w32(TURN_YAW, yaw)
        e.w32(TURN_PITCH, pitch)
        markers = n & 1
        e.w8(MARKERS, markers)
        head = 'case %d | %d %d %x %x %d' % (n, dx, dz, yaw, pitch, markers)
        try:
            e.call(0x10B11, budget=BUDGET)
        except emu.GameExit:
            print('%s | exit %s' % (head, ' '.join(s.log)))
            continue
        except (emu.Fault, emu.Hang) as x:
            print('%s | %s %s' % (head, 'fault' if isinstance(x, emu.Fault) else 'hang', x))
            continue
        scr = s.screen()
        xn = bytearray(e.read(XN, XN_END - XN))
        xn[0xC0BA8 - XN:0xC0BAC - XN] = bytes(4)
        print('%s | ok | screen %08x xn %08x' % (head, fnv(scr), fnv(bytes(xn))), flush=True)
        if os.environ.get('VIEW_PNG'):   # a debugging aid: the screen as a picture and raw
            s.png('%s.%d.png' % (os.environ['VIEW_PNG'], n))
            with open('%s.%d.raw' % (os.environ['VIEW_PNG'], n), 'wb') as f:
                f.write(scr)
    return first + count


if __name__ == '__main__':
    main()
