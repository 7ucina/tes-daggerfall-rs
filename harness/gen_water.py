"""XnGine's water surface 12F79C (src/water.rs, tests/water.rs) on the
scene session (harness/scene.py, Privateer's Hold; Engine::scene).

Each case restores the session and sets what 12F79C reads: the water's
level [12DE00] and the camera's y [C23C8] and heading [C23BC] (the
horizon's pair), the view matrix 136E24 (a yaw and a pitch, x 2^28, or
now and then any dwords), the rows kept [142944]..[14294C], the view's
x [CEA28]/[CEA30], centre row [CEA34] and focal [CEA2C]. The screen and
round it (R: screen - 1000h .. + 21000h, the shade table [13695D]
inside) is fill(seed, 21000h) (harness/fill.py, tests/common::fill).
The S-buffer's rows: each row's head (F39F0 + 16 row, +0) points at one
of the case's lists (fill(seed ^ 5555h, 200)'s byte mod the count),
built in the scratch at 1F00000: list i's nodes at +100h i (+0 next, +4
end, +6 start, +8 1/z, +0Ch the surface 1F01000 + 80h s), its last a
node that is its own next (`!`: none - the last node back to the first,
a walk round a cycle). The surfaces' slopes (+60h) are the case's.

A dry run (the same case with every list empty) reads the water's 1/z
at its top row and the step (12F8A7's EDX, [12F976]) so the lists' 1/z
lie about the water's rows' (ties, either side, far off, any).

Lines:
  case N SEED | level camy heading m0..m8 top bottom cea28 cea30 cea34 focal shade pitch |
    lists L/L/.. (each `!`? then nodes end,start,key,surf) | surf S0..S7 |
    ok|fault|bound w N st X r Y b Z s W
`w`: the region's bytes changed; `st`: XnGine's state C0000..160000 (the DOS model's [C0BA8] as 0); `r`:
the region R; `b`: the scratch (1400h); `s`: the 16 bytes at [147954]
(the clipper's new vertex). Bounds: a list walked round a cycle stops at
12F900 on a node seen before in the row (bound.revisit, reset at each
row's 12F8A7); a count whose run offset ([12EF78 + 2 count]) isn't a
pixel of 12F9E0's run stops at its call 12F9C6.

    gen_water.py FALL.EXE GAME_DIR [seed [count]]"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

U = 0xFFFFFFFF
XN, XN_END = 0xC0000, 0x160000
BUF, BUF_LEN = 0x1F00000, 0x1400
SURF = BUF + 0x1000
LEVEL, HEADING, CAMY = 0x12DE00, 0xC23BC, 0xC23C8
VIEW = 0x136E24
TOP, BOTTOM = 0x142944, 0x14294C
CEA28, CEA30, CEA34, FOCAL = 0xCEA28, 0xCEA30, 0xCEA34, 0xCEA2C
SCREEN, SCRATCH, HEADS = 0x143550, 0x147954, 0xF39F0
SHADE, PITCH = 0x13695D, 0x142930
STEP = 0x12F976
RUN_PIXELS = 641
BUDGET = 20_000_000
ONE = 1 << 28


def s32(v):
    return v - (1 << 32) if v >> 31 else v


def divisions(e):
    """The divisions in the hand-written water code and the clipper's
    plane routines (not all in functions.tsv) under the game's handler."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for lo, hi in ((0x12F59C, 0x12F9A0), (0x158864, 0x158B9C)):
        for ins in md.disasm(e.read(lo, hi - lo), lo):
            if ins.mnemonic in ('div', 'idiv') and ins.address not in emu._SITES:
                emu._SITES[ins.address] = emu.Division(ins)
                e.uc.hook_add(UC_HOOK_CODE, e._division, begin=ins.address, end=ins.address)


def matrix(rng, heading):
    """A yaw from the heading (either sense: the horizon's pair is ahead
    and behind either way) and a pitch, x 2^28; now and then any dwords."""
    k = rng.randrange(10)
    if k == 0:
        return [rng.randrange(1 << 32) for _ in range(9)]
    yaw = rng.choice((1, -1)) * (heading & 0x7FF) * math.pi / 0x400 + rng.choice((0.0, rng.uniform(-0.3, 0.3)))
    if k == 1:
        yaw = rng.uniform(-math.pi, math.pi)
    pitch = rng.choice((0.0, rng.uniform(-0.4, 0.4), rng.uniform(-0.4, 0.4), rng.uniform(-1.4, 1.4)))
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)
    # Rx(pitch) . Ry(yaw), rows
    m = [cy, 0, sy,
         sp * sy, cp, -sp * cy,
         -cp * sy, sp, cp * cy]
    return [int(round(v * ONE)) & U for v in m]


def put(e, a, n, v):
    e.write(a, (v & ((1 << (8 * n)) - 1)).to_bytes(n, 'little'))


