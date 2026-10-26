"""XnGine's flat (billboard) drawers (src/flatdraw.rs, tests/flatdraw.rs): the
set-up 155610 and the drawers 157620, 157800, 157B20, 157E20, each called
as 155200 calls a flat's span (15527B, `call [esi+3Ch]`): ESI the surface,
EDI the destination less one, EBP the count, EBX the start x, ECX the
depth.

The session is a booted one with what XnGine's init leaves for these
drawers: the reciprocal table at RECIP and the four drawers' `[ecx*4 +
imm]` pointed at it (RECIP_SITES). Each case fills the surface page, the
screen area, the top 128 KB, a texture, a shade table, a second table (fog
or blend) and the scene's lights from its seed, plants the case's dwords
(the line lists them in order), and runs its op:

- `setup`: 155610 alone (the drawer it picks, +10h / +4Ch);
- `draw`: one drawer on one span;
- `flat`: 155610, then the drawer it put in +3Ch on one span.

After COUNT cases, block 1 (COUNT / 10, its own stream seed x 1000 + 1)
aims at 155610's edges (`aimed`).

Unicorn's translations are flushed each case: the drawers patch their own
code (their steps, the remainder's `ret`).

Line: case seed op | drawer | planted a:v ... | dst count x depth | out |
digests: the screen area, the top 128 KB, XnGine 147000..158100 (the
drawers' code and what a far remainder `ret` reaches), the surface page,
the lights"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

PAGE = (0x3A0000, 0x1000)       # the surface
SCREEN = (0x3B0000, 0x11000)
TOP = (0x1FE0000, 0x20000)
XN = (0x147000, 0x158100 - 0x147000)
LIGHTS = (0x136540, 0x3A0)      # 32 records of 1Dh bytes
TEX = 0x1D00000                 # 64 KB of texels (and 64 KB beyond)
SHADES = 0x1E00000              # shade tables
TABLE2 = 0x1E10000              # the fog / blend tables
RECIP = 0x1C00000
RECIP0 = 0x1054028
TRAMP = 0x3A2000
RECIP_SITES = [0x15762E, 0x15780E, 0x157B2E, 0x157E2E]
DRAWERS = [0x157620, 0x157800, 0x157B20, 0x157E20]
SETUP = 0x155610
DIVS = [0x155697]               # 155610's idiv (added if functions.tsv misses it)
COUNT, LIMIT, FOG, FOG_START, FOG_SCALE = 0x13690D, 0x13691D, 0x14CC0C, 0x14CC10, 0x14CC14


def setup(e):
    t = bytearray(0x40000)
    for i in range(1, 0x10000):
        t[4 * i:4 * i + 4] = (0x1000000 // i).to_bytes(4, 'little')
    t[0:4] = RECIP0.to_bytes(4, 'little')
    e.write(RECIP, bytes(t))
    for a in RECIP_SITES:
        e.w32(a, RECIP)


def divisions(e):
    import capstone
    from unicorn import UC_HOOK_CODE
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for a in DIVS:
        if a in emu._SITES:
            continue
        ins = next(md.disasm(e.read(a, 8), a))
        assert ins.mnemonic in ('div', 'idiv'), hex(a)
        emu._SITES[a] = emu.Division(ins)
        e.uc.hook_add(UC_HOOK_CODE, e._division, begin=a, end=a)


def sgn(r, bits):
    v = r.getrandbits(bits)
    return (v - (1 << bits) if r.random() < 0.5 else v) & 0xFFFFFFFF


def surface(r, drawer):
    """The surface's planted fields."""
    f = {
        0x08: sgn(r, r.choice([12, 16, 20, 24])), 0x0C: sgn(r, r.choice([12, 16, 20, 24])),
        0x18: r.choice([0, r.getrandbits(32), sgn(r, 16)]), 0x1C: r.choice([0, r.getrandbits(32), sgn(r, 16)]),
        0x24: sgn(r, r.choice([4, 8, 12, 16])), 0x2C: r.getrandbits(32),
        0x30: sgn(r, r.choice([4, 8, 12, 16])), 0x38: r.getrandbits(32),
        0x40: TEX, 0x10: SHADES + 0x100 * r.randrange(0xFF) + r.getrandbits(8),
        0x4C: TABLE2 + r.randrange(0xFF00),
        0x44: r.getrandbits(32), 0x50: sgn(r, 24), 0x54: sgn(r, 24), 0x58: sgn(r, 24),
    }
    if r.random() < 0.04:
        # a texture against the top of memory: a texel past it faults
        f[0x40] = 0x2000000 - r.randrange(0x100, 0x10000)
    if r.random() < 0.03:
        f[0x10] = 0x2000000 - r.randrange(1, 0x100)
    if r.random() < 0.03:
        f[0x4C] = 0x2000000 - r.randrange(1, 0x100)
    return f


