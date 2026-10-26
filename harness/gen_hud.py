"""icons.c: the view's pictures drawn each frame (src/hud.rs, tests/hud.rs):
5CE17 with 5DB02 (the hand icon), 5D151 (the compass), 7ED48, 7EDD3
(the spinning needle) and 7ED6C (the pointing needle).

Each case restores one booted session, fills the scratch pictures at
3A0000h from the case's seed, points the view's globals at them (the
screen at 3B0000h, its row table i x 140h) and sets the player's
health, fatigue, strength, endurance and spell points, the hand, the
needles and their clocks. XnGine's 144ED8, 144F68, 144FB4 (four
registers and their stack arguments) and C808D (answered from the
line) are stubbed and recorded; the checked copy and rand run.

Line: case seed | wide row size hand state up needles heading spin
spin_at ticks target | health max fatigue str end points max free |
answer | out | calls | digests: DGROUP, the screen, the scratch"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

# PART 'screen' (gen_hudscreen.py, tests/hud.rs's screen test): XnGine's
# 144ED8, 144F68 and 144FB4 run for real on a 320 x 200 screen (pitch
# 140h, the whole screen as the clip rectangle) that starts as the case's
# random picture, so the screen digest is the drawn frame
PART = globals().get('PART', '')

DG = (0x170000, 0x1B4000 - 0x170000)
SCRATCH = (0x3A0000, 0x10000)
SCREEN = (0x3B0000, 0x12000)
VIEWP = 0x3A0000
ICONS = 0x3A8000
FACE = 0x3A9000
BARS = (0x3A9400, 0x3A9600, 0x3A9800)
COMPASS = (0x3AA000, 0x3AB000, 0x3AC000, 0x3AD000)
HEADING = 0x3AE000
CAMERA = 0x3AE100
TARGET = 0x3AE200
FLAGS = 0x3AE300
BLOCK = 0x3AF000


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    snap = dos.Snapshot(e, d)
    calls = []
    answer = {'heading': 0}

    def draw(addr, k):
        def fn(m):
            args = [m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')] + [m.stack_arg(i) for i in range(k)]
            calls.append(' '.join('%x' % v for v in [addr] + args))
            m.pop_args = 4 * k
        return fn

    def heading(m):
        calls.append('c808d %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
        m.set_reg('eax', answer['heading'])

    if PART != 'screen':
        e.stub(0x144ed8, draw(0x144ed8, 2))
        e.stub(0x144f68, draw(0x144f68, 1))
        e.stub(0x144fb4, draw(0x144fb4, 1))
    e.stub(0xc808d, heading)
    for n in range(count + 200):
        aim = n >= count
        if n == count:
            # the aim block (its own stream, after the random cases):
            # compass headers whose widths and heights are not masked -
            # from 8000h on they are signed
            r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
        snap.restore()
        seed = r.getrandbits(32)
        ui = [r.choice([0, 0, 0, 1, 0x100]), r.choice([0, 1, r.randrange(200), 199]),
              r.choice([0, 1, r.randrange(0x400), 0x1000]), r.randrange(5), r.choice([0, 0, 1, 2, 3, r.randrange(256)]),
              r.choice([0, 0, 1]), r.choice([0, 8, 0x10, 0x18, 0x18, r.randrange(256)]), r.getrandbits(16),
              r.choice([0, 1, 0x1f, 0x20, 0xffffffff, r.getrandbits(32)]), r.getrandbits(32),
              r.choice([r.getrandbits(32), None, None]), r.choice([0, 1, 1])]
        if ui[10] is None:
            ui[10] = (ui[9] + r.choice([0, 0x26, 0x27, 0x28, 0xffffffff, 0x100])) & 0xffffffff
        edge = [0, 1, 2, 9, 10, 11, 0x7fff, 0x8000, 0xffff, 0xff00]
        st = [r.choice(edge + [r.randrange(0x10000)] * 4), r.choice(edge + [r.randrange(0x10000)] * 4),
              r.choice(edge + [r.randrange(0x10000)] * 4), r.choice(edge[:7] + [r.randrange(0x10000)] * 3),
              r.choice(edge[:7] + [r.randrange(0x10000)] * 3), r.choice(edge + [r.randrange(0x10000)] * 4),
              r.choice(edge + [r.randrange(0x10000)] * 4), r.choice([0, 0, 0, 1, 0x7fffff, 0x800000, 0xffffffff])]
        if r.random() < 0.5:
            # a playing character's: each value from 0 to its maximum
            st[1] = r.randrange(1, 300)
            st[0] = r.choice([0, st[1], r.randrange(st[1] + 1)])
            st[3], st[4] = r.randrange(1, 101), r.randrange(1, 101)
            st[2] = r.choice([0, (st[3] + st[4]) * 64, r.randrange((st[3] + st[4]) * 64 + 1)])
            st[6] = r.randrange(1, 300)
            st[5], st[7] = r.choice([0, st[6], r.randrange(st[6] + 1)]), r.choice([0, 0, 0, 5])
        # health aimed under, at and over a tenth of its maximum
        if r.random() < 0.3:
            st[0] = (st[1] // 10 + r.choice([-1, 0, 1])) & 0xffff
        answer['heading'] = r.choice([0, 0x3f, 0x40, 0x7ff, r.getrandbits(32)])
        e.w32(emu.RAND_SEED, seed)
        build(e, seed, ui, st, aim)
        calls.clear()
        try:
            e.call(0x5ce17, budget=5_000_000)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except (emu.Fault, emu.Hang):
            out = 'fault'
        digs = '%08x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(*SCREEN)), fnv(e.read(*SCRATCH)))
        print('%d %x%s | %s | %s | %x | %s | %s | %s' % (
            n, seed, ' a' if aim else '', ' '.join('%x' % v for v in ui), ' '.join('%x' % v for v in st), answer['heading'],
            out, ' ; '.join(calls) or '-', digs))


def build(e, seed, ui, st, aim=False):
    """The case's world (tests/hud.rs builds the same)."""
    wide, row, size, hand, state, up, needles, heading, spin, spin_at, ticks, target = ui
    e.write(SCRATCH[0], bytes(fill(seed, SCRATCH[1])))
    if PART == 'screen':
        e.write(SCREEN[0], bytes(fill(seed ^ 0x3D3D, SCREEN[1])))
        e.w32(0x142930, 0x140)
        for i, v in enumerate((0, 0, 320, 200)):
            e.w32(0x142940 + 4 * i, v)
    else:
        e.write(SCREEN[0], bytes(SCREEN[1]))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 0x140 * i)
    e.w32(0x143550, SCREEN[0])
    e.w32(0x195bf8, FLAGS)
    e.w16(FLAGS, wide)
    e.w32(0x195b68, VIEWP)
    e.w16(VIEWP + 2, row)
    e.w16(VIEWP + 0xa, size)
    e.w32(0x195b6c, 0x3a4000)
    e.w8(0x196276, hand)
    e.w32(0x195d74, ICONS)
    p = ICONS
    for _ in range(4):
        e.w16(p + 0xa, e.u16(p + 0xa) & 0x3ff)
        if PART == 'screen':
            # pictures the size and place of the game's: on the screen,
            # at most 63 x 63 (tests/hud.rs's screen test does the same)
            e.w16(p, e.u16(p) % 0x140)
            e.w16(p + 2, e.u16(p + 2) % 0xc8)
            e.w16(p + 4, e.u16(p + 4) & 0x3f)
            e.w16(p + 6, e.u16(p + 6) & 0x3f)
        p += e.u16(p + 0xa) + 0xc
    if PART == 'screen':
        e.w16(FACE + 4, e.u16(FACE + 4) & 0x3f)
        e.w16(FACE + 6, e.u16(FACE + 6) & 0x3f)
    e.w32(0x195b78, FACE)
    for i, b in enumerate(BARS):
        e.w32(0x195c7c + 4 * i, b)
    for i, c in enumerate(COMPASS):
        e.w32(0x190904 + 4 * i, c)
        if not aim:
            e.w16(c + 4, e.u16(c + 4) & 0x1f)
            e.w16(c + 6, e.u16(c + 6) & 0x1f)
    e.w32(0x195a98, HEADING)
    e.w16(HEADING + 3, heading)
    e.w8(0x196290, state)
    e.w8(0x199d71, up)
    e.w8(0x1940d6, needles)
    e.w32(0x190c74, spin)
    e.w32(0x190c7c, spin_at)
    e.w32(0x46c, ticks)
    e.w32(0x195aa4, CAMERA)
    e.w32(0x195a7c, TARGET if target else 0)
    e.w32(0x195be0, BLOCK)
    health, mx, fatigue, strength, endurance, points, pmax, free = st
    e.w16(BLOCK + 0x7c, health)
    e.w16(BLOCK + 0x7e, mx)
    e.w16(BLOCK + 0x9b, fatigue)
    e.w16(BLOCK + 0x20, strength)
    e.w16(BLOCK + 0x28, endurance)
    e.w16(BLOCK + 0x8d, points)
    e.w16(BLOCK + 0x8f, pmax)
    e.w32(0x1959fc, free)


main()