def lay(e, lists, surfs, seed):
    """The case's lists, surfaces and row heads (tests/water.rs the same)."""
    e.write(BUF, bytes(BUF_LEN))
    for i, (cyc, nodes) in enumerate(lists):
        base = BUF + 0x100 * i
        for j, (end, start, key, surf) in enumerate(nodes):
            n = base + 0x10 * j
            nxt = base if cyc and j == len(nodes) - 1 else n + 0x10
            put(e, n, 4, nxt)
            put(e, n + 4, 2, end)
            put(e, n + 6, 2, start)
            put(e, n + 8, 4, key)
            put(e, n + 0xC, 4, SURF + 0x80 * surf)
        if not cyc:
            t = base + 0x10 * len(nodes)
            put(e, t, 4, t)
    for k, v in enumerate(surfs):
        put(e, SURF + 0x80 * k + 0x60, 4, v)
    pick = fill(seed ^ 0x5555, 200)
    for r in range(200):
        put(e, HEADS + 16 * r, 4, BUF + 0x100 * (pick[r] % len(lists)))


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
    rng = random.Random(seed0)
    s = Scene(exe, game)
    e = s.e
    divisions(e)
    bound.revisit(e, 0x12F900, lambda e: e.reg('esi'), reset_at=0x12F8A7)

    def run_call(uc, a, size, _):
        bp = e.reg('ebp')
        if bp % 0x15 or bp // 0x15 > RUN_PIXELS:
            e.bounded = '12f9c6'
            uc.emu_stop()
    e.uc.hook_add(UC_HOOK_CODE, run_call, begin=0x12F9C6, end=0x12F9C6)
    probe = {}

    def first_row(uc, a, size, _):
        if 'depth' not in probe:
            probe['depth'] = e.reg('edx')
            probe['rows'] = e.reg('ecx')
            probe['step'] = e.u32(STEP)
    e.uc.hook_add(UC_HOOK_CODE, first_row, begin=0x12F8A7, end=0x12F8A7)

    def ordered(uc, a, size, _):
        if 'r0' not in probe:
            probe['r0'], probe['r1'] = s32(e.reg('edx')), s32(e.reg('ecx'))
    e.uc.hook_add(UC_HOOK_CODE, ordered, begin=0x12F82C, end=0x12F82C)

    def mark(name):
        def fn(uc, a, size, _):
            probe.setdefault('at', []).append(name)
        return fn
    if os.environ.get('WATER_DEBUG'):
        def cnt(uc, a, size, _):
            probe['cnt'] = (e.reg('ebp') - e.reg('ebx')) & U, e.reg('ebx'), e.reg('ebp')
        e.uc.hook_add(UC_HOOK_CODE, cnt, begin=0x12F9A0, end=0x12F9A0)
        for a, nm in ((0x12F7A8, 'h'), (0x12F82C, 'r'), (0x12F86B, 'g')):
            e.uc.hook_add(UC_HOOK_CODE, mark(nm), begin=a, end=a)
    screen = e.u32(SCREEN)
    region = screen - 0x1000
    camy0 = s32(e.u32(CAMY))

    for n in range(count):
        seed = (seed0 << 20) + n
        level = (camy0 + rng.choice((rng.randint(-0x40, 0x40), rng.randint(-0x200, 0x200), rng.randint(-0x200, 0x200),
                                     rng.randint(-8, 8), rng.randint(-0x2000, 0x2000)))) & U
        camy = rng.choice((camy0 & U, (camy0 + rng.randint(-0x100, 0x100)) & U))
        heading = rng.choice((rng.randrange(0x800), rng.randrange(0x800), rng.randrange(1 << 32),
                              rng.choice((0x100, 0xFF, 0x2FF, 0x300, 0x4FF, 0x500, 0x6FF, 0x700))))
        mat = matrix(rng, heading)
        top, bottom = (0, 200) if rng.randrange(3) else sorted((rng.randrange(-20, 220), rng.randrange(-20, 220)))
        cea28 = rng.choice((0xA0, 0xA0, 0xA0, rng.randrange(0x140)))
        cea30 = cea28 if rng.randrange(4) else rng.randrange(0x140)
        cea34 = rng.choice((0x4D, 0x4D, 0x64, rng.randrange(200)))
        focal = rng.choice((0x4D, 0x4D, 0xA0, rng.randrange(0x200)))
        shade0 = e.u32(SHADE)
        shade = shade0 if rng.randrange(4) else (shade0 + rng.randrange(1, 0x100)) & U
        pitch = 0x140 if rng.randrange(4) else rng.choice((0x13F, 0x141, 0x100, 0x280))
        g = []

        def gline():
            g[:] = [level, camy, heading] + mat + [top & U, bottom & U, cea28, cea30, cea34, focal, shade, pitch]

        def prepare(lists, surfs):
            s.restore()
            put(e, LEVEL, 4, level)
            put(e, CAMY, 4, camy)
            put(e, HEADING, 4, heading)
            for i, v in enumerate(mat):
                put(e, VIEW + 4 * i, 4, v)
            put(e, TOP, 4, top)
            put(e, BOTTOM, 4, bottom)
            put(e, CEA28, 4, cea28)
            put(e, CEA30, 4, cea30)
            put(e, CEA34, 4, cea34)
            put(e, FOCAL, 4, focal)
            put(e, SHADE, 4, shade)
            put(e, PITCH, 4, pitch)
            e.write(region, bytes(fill(seed, 0x21000)))
            lay(e, lists, surfs, seed)

        # the dry run: every list empty
        gline()
        probe.clear()
        prepare([(False, [])], [0] * 8)
        try:
            e.call(0x12F79C, budget=BUDGET)
        except (emu.Fault, emu.Hang, emu.Bound):
            pass
        d0, step, rows = probe.get('depth'), probe.get('step', 0), probe.get('rows', 1)
        if 'r0' in probe and rng.randrange(3) == 0:
            # the rows' clip at the water's own rows: ties, an inverted
            # clip, a clip below 0, two or three rows
            r0, r1 = probe['r0'], probe['r1']
            top, bottom = rng.choice(((top, r0), (r1, bottom), (r0, r1), (r0 - 1, r1), (r0, r0 + 2), (r0, r0 + 3),
                                      (r1 - 2, r1), (r1 - 3, r1 + 5), (r1, r0), (r1 - 1 - rng.randrange(300), r1 - 1), (r1 - 1, r0 + 1), (r1 - 2, r0 + 3),
                                      (rng.randint(-300, -1), bottom), (r0 + 1, r0 - 1)))
        gline()
        spread = abs(s32(step)) * max(rows, 1) + 1

        def key():
            k = rng.randrange(10)
            if d0 is None or k == 0:
                return rng.choice((rng.randrange(1 << 32), rng.randrange(0x8000000), 0, 0x7FFFFFFF))
            at = (d0 + s32(step) * rng.randrange(max(rows, 1))) & U
            if k < 4:
                return at
            if k < 6:
                return (at + rng.choice((-1, 1, -2, 2))) & U
            return (at + rng.randint(-spread, spread)) & U

        def slope():
            k = rng.randrange(12)
            if k == 0:
                return 0
            if k == 1:
                return rng.choice((1, U, 0x80000000, 0x7FFFFFFF, 2, 0xFFFFFFFE))
            v = int(rng.uniform(-120, 120) * (1 << 32) / spread)
            return max(-0x7FFFFFFF, min(0x7FFFFFFF, v)) & U

        lists = []
        for _ in range(rng.randint(1, 6)):
            nodes, x = [], rng.randrange(-10, 40)
            for _ in range(rng.choice((0, 1, 2, 3, 3, 4, 5))):
                start = x + rng.randrange(0, 50)
                end = start + rng.choice((rng.randrange(1, 90), rng.randrange(1, 90), 0, rng.randrange(1, 300)))
                if rng.randrange(25) == 0:
                    end = start - rng.randrange(1, 10)
                if rng.randrange(60) == 0:
                    start, end = rng.randrange(0x10000), rng.randrange(0x10000)
                nodes.append((end & 0xFFFF, start & 0xFFFF, key(), rng.randrange(8)))
                x = end
            lists.append((bool(nodes) and rng.randrange(40) == 0, nodes))
        surfs = [slope() for _ in range(8)]
        prepare(lists, surfs)
        why = ''
        try:
            e.call(0x12F79C, budget=BUDGET)
            out = 'ok'
        except emu.Fault as x:
            out = 'fault'
            why = str(x)
        except emu.Bound as x:
            out = 'bound'
            why = str(x)
        except emu.Hang as x:
            out = 'hang %s' % x
        xn = bytearray(e.read(XN, XN_END - XN))
        xn[0xC0BA8 - XN:0xC0BAC - XN] = bytes(4)
        now = e.read(region, 0x21000)
        drawn = sum(1 for a, b in zip(now, fill(seed, 0x21000)) if a != b)
        st = 'w %x st %08x r %08x b %08x s %08x' % (drawn, fnv(bytes(xn)), fnv(now),
                                               fnv(e.read(BUF, BUF_LEN)), fnv(e.read(e.u32(SCRATCH), 16)))
        ls = '/'.join(('!' if cyc else '') + ' '.join('%x,%x,%x,%x' % nd for nd in nodes) for cyc, nodes in lists)
        print('case %d %x | %s | lists %s | surf %s | %s %s' % (
            n, seed, ' '.join('%x' % v for v in g), ls, ' '.join('%x' % v for v in surfs), out, st), flush=True)
        if os.environ.get('WATER_DEBUG'):
            print('  dbg rows %s why %s at %s m %s' % (probe.get('rows'), why, ''.join(probe.get('at', [])[:3]),
                                                   'rand' if mat[1] not in (0,) else 'rot'), [hex(v) for v in probe.get('cnt', ())], 'dl', s32(level) - s32(camy), 'hd', hex(heading),
                  [hex(e.u32(0x12F47A + 4 * i)) for i in range(8)], file=sys.stderr)


if __name__ == '__main__':
    main()