def scene(r, f, P):
    """The scene's lights and the set-up's globals (planted into P)."""
    base = (((f[0x44] >> 8) & 0xFF00) + 0x186A0)
    n = r.choice([0, 1, 2, 3, 5, 8, 32, 33, 40, r.randrange(33), r.randrange(33)])
    if r.random() < 0.015:
        n = 0x100000000 - r.randrange(1, 4)        # a negative count: the walk runs on
    lim = r.choice([base + r.randrange(-0x100, 0x100), base + r.randrange(0x40000), 0x7FFFFFFF,
                    r.getrandbits(32), base, base + 1, base - 1, 0x186A0 + r.randrange(0x10000)])
    P += [(COUNT, n), (LIMIT, lim & 0xFFFFFFFF)]
    for i in range(32):
        rec = LIGHTS[0] + 0x1D * i
        kind = r.choice([0, 4, 4, 8, 0xC, r.getrandbits(32)])
        if r.random() < 0.7 or kind == 8:
            pos = [(f[0x50 + 4 * k] + sgn(r, r.choice([8, 12, 16, 20]))) & 0xFFFFFFFF for k in range(3)]
        else:
            pos = [r.getrandbits(32) for _ in range(3)]
        strength = r.choice([r.randrange(0x100, 0x10000), sgn(r, 16), r.getrandbits(32)])
        if kind == 8:
            strength = r.choice([r.randrange(0x100, 0x10000), r.randrange(0x10000, 0x800000)])
            if r.random() < 0.02:
                strength = 0                        # repeats until the budget
        reach = r.choice([r.getrandbits(32), r.getrandbits(24), 0x7FFFFFFF, 0, r.getrandbits(16)])
        for a, v in zip((rec, rec + 4, rec + 8, rec + 0xC, rec + 0x14, rec + 0x18), pos + [strength, reach, kind]):
            P.append((a, v))
    # the fog: its table lands in TABLE2
    z = (f[0x58] >> 8)
    P += [(FOG_START, (z - r.choice([1, 2, 0x10, 0x100, 0, -1, -0x100, r.getrandbits(16)])) & 0xFFFFFFFF),
          (FOG_SCALE, r.choice([0, 1, 2, 4, 8])), (FOG, TABLE2 + 0x8000 + r.randrange(0x100))]


def span(r):
    count = r.choice([r.randrange(321), r.randrange(17), 0, 1, 7, 8, 9, 15, 16, 17, 8 * r.randrange(1, 40)])
    if r.random() < 0.02:
        count = 0x100000000 - r.randrange(1, 9)    # a negative count: the remainder's table read before it
    start = r.randrange(0x140)
    dst = SCREEN[0] + 0x200 + start - 1
    if r.random() < 0.04:
        dst = 0x2000000 - r.randrange(1, 340)        # the span running past the top of memory
    x = (0x2710 + sgn(r, r.choice([4, 8, 10]))) & 0xFFFFFFFF
    depth = r.choice([r.getrandbits(29), r.randrange(0x2000), 0x1FFFE000 + r.randrange(0x2000), r.getrandbits(32),
                      r.randrange(0x40000)])
    return dst, count, x, depth


def case(r):
    op = r.choice(['setup', 'setup', 'draw', 'draw', 'draw', 'flat', 'flat'])
    drawer = SETUP if op != 'draw' else r.choice(DRAWERS)
    f = surface(r, drawer)
    if op != 'draw' and r.random() < 0.75:
        f[0x4C] = 0                                  # not translucent
    P = [(PAGE[0] + k, v) for k, v in f.items()]
    if op != 'draw':
        scene(r, f, P)
    return op, drawer, P, span(r)


