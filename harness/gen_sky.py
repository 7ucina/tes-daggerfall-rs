"""sky.c's sky 3478D after the frame's fog 50C23 and rain speeds C9C70, then the rain and
snow 3533F
(src/sky.rs, src/fog.rs, tests/sky.rs) on the scene session
(harness/scene.py: main's own set-up): outdoors at (17, 179), in a town
(23, 0) and in Privateer's Hold (the dungeon branch), with the real sky
files (SKYnn.DAT, NIGHTSKY.COL and the night pictures) loaded through the
DOS model.

Each case restores the session and sets, the same way on both sides:
the area kind [1789FA], the minutes [195BF4] (around the day's edges
often), the view's turns [1959B8]/[1959BC], the settings word's bit 0
and detail (high byte),
the climate [19627B], the climates' weathers [195E2A..] and the region's
forced weather, the sky loaded [195D48] (FFFFFFFF: load again), the
night sky loaded [19629B], the seed, the light [136911] and the
frame's easing [195AB0], the block's fog height [12DE00] (2710h none,
else near the camera's height less 4Ch), the sun's and the moon's directions; and
fills (fill.py) the screen, the work buffer, both sky pictures, the
ground picture, the sky's palette entries and the palette last sent
([12B500] pointed at CASE_PAL); moves the camera (the dungeon's other
blocks). The DAC is zeroed. AGAIN: the sky run a second time after the
buffers are filled again (fill seed + 100), its picture already loaded.
The last block is aimed (see BLOCKS).

    gen_sky.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  start REGION LOCATION d|t     (none: Z.CFG's start, Privateer's Hold)
  case N | KIND T YAW PITCH FLAG CLIMATE W0..W5 FORCED LOADED NL SEED
           LIGHT EASE SX SY SZ MX MY MZ FILLSEED FOGHEIGHT DX DZ AGAIN | ok | <digests>
(`| fault ...` / `| exit ...` where the original stops). The digests:
scr (the screen), work, a and b (the sky pictures), ground, pal (the
sky's palette entries, 310h bytes), sent (CASE_PAL's 300h), dac, st
(STATE's regions, then the sun's and the moon's pictures' +6..+0Ah),
fall (3533F's call of the rain C9A89 or the snow C9CB9 with the bottom
row [14294C] it set, or -)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 20_000_000
CASE_PAL = 0x300000
# the sky loaded [195D48] left as the session has it
KEEP = 0xFFFFFFFE
# the globals the sky writes (address, length)
STATE = [(0x136911, 4), (0x19857C, 4), (0x199808, 4), (0x19629B, 1), (0x195D48, 4),
         (0xC23B8, 12), (0x136E00, 0x48), (0x1985C8, 12), (0x1903A4, 16), (0x1889F0, 4),
         (0x12DE00, 4), (0x1962A1, 1), (0x188A9B, 8), (0x188AA3, 1), (0x188ACC, 1),
         # the fog (50C23, 14D23C's patches) and the rain's speeds (C9C70)
         (0xCEA24, 4), (0x14CC0C, 16), (0xCEA58, 4), (0x196283, 1), (0x150056, 4), (0x150071, 4),
         (0x15009B, 4), (0x1500BC, 4), (0x1500D7, 4), (0x1500DF, 4), (0x1500FA, 4), (0x150103, 4),
         (0x15010A, 4), (0x15011C, 4), (0xC7DE3, 14), (0x14294C, 2)]
BUFFERS = [(0x143550, 64000), (0x147954, 64000), (0x1970E0, 0x1B800), (0x1970E4, 0x1B800),
           (0x195CF4, 0x4000), (0x195C44, 0x310)]
EDGES = [0x167, 0x168, 0x169, 0x1E7, 0x1E8, 0x1E9, 0x2BB, 0x2BC, 0x2CF, 0x2D0, 0x3B7, 0x3B8,
         0x3B9, 0x437, 0x438, 0x439, 0x16A, 0x194, 0x195, 0x40B, 0x40C]
# (start, cases, area kinds)
# (start, share of the cases, area kinds, aimed: the sky picture's column
# at its seam (width exactly 140h), the hour at its halves' switch 2D0h,
# both halves of the turn)
BLOCKS = [((17, 179, 't'), 1.0, (1, 1, 1, 2, 0), False), ((23, 0, 't'), 0.3, (1, 2), False),
          (None, 0.2, (3, 3, 1), False), ((17, 179, 't'), 0.25, (1, 1, 0), True)]


def digests(e, s):
    out = []
    for name, (p, n) in zip(('scr', 'work', 'a', 'b', 'ground', 'pal'), BUFFERS):
        out.append('%s %08x' % (name, fnv(e.read(e.u32(p), n))))
    out.append('sent %08x' % fnv(e.read(CASE_PAL, 0x300)))
    out.append('dac %08x' % fnv(bytes(s.dac)))
    st = b''.join(e.read(a, n) for a, n in STATE)
    st += e.read(e.u32(0x198500) + 6, 4) + e.read(e.u32(0x198504) + 6, 4)
    out.append('st %08x' % fnv(st))
    return ' '.join(out)


def case(rng, kinds, aim, head_pitch):
    kind = rng.choice(kinds)
    r = rng.random()
    if aim:
        r = 1.0
    if r < 0.4:
        t = rng.randrange(0, 0x7E900 * 8) // 0x5A0 * 0x5A0 + rng.choice(EDGES)
    elif r < 0.45:
        t = rng.randrange(0x80000000, 0x100000000)
    else:
        t = rng.randrange(0, 0x7E900 * 8)
    if aim:
        t = rng.randrange(0, 0x7E900 * 8) // 0x5A0 * 0x5A0 + rng.choice((0x2CF, 0x2D0, 0x2D1, 0x200, 0x380))
    yaw = rng.randrange(0x800)
    pitch = rng.choice((rng.randint(-320, 320), rng.randint(-0x400, 0x400))) & 0xFFFFFFFF
    if aim:
        # the column (turn & 1FFh) at BFh or about it, in any half
        col = rng.choice((0xBF, 0xBF, 0xBE, 0xC0, 0))
        pitch = (col + 0x2C1 + 0x200 * rng.randrange(4) - head_pitch) & 0xFFFFFFFF
    flag = int(rng.random() < 0.25) | (rng.choice((0, 0, 1, 2, 3, 0x10, 0x7F, 0xFF)) << 8)
    climate = rng.choice([None, None, None] + list(range(0xDF, 0xE9)))
    weathers = [rng.choice((0, 0, 1, 2, 3, 4, 5, 6)) | (0x80 if rng.random() < 0.15 else 0) for _ in range(6)]
    forced = rng.choice((0,) * 6 + tuple(range(1, 8)))
    loaded = rng.choice((0xFFFFFFFF, 0xFFFFFFFF, KEEP, rng.randrange(0x100)))
    nl = rng.randrange(2)
    seed = rng.randrange(1 << 32)
    light = rng.randrange(0x4000)
    ease = rng.randrange(0x400)
    vec = [rng.randint(-0x4000, 0x4000) & 0xFFFFFFFF for _ in range(6)]
    fog = rng.choice((0x2710, None, None, None))
    return [kind, t, yaw, pitch, flag, -1 if climate is None else climate] + weathers + [
        forced, loaded, nl, seed, light, ease] + vec + [
        rng.randrange(1 << 32), 0x2710 if fog else rng.randint(-0x100, 0x100) & 0xFFFFFFFF,
        # the camera moved (into other blocks in the dungeon), the sky run
        # twice (its buffers filled again between: a picture already loaded)
        rng.choice((0, 0, rng.randint(-0x1000, 0x1000))) & 0xFFFFFFFF,
        rng.choice((0, 0, rng.randint(-0x1000, 0x1000))) & 0xFFFFFFFF, int(rng.random() < 0.3)]


def setup(e, s, c):
    """The case's inputs into the session (the port's test does the same)."""
    (kind, t, yaw, pitch, flag, climate), weathers = c[:6], c[6:12]
    forced, loaded, nl, seed, light, ease = c[12:18]
    vec, fseed, fog, dx, dz = c[18:24], c[24], c[25], c[26], c[27]
    cam = e.u32(0x195AA4)
    e.w32(cam + 7, (e.u32(cam + 7) + dx) & 0xFFFFFFFF)
    e.w32(cam + 0xF, (e.u32(cam + 0xF) + dz) & 0xFFFFFFFF)
    e.w8(0x1789FA, kind)
    e.w32(0x195BF4, t)
    e.w32(0x1959B8, yaw)
    e.w32(0x1959BC, pitch)
    p = e.u32(0x195BF8)
    w = int.from_bytes(e.read(p, 2), 'little')
    e.write(p, ((w & 0xFE) | flag).to_bytes(2, 'little'))
    if climate >= 0:
        e.w8(0x19627B, climate)
    e.write(0x195E2A, bytes(weathers))
    e.w8(0x18F08C + e.read(0x196268, 1)[0] * 0x50, forced)
    if loaded != KEEP:
        e.w32(0x195D48, loaded)
    e.w8(0x19629B, nl)
    e.w32(0x1889F0, seed)
    e.w32(0x136911, light)
    e.w32(0x195AB0, ease)
    # the block's fog height: none, or about the camera's height less 4Ch
    e.w32(0x12DE00, 0x2710 if fog == 0x2710 else (e.u32(e.u32(0x195AA4) + 0xB) - 0x4C + fog) & 0xFFFFFFFF)
    for i, v in enumerate(vec):
        e.w32((0x1985B4 if i < 3 else 0x1985A8) + 4 * (i % 3), v)
    e.w32(0x12B500, CASE_PAL)
    refill(e, fseed)
    s.dac[:] = bytes(768)


def refill(e, fseed):
    """The palette last sent and the buffers filled."""
    e.write(CASE_PAL, fill(fseed, 0x300))
    for i, (pp, n) in enumerate(BUFFERS):
        e.write(e.u32(pp), fill(fseed + i + 1, n))


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
    n = 0
    for b, (start, share, kinds, aim) in enumerate(BLOCKS):
        print('start %d %d %s' % start if start else 'start', flush=True)
        s = Scene(exe, game, start=start)
        e = s.e
        # 3533F's rain and snow (XnGine) noted, with the bottom row it sets
        fall = []
        for a in (0xC9A89, 0xC9CB9):
            e.stub(a, lambda m, a=a: fall.append('%x:%x' % (a, int.from_bytes(e.read(0x14294C, 2), 'little'))))
        rng = random.Random(seed * 1000 + b)
        for _ in range(max(1, int(count * share))):
            s.restore()
            c = case(rng, kinds, aim, int.from_bytes(e.read(e.u32(0x195A98) + 3, 2), 'little', signed=True))
            setup(e, s, c)
            mark = len(s.log)
            head = 'case %d | %s' % (n, ' '.join('%x' % (v & 0xFFFFFFFF) for v in c))
            n += 1
            try:
                # the frame's order: C9C70, 50C23, ..., 3478D
                e.call(0xC9C70, budget=BUDGET)
                e.call(0x50C23, budget=BUDGET)
                e.call(0x3478D, budget=BUDGET)
                if c[28]:
                    refill(e, c[24] + 100)
                    e.call(0x3478D, budget=BUDGET)
                fall.clear()
                e.call(0x3533F, budget=BUDGET)
            except emu.GameExit:
                print('%s | exit %s' % (head, ' '.join(s.log[mark:])), flush=True)
                continue
            except (emu.Fault, emu.Hang) as x:
                print('%s | %s %s' % (head, 'fault' if isinstance(x, emu.Fault) else 'hang', x), flush=True)
                continue
            print('%s | ok | %s fall %s' % (head, digests(e, s), ','.join(fall) or '-'), flush=True)


if __name__ == '__main__':
    main()
