"""XnGine's second queue, the flats (src/flats.rs, tests/flats.rs): 12A814
with its view set-up 155415 (137000, 137725, 13758A), the lights into
view space 136BD8 and the sort 15810E run for real, the flat drawer
154E20 stubbed (logged 'f EAX EDI', the carry scripted: it stops the
walk).

The session is a booted one (the sine tables 137000 reads are static).
Each case restores it, fills the digested regions from the seed, then
writes what it sets up through Case.w - every such dword goes into the
line (`a=v` pairs) and the test writes the same. Param 1 (an address
under 10h) is the stop: the 154E20 call that sets the carry, 0 for none.

Line: n seed | writes | outcome (ok:carry, fault, hang) | calls |
digests: the matrices 154C40..154CC0, the patched immediates
155100..155180 and 155360..155370, the lights 136540..136940, 137000's
products 137190..1371B0, the queue, the scratch, the top of memory."""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

QUEUE = (0x153C44, 0x400)
SCRATCH = (0x3A0000, 0x10000)
TOP = (0x1FF0000, 0x10000)
DIGESTS = [(0x154C40, 0x80), (0x155100, 0x80), (0x155360, 0x10), (0x136540, 0x400), (0x137190, 0x20),
           QUEUE, SCRATCH, TOP]


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xffffffff
        self.e.w32(a, v)
        self.writes.append((a, v))

    def w8(self, a, v):
        """A byte, written as its dword with the other bytes kept."""
        self.w(a, (self.e.u32(a) & ~0xff) | v)


def rotation(r):
    a, b, g = (r.uniform(-math.pi, math.pi) for _ in range(3))
    ca, sa, cb, sb, cg, sg = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(g), math.sin(g)
    return [[cb * cg, -cb * sg, sb],
            [sa * sb * cg + ca * sg, -sa * sb * sg + ca * cg, -sa * cb],
            [-ca * sb * cg + sa * sg, ca * sb * sg + sa * cg, ca * cb]]


def case(e, c, r, log):
    c.w(0x154C48, r.choice([1, 1, 1, 1, 0, 0x100]))
    c.w8(0x154C60, r.choice([0x64, 0, 0, r.getrandbits(8)]))
    c.w(0xC23B8, r.choice([r.randrange(0x800), r.getrandbits(32)]))
    # the view's scales (137725: over 4000h) and the flats' (high dwords)
    c.w(0xCEA78, r.choice([0x4000, r.randrange(0x8000), r.getrandbits(32)]))
    c.w(0xCEA80, r.choice([0x4000, r.randrange(0x8000), r.getrandbits(32)]))
    c.w(0xCEA99, r.choice([r.randrange(1 << 28), r.getrandbits(32)]))
    c.w(0xCEA9D, r.choice([r.randrange(1 << 28), r.getrandbits(32)]))
    c.w(0x142930, r.choice([0x140, r.getrandbits(32)]))
    # the camera and the view matrix (2.30), the lights
    for k in range(3):
        c.w(0xC23C4 + 4 * k, r.randrange(-0x100000, 0x100000))
    R = rotation(r)
    for i in range(3):
        for j in range(3):
            c.w(0x136E00 + 4 * (3 * i + j), int(R[i][j] * (1 << 30)) if r.random() > 0.05 else r.getrandbits(32))
    n = r.choice([0, 1, 3, r.randrange(0x22), r.randrange(0x20, 0x100)])
    c.w(0x13690D, n)
    for i in range(min(max(n, 0), 0x21)):
        b = 0x136540 + 0x1D * i
        for k in range(3):
            cam = e.u32(0xC23C4 + 4 * k)
            c.w(b + 4 * k, cam + r.choice([r.randrange(-0x1000, 0x1000), r.randrange(-0x100000, 0x100000)]))
    # the queue: an empty one walks 2^29 entries (always stopped within 50)
    k = r.choice([0, 1, 2, r.randrange(1, 12), r.randrange(1, 60)])
    c.w(0x154C44, QUEUE[0] + 8 * k)
    for i in range(k):
        c.w(QUEUE[0] + 8 * i, r.choice([r.getrandbits(32), r.randrange(-9, 9) & 0xffffffff]))
        c.w(QUEUE[0] + 8 * i + 4, r.getrandbits(32))
    stop = r.choice([None, None, r.randrange(1, 6)]) if k else r.randrange(1, 50)
    c.writes.append((1, stop or 0))
    calls = [0]

    def flat(m):
        calls[0] += 1
        log.append('f %x %x' % (m.reg('eax'), m.reg('edi')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl | (1 if calls[0] == stop else 0))
    e.stub(0x154E20, flat)
    e.call(0x12A814, budget=50_000_000)
    return 'ok:%d' % (e.uc.reg_read(UC_X86_REG_EFLAGS) & 1)


def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1000
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    snap = dos.Snapshot(e, d)
    for n in range(count):
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        e.write(QUEUE[0], bytes(fill(seed ^ 0x66, QUEUE[1])))
        e.write(SCRATCH[0], bytes(fill(seed ^ 0x5A5A5A5A, SCRATCH[1])))
        e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
        c = Case(e)
        log = []
        try:
            out = case(e, c, r, log)
        except emu.Fault:
            out = 'fault'
        except emu.Hang:
            out = 'hang'
        digs = ' '.join('%08x' % fnv(e.read(*a)) for a in DIGESTS)
        print('%d %x | %s | %s | %s | %s' % (n, seed, ' '.join('%x=%x' % (a, v) for a, v in c.writes), out,
                                             ' ; '.join(log) or '-', digs))


if __name__ == '__main__':
    main()