def aimed(r):
    """Block 1: 155610's edges the random lights rarely reach. 'many': 32
    or more lights and no kind 8 (one ends the walk), so the 32 cap shows;
    'wrap': a kind-8 light whose +0Ch << 8 wraps (truncated to 32 bits);
    'reach': a light at d2 = its +14h (or one off); 'limit': the limit at
    the shade the lights reach (main finds it with a first run). No fog
    (its start at z, the z = 0 edge)."""
    op = r.choice(['setup', 'flat'])
    f = surface(r, SETUP)
    f[0x4C] = 0
    P = [(PAGE[0] + k, v) for k, v in f.items()]
    scene(r, f, P)
    base = (((f[0x44] >> 8) & 0xFF00) + 0x186A0)
    kind = r.choice(['many', 'wrap', 'reach', 'limit'])
    rec = [LIGHTS[0] + 0x1D * i for i in range(32)]

    def light(i, pos, strength, reach, k):
        for a, v in zip((0, 4, 8, 0xC, 0x14, 0x18), pos + [strength, reach, k]):
            P.append((rec[i] + a, v & 0xFFFFFFFF))

    def near():
        return [(f[0x50 + 4 * k] + sgn(r, r.choice([8, 10, 12]))) & 0xFFFFFFFF for k in range(3)]
    if kind == 'many':
        P.append((COUNT, r.choice([32, 33, 40, 0x7FFFFFFF])))
        P.append((LIMIT, 0x7FFFFFFF))
        for i in range(32):
            light(i, near(), r.randrange(0x100, 0x4000), 0x7FFFFFFF, r.choice([0, 4, 0xC]))
    elif kind == 'wrap':
        P.append((COUNT, r.randrange(1, 33)))
        P.append((LIMIT, base + r.randrange(1, 0x10000)))
        # -100h / -200h a repeat: millions of repeats (a hang either way);
        # past 2^24 the step is the low bits: a few
        light(0, near(), r.choice([0xFFFFFF, 0xFFFFFE, 0x1000000 + r.randrange(0x100, 0x10000)]), 0, 8)
    elif kind == 'reach':
        P.append((COUNT, 1))
        P.append((LIMIT, 0x7FFFFFFF))
        pos = near()

        def s8(v):
            v &= 0xFFFFFFFF
            return (v - (1 << 32) if v >> 31 else v) >> 8
        d2 = sum(s8(pos[k] - f[0x50 + 4 * k]) ** 2 for k in range(3)) & 0xFFFFFFFF
        light(0, pos, r.randrange(0x100, 0x10000), d2 + r.choice([0, 0, 1, -1]), 4)
    else:
        P.append((COUNT, r.randrange(1, 4)))
        P.append((LIMIT, 0x7FFFFFFF))
        for i in range(3):
            light(i, near(), r.randrange(0x100, 0x10000), 0x7FFFFFFF, r.choice([0, 4]))
    P.append((FOG_START, (f[0x58] >> 8) & 0xFFFFFFFF))
    return op, SETUP, P, span(r), kind == 'limit'


def call(e, entry, esi, edi=0, ebp=0, ebx=0, ecx=0):
    tramp = bytes([0xBE]) + esi.to_bytes(4, 'little') + bytes([0xBF]) + edi.to_bytes(4, 'little') \
        + bytes([0xBD]) + ebp.to_bytes(4, 'little') + bytes([0xE9]) \
        + ((entry - (TRAMP + 20)) & 0xFFFFFFFF).to_bytes(4, 'little')
    e.write(TRAMP, tramp)
    e.uc.ctl_flush_tb()
    return e.call(TRAMP, ebx=ebx, ecx=ecx, budget=5_000_000)


def build(e, seed, P):
    e.write(PAGE[0], bytes(fill(seed, PAGE[1])))
    e.write(SCREEN[0], bytes(fill(seed ^ 0x5A5A5A5A, SCREEN[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    e.write(TEX, bytes(fill(seed ^ 0x77777777, 0x20000)))
    e.write(SHADES, bytes(fill(seed ^ 0x13131313, 0x10000)))
    e.write(TABLE2, bytes(fill(seed ^ 0x21212121, 0x10000)))
    e.write(LIGHTS[0], bytes(fill(seed ^ 0x35353535, LIGHTS[1])))
    for a, v in P:
        e.w32(a, v)


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    setup(e)
    divisions(e)
    snap = dos.Snapshot(e, d)
    s0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    r1 = random.Random(s0 * 1000 + 1)
    for n in range(count + count // 10):
        snap.restore()
        e.uc.ctl_flush_tb()
        if n < count:
            seed = r.getrandbits(32)
            op, drawer, P, (dst, cnt, x, depth) = case(r)
        else:
            seed = r1.getrandbits(32)
            op, drawer, P, (dst, cnt, x, depth), find = aimed(r1)
            if find:
                # the shade the lights reach, then the limit at it
                build(e, seed, P)
                try:
                    call(e, SETUP, PAGE[0])
                    P.append((LIMIT, (e.u32(PAGE[0] + 0x10) + r1.choice([0, 0, 1, -1])) & 0xFFFFFFFF))
                except (emu.Fault, emu.Hang):
                    pass
                snap.restore()
                e.uc.ctl_flush_tb()
        build(e, seed, P)
        try:
            if op != 'draw':
                call(e, SETUP, PAGE[0])
            if op != 'setup':
                d_ = e.u32(PAGE[0] + 0x3C) if op == 'flat' else drawer
                call(e, d_, PAGE[0], edi=dst, ebp=cnt, ebx=x, ecx=depth)
            out = 'ok'
        except emu.Fault:
            out = 'fault'
        except emu.Hang:
            out = 'hang'
        digs = '%08x %08x %08x %08x %08x' % (fnv(e.read(*SCREEN)), fnv(e.read(*TOP)), fnv(e.read(*XN)),
                                             fnv(e.read(*PAGE)), fnv(e.read(*LIGHTS)))
        print('%d %x %s | %x | %s | %x %x %x %x | %s | %s' % (
            n, seed, op, drawer, ' '.join('%x:%x' % av for av in P), dst, cnt, x, depth, out, digs))


if __name__ == '__main__':
    main()
